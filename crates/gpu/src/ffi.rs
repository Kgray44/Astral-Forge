use super::*;
use std::ffi::{c_char, c_void, CStr};
type Str = *const c_char;
type Callback =
    unsafe extern "C" fn(*mut c_void, Str, Str, Str, Str, Str, i32, f64, Str, u32, u64, u64) -> i32;
extern "system" {
    fn GetTickCount64() -> u64;
}
extern "C" {
    fn read_graphics(source: i32, context: *mut c_void, emit: Callback) -> i32;
}
struct Context<'a> {
    source: Source,
    boot: &'a str,
    frame: Frame,
    cancel: &'a Cancellation,
    error: Option<Fault>,
}
// SAFETY: native/read.hpp calls synchronously, on this thread only. All strings are
// terminated std::string buffers borrowed through this call, never retained.
unsafe extern "C" fn emit(
    context: *mut c_void,
    key: Str,
    label: Str,
    id: Str,
    unit: Str,
    note: Str,
    state: i32,
    number: f64,
    text: Str,
    pid: u32,
    birth: u64,
    interval: u64,
) -> i32 {
    let c = &mut *context.cast::<Context<'_>>();
    if c.cancel.check().is_err() {
        return 8;
    }
    if key.is_null() {
        return 0;
    }
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let string = |p| CStr::from_ptr(p).to_str().map_err(|_| Fault::Invalid);
        let mut quality = match state {
            0 => Quality::Good,
            1 => Quality::Unsupported,
            2 => Quality::Unavailable,
            3 => Quality::Denied,
            5 => Quality::Gone,
            6 => Quality::Invalid,
            _ => Quality::Failed,
        };
        if quality == Quality::Good
            && string(unit)? == "us"
            && !valid_runtime(string(text)?, GetTickCount64())
        {
            quality = Quality::Invalid;
        }
        let name = CStr::from_ptr(label).to_string_lossy();
        c.frame.insert(
            c.source,
            c.boot,
            Reading {
                key: string(key)?,
                label: &name,
                original: string(id)?,
                unit: string(unit)?,
                note: string(note)?,
                quality,
                number,
                text: string(text)?,
                pid,
                birth,
                interval,
            },
        )
    }))
    .unwrap_or(Err(Fault::Failed));
    if let Err(e) = result {
        c.error = Some(e);
        4
    } else {
        0
    }
}
pub(super) fn read(source: Source, boot: &str, cancel: &Cancellation) -> Result<Frame, Fault> {
    let mut ctx = Context {
        source,
        boot,
        frame: Frame::default(),
        cancel,
        error: None,
    };
    let rc = unsafe { read_graphics(source as i32, (&mut ctx as *mut Context).cast(), emit) };
    if let Some(e) = ctx.error {
        return Err(e);
    }
    match rc {
        0 => Ok(ctx.frame),
        1 => Err(Fault::Unsupported),
        2 => Err(Fault::Unavailable),
        3 => Err(Fault::Denied),
        5 => Err(Fault::Disconnected),
        6 => Err(Fault::Invalid),
        7 => Err(Fault::Exhausted),
        8 => Err(Fault::Cancelled),
        9 => Err(Fault::Conflict),
        _ => Err(Fault::Failed),
    }
}
#[cfg(test)]
#[test]
fn sensor_exclusion_uses_only_local_test_objects() {
    extern "C" {
        fn sensor_slot_fixture() -> i32;
    }
    assert_eq!(unsafe { sensor_slot_fixture() }, 0);
}
#[cfg(test)]
#[test]
fn native_intel_domains_and_shutdown() {
    extern "C" {
        fn intel_fixture(context: *mut c_void, emit: Callback) -> i32;
    }
    let cancel = Cancellation::default();
    let mut ctx = Context {
        source: Source::Igcl,
        boot: "synthetic",
        frame: Frame::default(),
        cancel: &cancel,
        error: None,
    };
    assert_eq!(
        unsafe { intel_fixture((&mut ctx as *mut Context).cast(), emit) },
        0
    );
    assert_eq!(ctx.frame.devices.len(), 2);
    let sample = |id: &str| &ctx.frame.rows[id].1;
    assert_eq!(
        sample("luid.1/ctlTemperatureGetState[0]").value,
        Some(Value::Gauge(43.5))
    );
    assert_eq!(
        sample("luid.2/ctlTemperatureGetState[0]").quality,
        Quality::Denied
    );
    assert_eq!(
        sample("luid.2/ctlFrequencyGetState[0].currentVoltage").quality,
        Quality::Unavailable
    );
    assert_eq!(
        sample("luid.2/ctlEnumPowerDomains").quality,
        Quality::Unsupported
    );
}

#[cfg(test)]
#[test]
fn process_lifecycle() {
    use std::io::Read;
    use std::os::windows::io::IntoRawHandle;
    use std::process::{Command, Stdio};
    const CHILD: &str = "ASTRAL_GPU_PROCESS_FIXTURE";
    if std::env::var_os(CHILD).is_some() {
        assert_eq!(std::io::stdin().read(&mut [0]).unwrap(), 0);
        std::process::exit(17);
    }
    extern "C" {
        fn process_lifecycle_fixture(pid: u32, input: *mut c_void) -> i32;
    }
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "ffi::process_lifecycle"])
        .env(CHILD, "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let input = child.stdin.take().unwrap().into_raw_handle();
    // SAFETY: the fixture owns and closes this pipe handle exactly once.
    let result = unsafe { process_lifecycle_fixture(child.id(), input) };
    assert_eq!(child.wait().unwrap().code(), Some(17));
    assert_eq!(result, 0);
}
