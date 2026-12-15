use super::*;
use windows::{
    core::{Interface, PWSTR},
    Win32::{Media::Audio::*, System::Com::*},
};
use windows_sys::Win32::{Devices::Display::*, Foundation::LUID};
pub struct Apartment;
impl Apartment {
    pub fn new() -> Result<Self, Fault> {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
            .ok()
            .map_err(|e| fault(win_error(e.code().0 as u32)))?;
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}
fn audio_key(s: PWSTR) -> Result<u64, Quality> {
    if s.is_null() {
        return Err(Quality::Invalid);
    }
    let result = unsafe { s.to_string() };
    unsafe { CoTaskMemFree(Some(s.0.cast())) }
    result.map(|k| opaque(&k)).map_err(|_| Quality::Invalid)
}
fn com(e: windows::core::Error) -> Quality {
    win_error(e.code().0 as u32)
}
fn endpoint(f: &mut Frame, device: IMMDevice, direction: &str) -> Result<(), Quality> {
    let key = audio_key(unsafe { device.GetId() }.map_err(com)?)?;
    let id = format!("audio.{direction}.{key:016x}");
    f.device(&id, DeviceKind::System);
    f.source(
        "IMMDeviceEnumerator/DEVICE_STATE_ACTIVE",
        Class::OperatingSystem,
    );
    f.put(
        "flow",
        "dataFlow",
        "direction",
        Kind::Enumeration,
        en(direction),
    );
    let mgr: IAudioSessionManager2 = unsafe { device.Activate(CLSCTX_ALL, None) }.map_err(com)?;
    let sessions = unsafe { mgr.GetSessionEnumerator() }.map_err(com)?;
    let count = unsafe { sessions.GetCount() }.map_err(com)?;
    f.source("IAudioSessionEnumerator", Class::OperatingSystem);
    f.number("GetCount", "sessions", count as f64);
    if count > 128 {
        f.note("session_limit")
    }
    for i in 0..count.min(128) {
        if f.cancel.check().is_err() {
            return Err(Quality::Unavailable);
        }
        let result = (|| {
            let s = unsafe { sessions.GetSession(i) }.map_err(com)?;
            let s: IAudioSessionControl2 = s.cast().map_err(com)?;
            let key = audio_key(unsafe { s.GetSessionInstanceIdentifier() }.map_err(com)?)?;
            f.device(&format!("{id}.session.{key:016x}"), DeviceKind::System);
            f.source("IAudioSessionControl2", Class::OperatingSystem);
            f.put(
                "state",
                "GetState",
                "AudioSessionState",
                Kind::Enumeration,
                unsafe { s.GetState() }.map_err(com).and_then(|v| en(v.0)),
            );
            f.put(
                "pid",
                "GetProcessId (initial creator for multi-process sessions)",
                "PID",
                Kind::Enumeration,
                unsafe { s.GetProcessId() }.map_err(com).and_then(en),
            );
            Ok::<(), Quality>(())
        })();
        if let Err(q) = result {
            f.note(&format!("session_{q:?}"))
        }
    }
    Ok(())
}
pub fn audio(f: &mut Frame) -> Result<(), Fault> {
    let _apt = Apartment::new()?;
    let manager: IMMDeviceEnumerator =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER) }
            .map_err(|e| fault(com(e)))?;
    for (flow, direction) in [(eRender, "render"), (eCapture, "capture")] {
        f.device("system", DeviceKind::System);
        f.source(
            "IMMDeviceEnumerator/EnumAudioEndpoints",
            Class::OperatingSystem,
        );
        let devices = unsafe { manager.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE) }
            .and_then(|list| unsafe { list.GetCount() }.map(|n| (list, n)))
            .map_err(com);
        f.put(
            direction,
            direction,
            "active endpoints",
            Kind::Gauge,
            devices
                .as_ref()
                .map_err(|q| *q)
                .and_then(|(_, n)| gauge(*n as f64)),
        );
        if let Ok((list, n)) = devices {
            if n > 64 {
                f.note("endpoint_limit")
            }
            for i in 0..n.min(64) {
                f.cancel.check()?;
                if let Err(q) = unsafe { list.Item(i) }
                    .map_err(com)
                    .and_then(|d| endpoint(f, d, direction))
                {
                    f.note(&format!("endpoint_{q:?}"))
                }
            }
        }
    }
    Ok(())
}
// Windows SDK 26100 wingdi.h. Older systems may only support INFO (which
// cannot disambiguate HDR from wide color). Never infer HDR from that flag.
#[repr(C)]
#[derive(Default)]
struct ColorInfo2 {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    flags: u32,
    encoding: i32,
    bits: u32,
    mode: i32,
}
fn luid(id: LUID) -> String {
    format!("{:08x}{:08x}", id.HighPart, id.LowPart)
}
pub fn display(f: &mut Frame) -> Result<(), Fault> {
    let (mut n, mut m) = (0, 0);
    let code = unsafe { GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut n, &mut m) };
    if code != 0 {
        return Err(fault(win_error(code)));
    }
    if n > 128 || m > 512 {
        return Err(Fault::Exhausted);
    }
    let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); n as usize];
    let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); m as usize];
    let code = unsafe {
        QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut n,
            paths.as_mut_ptr(),
            &mut m,
            modes.as_mut_ptr(),
            std::ptr::null_mut(),
        )
    };
    if code != 0 {
        return Err(fault(win_error(code)));
    }
    f.source(
        "QueryDisplayConfig/QDC_ONLY_ACTIVE_PATHS",
        Class::OperatingSystem,
    );
    f.number("active", "paths", n as f64);
    for p in paths.iter().take(n as usize) {
        let (src, t) = (p.sourceInfo, p.targetInfo);
        f.device(
            &format!("display.{}.{}", luid(t.adapterId), t.id),
            DeviceKind::Display,
        );
        f.source(
            "QueryDisplayConfig/QDC_ONLY_ACTIVE_PATHS",
            Class::OperatingSystem,
        );
        for (k, v) in [
            ("source.adapterId", luid(src.adapterId)),
            ("target.adapterId", luid(t.adapterId)),
        ] {
            f.put(k, k, "LUID", Kind::Enumeration, en(v));
        }
        f.put(
            "connector",
            "target.outputTechnology",
            "code",
            Kind::Enumeration,
            en(t.outputTechnology),
        );
        f.put(
            "refresh",
            "target.refreshRate.Numerator / Denominator",
            "Hz",
            Kind::Gauge,
            if t.refreshRate.Denominator == 0 {
                Err(Quality::Unavailable)
            } else {
                gauge(t.refreshRate.Numerator as f64 / t.refreshRate.Denominator as f64)
            },
        );
        let mode = modes
            .get(unsafe { src.Anonymous.modeInfoIdx } as usize)
            .filter(|mode| mode.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE)
            .map(|mode| unsafe { mode.Anonymous.sourceMode })
            .ok_or(Quality::Unavailable);
        f.put(
            "width",
            "sourceMode.width",
            "px",
            Kind::Gauge,
            mode.and_then(|v| gauge(v.width as f64)),
        );
        f.put(
            "height",
            "sourceMode.height",
            "px",
            Kind::Gauge,
            mode.and_then(|v| gauge(v.height as f64)),
        );
        let mut color = ColorInfo2 {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: 15,
                size: size_of::<ColorInfo2>() as u32,
                adapterId: t.adapterId,
                id: t.id,
            },
            ..Default::default()
        };
        let code = unsafe { DisplayConfigGetDeviceInfo(&mut color.header) };
        let ok = match code {
            0 => Ok(()),
            87 => Err(Quality::Unsupported),
            _ => Err(win_error(code as u32)),
        };
        f.source(
            "DisplayConfigGetDeviceInfo/GET_ADVANCED_COLOR_INFO_2",
            Class::DriverReport,
        );
        for (k, bit) in [
            ("highDynamicRangeSupported", 4),
            ("highDynamicRangeUserEnabled", 5),
            ("wideColorSupported", 6),
        ] {
            f.put(
                k,
                k,
                "bool",
                Kind::Boolean,
                ok.map(|_| Value::Boolean(color.flags & (1 << bit) != 0)),
            )
        }
        f.put(
            "mode",
            "activeColorMode",
            "code",
            Kind::Enumeration,
            ok.and_then(|_| en(color.mode)),
        );
        f.put(
            "depth",
            "bitsPerColorChannel",
            "bits",
            Kind::Gauge,
            ok.and_then(|_| gauge(color.bits as f64)),
        );
    }
    Ok(())
}
