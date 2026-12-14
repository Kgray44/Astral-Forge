use crate::metrics::{Batch, Quality, Reading};
use libloading::Library;
use std::{ffi::c_void, path::PathBuf, ptr::null_mut};
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;

type Device = *mut c_void;
#[repr(C)]
#[derive(Default)]
struct Util {
    gpu: u32,
    memory: u32,
}
#[repr(C)]
#[derive(Default)]
struct Memory {
    total: u64,
    free: u64,
    used: u64,
}
type Call<T> = unsafe extern "C" fn(Device, *mut T) -> i32;
type Indexed = unsafe extern "C" fn(Device, u32, *mut u32) -> i32;
type Text = unsafe extern "C" fn(Device, *mut u8, u32) -> i32;
fn status(code: i32) -> Result<(), Quality> {
    match code {
        0 => Ok(()),
        3 => Err(Quality::Unsupported),
        4 => Err(Quality::Denied),
        _ => Err(Quality::Missing),
    }
}
pub struct Nvml(Library);
impl Drop for Nvml {
    fn drop(&mut self) {
        unsafe {
            if let Ok(exit) = self.0.get::<unsafe extern "C" fn() -> i32>(b"nvmlShutdown") {
                exit();
            }
        }
    }
}
impl Nvml {
    pub fn load() -> Result<Self, Quality> {
        let mut dir = [0; 512];
        unsafe {
            let len = GetSystemDirectoryW(dir.as_mut_ptr(), 512) as usize;
            if len == 0 || len >= 512 {
                return Err(Quality::Unsupported);
            }
            let path = PathBuf::from(String::from_utf16_lossy(&dir[..len])).join("nvml.dll");
            let lib = Library::new(path).map_err(|_| Quality::Unsupported)?;
            status(lib
                .get::<unsafe extern "C" fn() -> i32>(b"nvmlInit_v2")
                .map_err(|_| Quality::Unsupported)?())?;
            Ok(Self(lib))
        }
    }
    fn handle(&self) -> Result<Device, Quality> {
        let mut h = null_mut();
        unsafe {
            status(self
                .0
                .get::<unsafe extern "C" fn(u32, *mut Device) -> i32>(
                    b"nvmlDeviceGetHandleByIndex_v2",
                )
                .map_err(|_| Quality::Unsupported)?(
                0, &mut h
            ))?;
        }
        if h.is_null() {
            Err(Quality::Missing)
        } else {
            Ok(h)
        }
    }
    // Only the signatures below may be used with these read-only vendor exports.
    unsafe fn read<T: Default>(&self, h: Device, key: &[u8]) -> Result<T, Quality> {
        let mut v = T::default();
        status(self
            .0
            .get::<Call<T>>(key)
            .map_err(|_| Quality::Unsupported)?(h, &mut v))?;
        Ok(v)
    }
    fn text(&self, h: Device, key: &[u8]) -> Result<String, Quality> {
        let mut s = [0; 128];
        unsafe {
            status(self.0.get::<Text>(key).map_err(|_| Quality::Unsupported)?(
                h,
                s.as_mut_ptr(),
                128,
            ))?;
        }
        Ok(String::from_utf8_lossy(&s[..s.iter().position(|v| *v == 0).unwrap_or(s.len())]).into())
    }
}
pub fn sample(b: &mut Batch, lib: &Result<Nvml, Quality>) {
    let handle = lib
        .as_ref()
        .map_err(|e| *e)
        .and_then(|l| Ok((l, l.handle()?)));
    let indexed = |key: &[u8], index: u32| -> Reading {
        let (l, h) = handle?;
        let mut v = 0;
        unsafe {
            status(l.0.get::<Indexed>(key).map_err(|_| Quality::Unsupported)?(
                h, index, &mut v,
            ))?;
        }
        Ok(v as f64)
    };
    b.gpu = handle
        .and_then(|(l, h)| l.text(h, b"nvmlDeviceGetName"))
        .unwrap_or("NVIDIA adapter unavailable".into());
    // Use a local pseudonym to detect index reassignment. Never store the UUID.
    let device = handle
        .and_then(|(l, h)| l.text(h, b"nvmlDeviceGetUUID"))
        .map(|uuid| {
            let hash = uuid.bytes().fold(14695981039346656037u64, |h, c| {
                (h ^ c as u64).wrapping_mul(1099511628211)
            });
            format!("gpu.{hash:016x}")
        })
        .unwrap_or_else(|_| format!("gpu.slot0.{}", b.run));
    let mem = handle.and_then(|(l, h)| unsafe { l.read::<Memory>(h, b"nvmlDeviceGetMemoryInfo") });
    let mut add = |k: &str, name: &str, unit: &str, r: Reading| {
        b.put(k, name, &device, unit, "NVIDIA NVML", r)
    };
    add(
        "gpu",
        "GPU utilization",
        "%",
        handle
            .and_then(|(l, h)| unsafe { l.read::<Util>(h, b"nvmlDeviceGetUtilizationRates") })
            .map(|v| v.gpu as f64),
    );
    add(
        "graphics",
        "Graphics clock",
        "MHz",
        indexed(b"nvmlDeviceGetClockInfo", 0),
    );
    add(
        "temp",
        "GPU temperature",
        "°C",
        indexed(b"nvmlDeviceGetTemperature", 0),
    );
    add(
        "ceiling",
        "GPU max threshold",
        "°C",
        indexed(b"nvmlDeviceGetTemperatureThreshold", 3),
    );
    add(
        "reasons",
        "Clock reason mask",
        "mask",
        handle
            .and_then(|(l, h)| unsafe {
                l.read::<u64>(h, b"nvmlDeviceGetCurrentClocksThrottleReasons")
            })
            .map(|v| v as f64),
    );
    add(
        "power",
        "Board power",
        "W",
        handle
            .and_then(|(l, h)| unsafe { l.read::<u32>(h, b"nvmlDeviceGetPowerUsage") })
            .map(|v| v as f64 / 1000.),
    );
    add(
        "vram",
        "VRAM used",
        "MiB",
        mem.as_ref()
            .map(|v| v.used as f64 / 1048576.)
            .map_err(|q| *q),
    );
    add(
        "vtotal",
        "VRAM total",
        "MiB",
        mem.map(|v| v.total as f64 / 1048576.),
    );
}
#[test]
fn sensor_loss() {
    let mut b = Batch::default();
    sample(&mut b, &Err(Quality::Denied));
    assert!(b
        .metrics
        .values()
        .all(|m| m.value.is_none() && m.quality == Quality::Denied));
}
