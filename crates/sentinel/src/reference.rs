//! Read-only OS observations. No process identifiers, paths or privileged handles.
use crate::{
    sdk::{gauge, reading, system_catalog, Source},
    v1::*,
};
pub struct Reference;

#[cfg(windows)]
fn counts() -> Result<[u32; 3], Fault> {
    use windows_sys::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
    let mut info = PERFORMANCE_INFORMATION::default();
    // SAFETY: the output is writable and the size matches this exact Windows structure.
    if unsafe {
        GetPerformanceInfo(
            &mut info,
            std::mem::size_of::<PERFORMANCE_INFORMATION>() as u32,
        )
    } == 0
    {
        return Err(
            if std::io::Error::last_os_error().kind() == std::io::ErrorKind::PermissionDenied {
                Fault::Denied
            } else {
                Fault::Unavailable
            },
        );
    }
    Ok([info.ProcessCount, info.ThreadCount, info.HandleCount])
}
#[cfg(not(windows))]
fn counts() -> Result<[u32; 3], Fault> {
    Err(Fault::Unsupported)
}
const FIELDS: [(&str, &str); 3] = [
    ("ProcessCount", "System processes"),
    ("ThreadCount", "System threads"),
    ("HandleCount", "System handles"),
];
impl Source for Reference {
    fn describe(&mut self) -> Result<Catalog, Fault> {
        let os = counts();
        let state = os
            .as_ref()
            .err()
            .map(|e| crate::sdk::fault_state(*e))
            .unwrap_or(Capability::Available);
        let mut metrics = Vec::new();
        for (id, label) in FIELDS {
            let mut m = gauge(id, label, "GetPerformanceInfo");
            m.class = Class::OperatingSystem;
            m.state = state;
            if os.is_ok() {
                m.verification = Verification::Observed
            }
            metrics.push(m)
        }
        let mut c = system_catalog("windows.performance", metrics);
        c.dependencies
            .insert("PSAPI.GetPerformanceInfo".into(), state);
        c.privileges
            .insert("standard-user".into(), Capability::Available);
        Ok(c)
    }
    fn read(
        &mut self,
        ids: &[String],
        _: &Stamp,
        _: Mode,
        cancel: &Cancellation,
    ) -> Result<Vec<Sample>, Fault> {
        cancel.check()?;
        let values = counts()?;
        ids.iter()
            .map(|id| {
                let i = FIELDS
                    .iter()
                    .position(|(key, _)| key == id)
                    .ok_or(Fault::Unsupported)?;
                Ok(reading(id, Value::Gauge(f64::from(values[i]))))
            })
            .collect()
    }
}
