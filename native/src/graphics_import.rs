//! User-selected T4 recordings only. The webview never receives or supplies a path.
use astral_graphics::sequence::{open_sequence, VerifiedTape};
use astral_sentinel::v1::Fault;
use std::{
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};
use windows_sys::Win32::UI::Controls::Dialogs::{
    CommDlgExtendedError, GetOpenFileNameW, OFN_DONTADDTORECENT, OFN_EXPLORER, OFN_FILEMUSTEXIST,
    OFN_HIDEREADONLY, OFN_NOCHANGEDIR, OFN_NODEREFERENCELINKS, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};

static OPEN: AtomicBool = AtomicBool::new(false);
struct Import;

impl Import {
    fn claim() -> Result<Self, Fault> {
        OPEN.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map(|_| Self)
            .map_err(|_| Fault::Conflict)
    }
}

impl Drop for Import {
    fn drop(&mut self) {
        OPEN.store(false, Ordering::Release);
    }
}

fn choose(window: &tauri::WebviewWindow) -> Result<PathBuf, Fault> {
    if window.label() != "main"
        || !window.is_visible().unwrap_or(false)
        || window.is_minimized().unwrap_or(true)
        || !window.is_focused().unwrap_or(false)
    {
        return Err(Fault::Denied);
    }
    let mut path = vec![0u16; 32768];
    let filter: Vec<_> = "Frame sequence (sequence.json)\0sequence.json\0\0"
        .encode_utf16()
        .collect();
    let title: Vec<_> = "Open sequence.json from the first capture\0"
        .encode_utf16()
        .collect();
    let mut dialog = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: window.hwnd().map_err(|_| Fault::Unavailable)?.0,
        lpstrFilter: filter.as_ptr(),
        lpstrTitle: title.as_ptr(),
        lpstrFile: path.as_mut_ptr(),
        nMaxFile: path.len() as u32,
        Flags: OFN_FILEMUSTEXIST
            | OFN_PATHMUSTEXIST
            | OFN_HIDEREADONLY
            | OFN_DONTADDTORECENT
            | OFN_NODEREFERENCELINKS
            | OFN_EXPLORER
            | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    // All UTF-16 buffers and the owner window remain live through the modal call.
    unsafe {
        if GetOpenFileNameW(&mut dialog) == 0 {
            return Err(if CommDlgExtendedError() == 0 {
                Fault::Cancelled
            } else {
                Fault::Failed
            });
        }
    }
    let n = path.iter().position(|c| *c == 0).ok_or(Fault::Invalid)?;
    // A drive letter may refer to a network share. Reject remote, UNC and
    // device paths before any call into the file reader.
    if n < 3
        || path[0] > 127
        || !(path[0] as u8).is_ascii_alphabetic()
        || path[1] != b':' as u16
        || path[2] != b'\\' as u16
    {
        return Err(Fault::Denied);
    }
    let root = [path[0], path[1], path[2], 0];
    // SAFETY: null-terminated drive root. Accept fixed and removable drives only.
    let kind = unsafe { windows_sys::Win32::Storage::FileSystem::GetDriveTypeW(root.as_ptr()) };
    if !matches!(kind, 2 | 3) {
        return Err(Fault::Denied);
    }
    Ok(OsString::from_wide(&path[..n]).into())
}

const LIMIT: usize = 8 << 20;

// One response for the entire group. Keep SDK tape bytes intact for the second
// digest check in Explorer. No JSON byte arrays, file paths or raw capture logs.
fn encode(tapes: Vec<VerifiedTape>) -> Result<Vec<u8>, Fault> {
    if !(1..=2).contains(&tapes.len()) || (tapes.len() == 2 && tapes[0].run == tapes[1].run) {
        return Err(Fault::Invalid);
    }
    let mut size = 1;
    for t in &tapes {
        if !(1..=LIMIT).contains(&t.bytes.len()) {
            return Err(Fault::Exhausted);
        }
        if t.run.len() != 32
            || t.sha256.len() != 64
            || !t
                .run
                .bytes()
                .chain(t.sha256.bytes())
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        {
            return Err(Fault::Invalid);
        }
        size += 100 + t.bytes.len();
    }
    let mut result = Vec::with_capacity(size);
    result.push(tapes.len() as u8);
    for t in tapes {
        result.extend(t.run.as_bytes());
        result.extend(t.sha256.as_bytes());
        result.extend((t.bytes.len() as u32).to_le_bytes());
        result.extend(t.bytes);
    }
    Ok(result)
}

#[tauri::command]
pub(crate) async fn open_graphics_sequence(
    window: tauri::WebviewWindow,
) -> Result<tauri::ipc::Response, Fault> {
    let import = Import::claim()?;
    tauri::async_runtime::spawn_blocking(move || {
        let _import = import;
        let path = choose(&window)?;
        encode(open_sequence(&path)?).map(tauri::ipc::Response::new)
    })
    .await
    .map_err(|_| Fault::Failed)?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tape(id: char) -> VerifiedTape {
        VerifiedTape {
            run: id.to_string().repeat(32),
            sha256: "0".repeat(64),
            bytes: vec![1, 2],
        }
    }

    #[test]
    fn one_import_through_worker_cleanup() {
        let active = Import::claim().unwrap();
        assert!(matches!(Import::claim(), Err(Fault::Conflict)));
        drop(active);
        assert!(Import::claim().is_ok());
    }

    #[test]
    fn preserve_order_and_bound_the_whole_reply() {
        assert_eq!(encode(vec![]), Err(Fault::Invalid));
        assert!(encode(vec![tape('a'), tape('a')]).is_err());
        assert!(encode(vec![tape('a'), tape('b'), tape('c')]).is_err());
        assert!(encode(vec![tape('a'), tape('x')]).is_err());
        let mut bad = tape('b');
        bad.sha256.pop();
        assert!(encode(vec![tape('a'), bad]).is_err());
        let mut large = tape('b');
        large.bytes.resize(LIMIT + 1, 0);
        assert_eq!(encode(vec![tape('a'), large]), Err(Fault::Exhausted));
        let message = encode(vec![tape('b'), tape('a')]).unwrap();
        assert_eq!(message.len(), 205);
        assert_eq!(&message[..2], &[2, b'b']);
        assert_eq!(&message[97..104], &[2, 0, 0, 0, 1, 2, b'a']);
    }

    #[test]
    #[ignore = "requires an explicit synthetic sequence and Node 24"]
    fn replay_sequence_in_explorer() {
        use std::{
            io::Write,
            process::{Command, Stdio},
        };
        let root = PathBuf::from(std::env::var_os("AF_T4_SYNTHETIC_DIR").unwrap());
        assert_eq!(root.parent(), Some(std::env::temp_dir().as_path()));
        let marker = root.join("b".repeat(32)).join("sequence.json");
        let bytes = encode(open_sequence(&marker).unwrap()).unwrap();
        let mut child = Command::new("node")
            .arg(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../probe/sequence_replay.mjs"
            ))
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let sent = child.stdin.take().unwrap().write_all(&bytes);
        let status = child.wait().unwrap();
        sent.unwrap();
        assert!(status.success());
    }
}
