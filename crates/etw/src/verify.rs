//! Optional, explicitly selected functional stimuli in the *unelevated* CLI.
//! The desktop never calls this module. Do not use it for load or benchmarks.
use astral_etw::Profile;
use astral_sentinel::{
    admission::{Activity, Budget, Conditions, RESERVE},
    v1::{Cancellation, Fault},
};
use std::{
    fs::OpenOptions,
    io::{Read, Seek, Write},
    net::{Ipv4Addr, UdpSocket},
    os::windows::fs::OpenOptionsExt,
    time::Duration,
};
use windows_sys::Win32::{
    Storage::FileSystem::*,
    System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
};

fn writes(p: Profile) -> bool {
    matches!(
        p,
        Profile::File | Profile::Disk | Profile::DiskRequests | Profile::FrameContext
    )
}

const HEADROOM: u64 = 16 << 20;
pub fn budget(profile: Profile, b: &mut Budget, conditions: &mut Conditions) -> Result<(), Fault> {
    let mut power = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut power) } == 0 || power.ACLineStatus != 1 {
        return Err(Fault::Denied);
    }
    let mut bytes = [0u64; 2];
    for (root, n) in [r"C:\", r"D:\"].iter().zip(&mut bytes) {
        let wide: Vec<_> = root.encode_utf16().chain([0]).collect();
        if unsafe {
            GetDiskFreeSpaceExW(wide.as_ptr(), n, std::ptr::null_mut(), std::ptr::null_mut())
        } == 0
            || *n <= RESERVE
        {
            return Err(Fault::Exhausted);
        }
    }
    conditions.free = Some(bytes);
    if writes(profile) {
        b.write_bytes = [HEADROOM, 0];
        b.activities.insert(Activity::Storage);
        conditions.approved.insert(Activity::Storage);
    }
    Ok(())
}

fn file_probe() -> std::io::Result<()> {
    let root = std::env::temp_dir().canonicalize()?;
    if !root
        .as_os_str()
        .to_string_lossy()
        .to_ascii_lowercase()
        .starts_with(r"\\?\c:\")
    {
        return Err(std::io::Error::other("Expected local C volume"));
    }
    let path = root.join(format!("astral-etw-{}.tmp", std::process::id()));
    // Exclusive creation fails on any collision. Only this new handle can
    // mark the file for deletion. No recursive or path-based removal.
    let mut f = OpenOptions::new()
        .create_new(true)
        .read(true)
        .write(true)
        .share_mode(0)
        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE | FILE_FLAG_WRITE_THROUGH)
        .open(&path)?;
    let mut data = vec![0x5a; 64 * 1024];
    f.write_all(&data)?;
    f.sync_data()?;
    f.rewind()?;
    data.fill(0);
    f.read_exact(&mut data)?;
    drop(f);
    if data.iter().any(|n| *n != 0x5a) || path.try_exists()? {
        return Err(std::io::Error::other("Temporary probe incomplete"));
    }
    Ok(())
}

fn loopback() -> std::io::Result<()> {
    let rx = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))?;
    let tx = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))?;
    rx.connect(tx.local_addr()?)?;
    tx.connect(rx.local_addr()?)?;
    rx.set_read_timeout(Some(Duration::from_millis(150)))?;
    tx.set_write_timeout(Some(Duration::from_millis(150)))?;
    tx.send(b"AF")?;
    let mut buf = [0; 2];
    if rx.recv(&mut buf)? != 2 || &buf != b"AF" {
        return Err(std::io::Error::other("Loopback"));
    }
    Ok(())
}

pub fn trigger(profile: Profile, cancel: &Cancellation) -> Result<(), Fault> {
    cancel.check()?;
    if writes(profile) {
        file_probe().map_err(|_| Fault::Failed)?;
    }
    match profile {
        Profile::Network => loopback().map_err(|_| Fault::Failed)?,
        Profile::Lifecycle => {
            use std::{
                os::windows::process::CommandExt,
                process::{Command, Stdio},
                time::Instant,
            };
            let mut child = Command::new(std::env::current_exe().map_err(|_| Fault::Dependency)?)
                .arg("--help")
                .creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|_| Fault::Dependency)?;
            let start = Instant::now();
            loop {
                if let Ok(Some(status)) = child.try_wait() {
                    if !status.success() {
                        return Err(Fault::Failed);
                    }
                    break;
                }
                if start.elapsed() > Duration::from_millis(350) || cancel.check().is_err() {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(Fault::Timeout);
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        Profile::Faults => {
            let mut pages = vec![0u8; 1 << 20];
            for byte in pages.iter_mut().step_by(4096) {
                *byte = 1;
            }
            std::hint::black_box(pages);
        }
        Profile::Scheduling | Profile::FrameContext | Profile::Interrupts => {
            // A few normal timed waits. No induced interrupt load or spin.
            let t = std::thread::Builder::new()
                .spawn(|| {
                    for _ in 0..4 {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                })
                .map_err(|_| Fault::Exhausted)?;
            t.join().map_err(|_| Fault::Failed)?;
        }
        Profile::Disk | Profile::DiskRequests | Profile::File => (),
        _ => return Err(Fault::Denied),
    }
    cancel.check()
}

/// Additional veto in the attended CLI. A supervisor cannot bypass user
/// consent, the machine gate, or T0. No command or profile is read from stdin.
pub fn barrier(index: u8, cancel: &Cancellation, seconds: u64) -> Result<(), Fault> {
    use std::{ptr::null_mut, time::Instant};
    use windows_sys::Win32::System::{
        Console::{GetStdHandle, STD_INPUT_HANDLE},
        Pipes::PeekNamedPipe,
    };
    let pipe = unsafe { GetStdHandle(STD_INPUT_HANDLE) };
    let pending = || {
        let mut n = 0;
        if unsafe { PeekNamedPipe(pipe, null_mut(), 0, null_mut(), &mut n, null_mut()) } == 0 {
            return Err(Fault::Disconnected);
        }
        Ok(n)
    };
    if pending()? != 0 {
        return Err(Fault::Invalid);
    }
    eprintln!("T5 check {index}");
    let began = Instant::now();
    loop {
        cancel.check()?;
        if began.elapsed() >= Duration::from_secs(seconds) {
            return Err(Fault::Timeout);
        }
        match pending()? {
            0 => std::thread::sleep(Duration::from_millis(10)),
            1 => {
                let mut answer = 0u8;
                let mut n = 0;
                if unsafe { ReadFile(pipe, &mut answer, 1, &mut n, null_mut()) } == 0 || n != 1 {
                    return Err(Fault::Disconnected);
                }
                if answer != index || pending()? != 0 {
                    return Err(Fault::Denied);
                }
                return cancel.check();
            }
            _ => return Err(Fault::Invalid),
        }
    }
}

/// An explicit ordered subset can omit completed profiles. No repeats and no
/// automatic selection from prior receipts.
pub fn subset(names: impl IntoIterator<Item = String>) -> Result<Vec<Profile>, Fault> {
    let mut available = astral_etw::diagnostic::PROFILES.into_iter();
    let mut selected = Vec::new();
    for name in names {
        let item = available
            .find(|p| format!("{p:?}").eq_ignore_ascii_case(&name))
            .ok_or(Fault::Invalid)?;
        selected.push(item);
    }
    if selected.is_empty() {
        return Err(Fault::Invalid);
    }
    Ok(selected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_selection_can_only_narrow_the_original_sequence() {
        let parse = |names: &[&str]| subset(names.iter().map(|s| s.to_string()));
        assert_eq!(
            parse(&["Disk", "Network", "DiskRequests"]).unwrap(),
            vec![Profile::Disk, Profile::Network, Profile::DiskRequests]
        );
        for invalid in [
            &[][..],
            &["Memory"],
            &["Disk", "Disk"],
            &["File", "Disk"],
            &["bad"],
        ] {
            assert_eq!(parse(invalid), Err(Fault::Invalid));
        }
    }
}
