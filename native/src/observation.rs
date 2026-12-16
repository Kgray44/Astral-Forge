//! Versioned observation policy. No privilege, tuning or capture authority.
use astral_echo::runtime::{Context, OperatingMode};
use astral_sentinel::admission::{Activity, Budget, Conditions};
use astral_sentinel::v1::Fault;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
pub const SECOND: u64 = 1_000_000;
pub const CORE: &str = "phase1.sentinel";
pub const CORE_KEYS: [&str; 5] = [
    "pdh.windows.core",
    "pdh.windows.disk",
    "windows.memory",
    "windows.network",
    "windows.power",
];
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Profile {
    Dormant,
    Passive,
    #[default]
    Standard,
    Graphics,
    Windows,
    Engineering,
    Gaming,
    Benchmark,
    DeepTrace,
    Microarchitecture,
    Forensic,
    Custom,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub version: u8,
    pub profile: Profile,
    pub adaptive: bool,
    pub custom_seconds: u64,
    pub sensors: bool,
}
impl Default for Selection {
    fn default() -> Self {
        Self {
            version: 1,
            profile: Profile::Standard,
            adaptive: true,
            custom_seconds: 2,
            sensors: false,
        }
    }
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    Platform,
    Pnp,
    Engines,
    Display,
    Events,
    Storage,
    Hwinfo,
    Audio,
}
impl Source {
    pub const ALL: [Self; 8] = [
        Self::Platform,
        Self::Pnp,
        Self::Engines,
        Self::Display,
        Self::Events,
        Self::Storage,
        Self::Hwinfo,
        Self::Audio,
    ];
    pub fn id(self) -> &'static str {
        match self {
            Self::Platform => astral_hardware::Source::Platform.id(),
            Self::Pnp => "graphics.pnp",
            Self::Engines => "graphics.engines",
            Self::Display => "windows.display",
            Self::Events => "windows.events",
            Self::Audio => "windows.audio",
            Self::Storage => "hardware.storage",
            Self::Hwinfo => "hardware.hwinfo",
        }
    }
    pub fn binary(self) -> &'static str {
        match self {
            Self::Platform => "hardware-platform.exe",
            Self::Pnp | Self::Engines => "astral-gpu.exe",
            Self::Storage => "hardware-storage.exe",
            Self::Hwinfo => "hardware-hwinfo.exe",
            Self::Events => "astral-windows-events.exe",
            Self::Audio => "astral-windows-audio.exe",
            Self::Display => "astral-windows-display.exe",
        }
    }
    pub fn manual(self) -> bool {
        matches!(self, Self::Audio | Self::Events | Self::Display)
    }
    pub fn restricted(self) -> bool {
        matches!(self, Self::Storage | Self::Hwinfo)
    }
    pub fn period(self) -> u64 {
        match self {
            Self::Pnp => 5,
            Self::Hwinfo | Self::Engines => 2,
            Self::Storage => 60,
            _ => 30,
        }
    }
}
#[derive(Deserialize)]
pub struct WindowsPlan {
    provider: String,
    worker: String,
    pub catalog_limit: usize,
    pub active_limit: u32,
    pub lease_us: u64,
    pub exclusive: Vec<String>,
    modes: Vec<String>,
}
pub fn windows_plan(s: Source) -> Result<WindowsPlan, Fault> {
    #[derive(Deserialize)]
    struct Manifest {
        sentinel_version: u32,
        providers: Vec<WindowsPlan>,
    }
    let registration: Manifest = serde_json::from_str(include_str!(
        "../../crates/windows-native/registration.json"
    ))
    .map_err(|_| Fault::Invalid)?;
    let p = registration
        .providers
        .into_iter()
        .find(|x| x.provider == s.id())
        .ok_or(Fault::Unsupported)?;
    if registration.sentinel_version != 1
        || !s.manual()
        || p.worker != s.binary()
        || !p.modes.iter().any(|m| m == "OnDemand")
        || p.active_limit == 0
        || p.active_limit > 32
        || p.catalog_limit > 192
        || p.lease_us > 180 * SECOND
    {
        return Err(Fault::Incompatible);
    }
    Ok(p)
}
#[derive(Clone, Debug, Serialize)]
pub struct Policy {
    pub core_seconds: u64,
    pub sources: BTreeSet<Source>,
    pub series: usize,
    pub flush: u64,
    pub diagnostics: &'static [&'static str],
    pub retention: &'static str,
}
impl Selection {
    /// Explicit initial profile for a new process. Never infer an opt-in
    /// from background startup, diagnostics arguments or saved UI state.
    pub fn startup(args: impl IntoIterator<Item = std::ffi::OsString>) -> Self {
        let mut args = args.into_iter();
        if args.next().as_deref() == Some(std::ffi::OsStr::new("--graphics"))
            && args.next().is_none()
        {
            Self {
                profile: Profile::Graphics,
                ..Self::default()
            }
        } else {
            Self::default()
        }
    }

    // This choice enables only the additional gated driver-power request.
    // The governor still receives a fresh, isolated grant on each attempt.
    pub(crate) fn driver_power(self) -> bool {
        self.version == 1 && self.profile == Profile::Graphics
    }

    pub fn policy(self) -> Result<Policy, Fault> {
        if self.version != 1 || !(1..=10).contains(&self.custom_seconds) {
            return Err(Fault::Invalid);
        }
        use Profile::*;
        use Source::*;
        let (core_seconds, sources, series, flush, diagnostics): (
            u64,
            &[Source],
            usize,
            u64,
            &'static [&'static str],
        ) = match self.profile {
            Dormant => (0, &[], 0, 0, &[]),
            Passive => (2, &[Pnp], 1024, 10, &[]),
            Standard => (1, &[Pnp], 2048, 5, &[]),
            Graphics => (1, &[Pnp, Engines], 2048, 5, &[]),
            // The Windows rotation owns its one serial worker slot. Including
            // these groups in sources would also grant manual snapshot access.
            Windows => (1, &[Pnp], 4096, 5, &[]),
            Engineering => (
                1,
                &[Pnp, Display, Events, Platform, Storage, Hwinfo, Audio],
                6144,
                3,
                &["PresentMon", "ETW", "Profiling"],
            ),
            Gaming => (1, &[Pnp, Display], 2048, 8, &["PresentMon"]),
            Benchmark => (1, &[Pnp], 1024, 2, &["Benchmark"]),
            DeepTrace => (1, &[Pnp, Events], 4096, 2, &["ETW"]),
            Microarchitecture => (1, &[Pnp], 2048, 3, &["Profiling"]),
            Forensic => (
                1,
                &[Pnp, Display, Events, Platform, Storage, Hwinfo],
                6144,
                1,
                &["ETW"],
            ),
            Custom => (
                self.custom_seconds,
                if self.sensors {
                    &[Pnp, Display, Platform, Storage, Hwinfo]
                } else {
                    &[Pnp]
                },
                3072,
                5,
                &[],
            ),
        };
        Ok(Policy {
            core_seconds,
            sources: sources.iter().copied().collect(),
            series,
            flush,
            diagnostics,
            retention: if flush == 0 {
                "No new samples"
            } else {
                "Echo · configured raw horizon and rollups"
            },
        })
    }
    pub fn context(self, active: bool, pressure: bool) -> Context {
        Context {
            active: active || !self.adaptive,
            resource_pressure: pressure,
            mode: if self.profile == Profile::Passive {
                OperatingMode::Saver
            } else {
                OperatingMode::Balanced
            },
            ..Default::default()
        }
    }
}
pub fn background(period_us: u64, series: usize, exclusive: &[&str]) -> Budget {
    Budget {
        activities: [Activity::Background].into(),
        duration_us: 300 * SECOND,
        period_us,
        series: series as u32,
        write_bytes: [0; 2],
        exclusive: exclusive.iter().map(|s| s.to_string()).collect(),
    }
}
pub fn conditions() -> Conditions {
    Conditions {
        approved: [Activity::Storage].into(),
        free: crate::store::volumes(),
        ..Default::default()
    }
}
/// The same admission path is used for every diagnostic. Current desktop
/// builds have no independent diagnostic watchdog or enrolled low-level lease.
pub fn diagnostic(name: &str, policy: &Policy) -> Result<Budget, Fault> {
    if !policy.diagnostics.contains(&name) {
        return Err(Fault::Denied);
    }
    let mut b = background(SECOND, 1, &[]);
    match name {
        "PresentMon" => astral_graphics::capture_budget(2, 0),
        "ETW" => astral_etw::Config::default().budget(),
        "Profiling" | "Benchmark" => {
            b.activities.insert(if name == "Benchmark" {
                Activity::Benchmark
            } else {
                Activity::Profiling
            });
            b.duration_us = 10 * SECOND;
            Ok(b)
        }
        _ => Err(Fault::Unsupported),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use astral_sentinel::admission::Governor;
    #[test]
    fn profiles_never_grant_sessions() {
        use Profile::*;
        for profile in [
            Dormant,
            Passive,
            Standard,
            Graphics,
            Windows,
            Engineering,
            Gaming,
            Benchmark,
            DeepTrace,
            Microarchitecture,
            Forensic,
            Custom,
        ] {
            let p = Selection {
                profile,
                ..Default::default()
            }
            .policy()
            .unwrap();
            assert_eq!(p.core_seconds == 0, profile == Dormant);
            assert_eq!(p.sources.contains(&Source::Engines), profile == Graphics);
            if profile == Graphics {
                assert_eq!(p.sources, BTreeSet::from([Source::Pnp, Source::Engines]));
                assert!(p.diagnostics.is_empty());
            }
            for name in p.diagnostics {
                assert_eq!(
                    Governor::default().admit(
                        0,
                        diagnostic(name, &p).unwrap(),
                        &Conditions::default()
                    ),
                    Err(Fault::Denied)
                );
            }
        }
        assert!(Selection {
            version: 2,
            ..Default::default()
        }
        .policy()
        .is_err());
        assert!(Selection {
            custom_seconds: 0,
            ..Default::default()
        }
        .policy()
        .is_err());
    }
}
