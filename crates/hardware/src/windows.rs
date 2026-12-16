use super::*;
mod battery;
use std::{
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr::{null, null_mut},
};
use windows_sys::{
    core::PCWSTR,
    Win32::{
        Foundation::*,
        Globalization::MultiByteToWideChar,
        Storage::FileSystem::*,
        System::{Ioctl::*, Memory::*, Threading::*, IO::DeviceIoControl},
    },
};
pub(super) fn cost(d: &mut BTreeMap<String, u32>) {
    use windows_sys::Win32::System::ProcessStatus::*;
    let mut mem = PROCESS_MEMORY_COUNTERS::default();
    let (mut created, mut exited, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    let ticks = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64;
    // All output buffers are stack-owned. The process pseudo-handle needs no close.
    unsafe {
        let me = GetCurrentProcess();
        if K32GetProcessMemoryInfo(me, &mut mem, size_of::<PROCESS_MEMORY_COUNTERS>() as u32) != 0 {
            d.insert(
                "process_peak_kib".into(),
                (mem.PeakWorkingSetSize / 1024) as u32,
            );
        }
        if GetProcessTimes(me, &mut created, &mut exited, &mut kernel, &mut user) != 0 {
            d.insert(
                "process_cpu_ms".into(),
                ((ticks(kernel) + ticks(user)) / 10_000) as u32,
            );
        }
    }
}
fn error(code: u32) -> Fault {
    match code {
        2 | 3 | 1167 => Fault::Unavailable,
        5 | 1314 => Fault::Denied,
        1 | 50 | 87 => Fault::Unsupported,
        32 | 170 => Fault::Conflict,
        _ => Fault::Failed,
    }
}
fn handle(h: HANDLE) -> Result<OwnedHandle, Fault> {
    if h.is_null() || h == INVALID_HANDLE_VALUE {
        return Err(error(unsafe { GetLastError() }));
    }
    // SAFETY: all callers transfer a fresh CloseHandle-compatible handle.
    Ok(unsafe { OwnedHandle::from_raw_handle(h) })
}
pub(super) fn ansi(b: &[u8]) -> String {
    let mut w = [0u16; 256];
    // SAFETY: only fixed SM2 fields (<=128 bytes), full output capacity supplied.
    let n = unsafe { MultiByteToWideChar(0, 0, b.as_ptr(), b.len() as i32, w.as_mut_ptr(), 256) };
    String::from_utf16_lossy(&w[..n as usize])
}
struct Lock(OwnedHandle);
impl Lock {
    fn acquire(h: OwnedHandle) -> Result<Self, Fault> {
        // SAFETY: named mutex handle stays live for the guard.
        match unsafe { WaitForSingleObject(h.as_raw_handle(), 50) } {
            WAIT_OBJECT_0 => Ok(Self(h)),
            WAIT_ABANDONED => {
                drop(Self(h));
                Err(Fault::Disconnected)
            }
            WAIT_TIMEOUT => Err(Fault::Conflict),
            _ => Err(Fault::Failed),
        }
    }
}
impl Drop for Lock {
    fn drop(&mut self) {
        unsafe {
            ReleaseMutex(self.0.as_raw_handle());
        }
    }
}
fn lock(name: PCWSTR) -> Result<Lock, Fault> {
    Lock::acquire(handle(unsafe { CreateMutexW(null(), 0, name) })?)
}
pub(super) fn mapping() -> Result<OwnedHandle, Fault> {
    handle(unsafe {
        OpenFileMappingW(FILE_MAP_READ, 0, windows_sys::w!(r"Global\HWiNFO_SENS_SM2"))
    })
}
fn copy(h: &OwnedHandle, n: usize) -> Result<Vec<u8>, Fault> {
    if !(hwinfo::HEADER..=MAX_FRAME).contains(&n) {
        return Err(Fault::Invalid);
    }
    let mut data = vec![0; n];
    // SAFETY: request exactly n bytes, never trust a mapping-provided slice length.
    // Only read our view, under the producer mutex. No mapped references escape.
    unsafe {
        let v = MapViewOfFile(h.as_raw_handle(), FILE_MAP_READ, 0, 0, n);
        if v.Value.is_null() {
            return Err(error(GetLastError()));
        }
        std::ptr::copy_nonoverlapping(v.Value.cast::<u8>(), data.as_mut_ptr(), n);
        UnmapViewOfFile(v);
    }
    Ok(data)
}
fn sm2() -> Result<Vec<u8>, Fault> {
    sm2_view(mapping, windows_sys::w!(r"Global\HWiNFO_SM2_MUTEX"))
}
fn sm2_view(
    open: impl FnOnce() -> Result<OwnedHandle, Fault>,
    name: PCWSTR,
) -> Result<Vec<u8>, Fault> {
    // Acquire first and drop the mapping before releasing the mutex. Don't
    // hold either across decode, serialization, health queries or idle time.
    let _lock = Lock::acquire(handle(unsafe { OpenMutexW(0x00100001, 0, name) })?)?;
    let h = open()?;
    let header = copy(&h, hwinfo::HEADER)?;
    let b = copy(&h, hwinfo::size(&header)?)?;
    if !b.starts_with(&header) {
        return Err(Fault::Conflict);
    }
    Ok(b)
}

// Query-only device handles. No data access, passthrough commands or raw disk I/O.
fn query(h: &OwnedHandle, property: i32) -> Result<Vec<u8>, Fault> {
    let mut request = [0u32; 140];
    request[0] = property as u32;
    let nvme = property == StorageDeviceProtocolSpecificProperty;
    if nvme {
        request[2..12].copy_from_slice(&[
            ProtocolTypeNvme as u32,
            NVMeDataTypeLogPage as u32,
            2,
            0,
            40,
            512,
            0,
            0,
            0,
            1,
        ]); // Retain asynchronous event
    }
    let mut b = vec![0u8; if nvme { 560 } else { 4096 }];
    let mut n = 0;
    // SAFETY: IOCTL_STORAGE_QUERY_PROPERTY uses buffered I/O. Both buffers
    // outlive the synchronous call, with sizes supplied in bytes.
    unsafe {
        if DeviceIoControl(
            h.as_raw_handle(),
            IOCTL_STORAGE_QUERY_PROPERTY,
            request.as_ptr().cast(),
            if nvme { 560 } else { 12 },
            b.as_mut_ptr().cast(),
            b.len() as u32,
            &mut n,
            null_mut(),
        ) == 0
        {
            return Err(error(GetLastError()));
        }
    }
    if n as usize > b.len() {
        return Err(Fault::Invalid);
    }
    b.truncate(n as usize);
    Ok(b)
}
fn u32_at(b: &[u8], p: usize) -> usize {
    u32::from_le_bytes(b[p..p + 4].try_into().unwrap()) as usize
}
fn page(h: &OwnedHandle) -> Result<Vec<u8>, Fault> {
    let b = query(h, StorageDeviceProtocolSpecificProperty)?;
    if b.len() != 560
        || u32_at(&b, 0) != 48
        || u32_at(&b, 4) != 48
        || u32_at(&b, 8) != 3
        || u32_at(&b, 12) != 2
        || u32_at(&b, 24) != 40
        || u32_at(&b, 28) != 512
    {
        return Err(Fault::Incompatible);
    }
    Ok(b[48..].to_vec())
}
fn temperatures(h: &OwnedHandle, s: &mut Snapshot, id: &str) -> Result<(), Fault> {
    let b = query(h, StorageDeviceTemperatureProperty)?;
    if b.len() < 24 {
        return Err(Fault::Invalid);
    }
    let count = u16::from_le_bytes([b[12], b[13]]) as usize;
    if count == 0 || 24 + count * 16 > b.len() {
        return Err(Fault::Unsupported);
    }
    for row in b[24..].as_chunks::<16>().0.iter().take(count) {
        let index = u16::from_le_bytes([row[0], row[1]]);
        let t = i16::from_le_bytes([row[2], row[3]]);
        let q = if t == i16::MIN {
            Err(Quality::Unavailable)
        } else {
            Ok(Value::Gauge(t.into()))
        };
        s.add(
            id,
            &format!("Temperature.{index}"),
            "Temperature",
            "°C",
            "storage.windows.temperature",
            "STORAGE_TEMPERATURE_INFO index, physical location unknown",
            Class::DriverReport,
            Kind::Gauge,
            q,
        )?;
    }
    Ok(())
}
fn disk(n: u32, s: &mut Snapshot) -> Result<(), Fault> {
    let path: Vec<u16> = format!(r"\\.\PhysicalDrive{n}")
        .encode_utf16()
        .chain([0])
        .collect();
    let h = handle(unsafe {
        CreateFileW(
            path.as_ptr(),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            0,
            null_mut(),
        )
    })?;
    let b = query(&h, StorageDeviceProperty)?;
    if b.len() < 36 {
        return Err(Fault::Invalid);
    }
    let offset = u32_at(&b, 24);
    if offset < 36 || offset >= b.len() {
        return Err(Fault::Unsupported);
    }
    let serial = b[offset..]
        .split(|c| *c == 0)
        .next()
        .ok_or(Fault::Invalid)?;
    if serial.iter().all(|v| v.is_ascii_whitespace() || *v == b'0') {
        return Err(Fault::Unsupported);
    }
    let id = opaque(serial);
    s.device(&id, &format!("PhysicalDrive{n}"), DeviceKind::Storage)?;
    let nvme = u32_at(&b, 28) == 17;
    if nvme {
        match page(&h) {
            Ok(buf) => return storage::health(s, &id, &buf),
            Err(e) => {
                *s.diagnostics.entry(format!("nvme_{e:?}")).or_default() += 1;
            }
        }
    }
    temperatures(&h, s, &id)
}
fn disks(boot: &str, c: &Cancellation) -> Result<Snapshot, Fault> {
    let _guard = lock(windows_sys::w!(r"Global\AstralForge.StorageHealth.v1"))?;
    // A different runtime may have enrolled the publisher. Reject uncertain
    // presence too. Absence is insufficient for general low-level clearance.
    if !matches!(mapping(), Err(Fault::Unavailable)) {
        return Err(Fault::Conflict);
    }
    let mut s = Snapshot::new(
        Source::Storage,
        boot,
        "winioctl.1",
        "IOCTL_STORAGE_QUERY_PROPERTY",
    );
    let mut last = Fault::Unavailable;
    for n in 0..32 {
        c.check()?;
        match disk(n, &mut s) {
            Ok(()) | Err(Fault::Unavailable) => (),
            Err(e) => {
                *s.diagnostics.entry(format!("storage_{e:?}")).or_default() += 1;
                if e == Fault::Denied || last != Fault::Denied {
                    last = e;
                }
            }
        }
    }
    if s.data.is_empty() {
        return Err(last);
    }
    Ok(s)
}

pub(super) fn read(source: Source, boot: &str, c: &Cancellation) -> Result<Snapshot, Fault> {
    match source {
        Source::Hwinfo => hwinfo::decode(&sm2()?, boot),
        Source::Storage => disks(boot, c),
        Source::Platform => battery::collect(boot, c),
        Source::Libre => {
            let _guard = lock(windows_sys::w!(r"Global\AstralForge.LowLevel.v1"))?;
            let _storage = lock(windows_sys::w!(r"Global\AstralForge.StorageHealth.v1"))?;
            if !matches!(mapping(), Err(Fault::Unavailable)) {
                return Err(Fault::Conflict);
            }
            managed::libre(&worker(include_str!("libre.ps1"), c)?, boot)
        }
    }
}
fn worker(script: &str, c: &Cancellation) -> Result<serde_json::Value, Fault> {
    use std::{
        io::Read,
        os::windows::process::CommandExt,
        process::{Command, Stdio},
        thread,
        time::Duration,
    };
    let mut path = [0u16; 512];
    let n = unsafe {
        windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW(path.as_mut_ptr(), 512)
    } as usize;
    if n == 0 || n >= 512 {
        return Err(Fault::Dependency);
    }
    let sys = String::from_utf16_lossy(&path[..n]);
    let mut child = Command::new(format!(r"{sys}\WindowsPowerShell\v1.0\powershell.exe"))
        .current_dir(&sys)
        .creation_flags(0x08000000)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            script,
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| error(e.raw_os_error().unwrap_or_default() as u32))?;
    let stdout = child.stdout.take().unwrap();
    let start = Instant::now();
    thread::scope(|scope| {
        let reader = scope.spawn(move || {
            let mut bytes = vec![];
            stdout
                .take(MAX_FRAME as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|_| Fault::Failed)?;
            if bytes.len() > MAX_FRAME {
                return Err(Fault::Exhausted);
            }
            Ok(bytes)
        });
        let status = loop {
            if c.check().is_err() || start.elapsed() > Duration::from_secs(8) {
                let _ = child.kill();
                let _ = child.wait();
                c.check()?;
                return Err(Fault::Timeout);
            }
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => thread::sleep(Duration::from_millis(20)),
                Err(_) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(Fault::Failed);
                }
            }
        };
        let bytes = reader.join().map_err(|_| Fault::Failed)??;
        match status.code() {
            Some(0) => serde_json::from_slice(&bytes).map_err(|_| Fault::Invalid),
            Some(2) => Err(Fault::Dependency),
            Some(3) => Err(Fault::Conflict),
            Some(4) => Err(Fault::Incompatible),
            Some(5) => Err(Fault::Denied),
            _ => Err(Fault::Failed),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn object(kind: &str) -> Vec<u16> {
        format!(r"Local\AstralForge.Test.{kind}.{}", std::process::id())
            .encode_utf16()
            .chain([0])
            .collect()
    }
    fn test_read(_: Source, boot: &str, _: &Cancellation) -> Result<Snapshot, Fault> {
        let open = || handle(unsafe { OpenFileMappingW(FILE_MAP_READ, 0, object("map").as_ptr()) });
        let data = sm2_view(open, object("mutex").as_ptr())?;
        hwinfo::decode(&data, boot)
    }
    fn publish(data: &[u8]) -> OwnedHandle {
        // Only this test thread accesses the fixture. Never write an existing object.
        unsafe {
            let h = CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                null(),
                PAGE_READWRITE,
                0,
                data.len() as u32,
                object("map").as_ptr(),
            );
            assert_ne!(GetLastError(), ERROR_ALREADY_EXISTS);
            let h = handle(h).unwrap();
            let view = MapViewOfFile(h.as_raw_handle(), FILE_MAP_WRITE, 0, 0, data.len());
            assert!(!view.Value.is_null());
            std::ptr::copy_nonoverlapping(data.as_ptr(), view.Value.cast(), data.len());
            UnmapViewOfFile(view);
            h
        }
    }
    #[test]
    fn isolated_mapping_freeze_loss_reconnect_and_shutdown() {
        let mut data = crate::tests::fixture(true);
        let map = publish(&data);
        let c = Cancellation::default();
        let mut provider = Hardware::new(Source::Hwinfo, "b").unwrap();
        provider.read = test_read;
        assert_eq!(provider.handle(Request::Initialize, &c), Ok(Reply::Ready));
        let discover = |h: &mut Hardware| {
            h.attempted = None;
            let Ok(Reply::Catalog(cat)) = h.handle(Request::Discover, &c) else {
                panic!()
            };
            cat.generation
        };
        assert_eq!(
            provider.handle(Request::Discover, &c),
            Err(Fault::Unavailable)
        );
        let _mutex = handle(unsafe { CreateMutexW(null(), 0, object("mutex").as_ptr()) }).unwrap();
        let first = discover(&mut provider);
        let sample = |h: &mut Hardware, t, quality| {
            h.attempted = None;
            let b = crate::tests::batch(h, t);
            let s = &b.samples[0];
            assert_eq!(s.quality, quality);
            assert_eq!(s.value.is_some(), quality == Quality::Good);
            assert!(b.gap);
        };
        sample(&mut provider, 101, Quality::Good);
        sample(&mut provider, 110, Quality::Stale);
        // Sharing stops with the mutex still present, as can happen at expiry.
        drop(map);
        sample(&mut provider, 111, Quality::Gone);
        assert_eq!(
            provider.health.diagnostics["mapping_closed_or_session_expired"],
            1
        );
        data[12..20].copy_from_slice(&112u64.to_le_bytes());
        let map = publish(&data);
        assert!(discover(&mut provider) > first);
        sample(&mut provider, 113, Quality::Good);
        drop(map);
        data[..4].copy_from_slice(b"DEAD");
        let closed = publish(&data);
        sample(&mut provider, 114, Quality::Gone);
        assert_eq!(provider.health.last_fault, Some(Fault::Disconnected));
        drop(closed);
        // Reopening the same bytes after DEAD must not resurrect the old tick,
        // even while its wall-clock age is within the freshness interval.
        data[..4].copy_from_slice(b"HWiS");
        let reopened = publish(&data);
        discover(&mut provider);
        sample(&mut provider, 115, Quality::Stale);
        drop(reopened);
        data[12..20].copy_from_slice(&116u64.to_le_bytes());
        let _fresh = publish(&data);
        sample(&mut provider, 117, Quality::Good);
        assert_eq!(provider.handle(Request::Shutdown, &c), Ok(Reply::Stopped));
        assert_eq!(
            provider.handle(Request::Discover, &c),
            Err(Fault::Unavailable)
        );
    }
    #[test]
    fn fixed_worker_codes_and_cancellation() {
        let c = Cancellation::default();
        assert_eq!(worker("exit 5", &c), Err(Fault::Denied));
        assert_eq!(worker("exit 3", &c), Err(Fault::Conflict));
        let other = c.clone();
        std::thread::scope(|scope| {
            scope.spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(60));
                other.cancel()
            });
            assert_eq!(worker("Start-Sleep -Seconds 10", &c), Err(Fault::Cancelled));
        });
    }
}
