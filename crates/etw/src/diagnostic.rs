//! Fixed scope for one interactive elevation. No paths, provider IDs, masks,
//! unbounded durations, persistent grants or raw events cross this boundary.
use super::*;
use astral_sentinel::admission::{Activity, Conditions};
use std::collections::BTreeMap;

pub const PROFILES: [Profile; 9] = [
    Profile::Lifecycle,
    Profile::Disk,
    Profile::File,
    Profile::Network,
    Profile::Scheduling,
    Profile::Interrupts,
    Profile::Faults,
    Profile::FrameContext,
    Profile::DiskRequests,
];
pub const DURATION_MS: u32 = 2000;

pub fn config(profile: Profile) -> Result<Config, Fault> {
    if !PROFILES.contains(&profile) {
        return Err(Fault::Denied);
    }
    Ok(Config {
        profile,
        duration_ms: DURATION_MS,
        capacity: 16_384,
        ..Config::default()
    })
}

pub fn authorize(conditions: &mut Conditions) {
    conditions
        .approved
        .extend([Activity::Etw, Activity::HighFrequency]);
    conditions.visible_stop = true;
    conditions.watchdog = true;
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Report {
    pub profile: Profile,
    pub fault: Option<Fault>,
    pub privilege_before: Option<Privilege>,
    pub temporary_enable: bool,
    pub restored: bool,
    pub session_clear: bool,
    pub diagnostics: BTreeMap<String, u32>,
    pub counts: BTreeMap<String, u32>,
    pub loss: Option<Loss>,
    pub active_us: Option<u64>,
    pub limit_reached: bool,
}

impl Report {
    #[cfg(any(windows, test))]
    pub(crate) fn empty(profile: Profile) -> Self {
        Self {
            profile,
            fault: None,
            privilege_before: None,
            temporary_enable: false,
            restored: false,
            session_clear: false,
            diagnostics: BTreeMap::new(),
            counts: BTreeMap::new(),
            loss: None,
            active_us: None,
            limit_reached: false,
        }
    }
    /// A start alone is insufficient. Check delivery for the requested family,
    /// keep partial evidence separate, and never infer physical accuracy here.
    pub fn outcome(&self) -> &'static str {
        if !self.restored
            || !self.session_clear
            || self.diagnostics.get("watchdog.confirmed") == Some(&0)
        {
            return "CleanupUnconfirmed";
        }
        if let Some(f) = self.fault {
            return match f {
                Fault::Denied => "Denied",
                Fault::Cancelled => "Cancelled",
                Fault::Conflict => "Conflict",
                Fault::Timeout => "Timeout",
                _ => "Failed",
            };
        }
        if self.diagnostics.get("watchdog.confirmed") != Some(&1)
            || self.diagnostics.get("ControlTraceW.stop") != Some(&0)
        {
            return "CleanupUnconfirmed";
        }
        if self.active_us.unwrap_or(0) == 0
            || self.limit_reached
            || self.loss.is_none_or(|l| l.incomplete())
        {
            return "Incomplete";
        }
        let has = |prefix: &str| {
            self.counts
                .iter()
                .any(|(k, n)| *n > 0 && k.starts_with(prefix))
        };
        let disk = has("disk.read") || has("disk.write");
        let irq = has("dpc") || has("isr");
        let seen = match self.profile {
            Profile::Lifecycle => has("thread.") || has("process."),
            Profile::Disk => disk,
            Profile::File => has("file.read") || has("file.write"),
            Profile::Network => has("tcp.") || has("udp."),
            Profile::Scheduling => has("cpu.switch") && has("cpu.ready"),
            Profile::Interrupts => irq,
            Profile::Faults => has("fault."),
            Profile::FrameContext => has("cpu.switch") && irq && disk,
            Profile::DiskRequests => ["disk.read", "disk.write"].iter().any(|kind| {
                self.counts.get(*kind).copied().unwrap_or_default() > 0
                    && has(&format!("{kind}_init"))
            }),
            _ => false,
        };
        if seen {
            "Observed"
        } else {
            "MissingEvents"
        }
    }
}

#[cfg(windows)]
pub use crate::windows::elevated::{request, worker_entry};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_nine_short_summary_profiles() {
        for p in crate::PROFILES {
            if matches!(p, Profile::MemoryInfo | Profile::Memory) {
                assert!(matches!(config(p), Err(Fault::Denied)));
                continue;
            }
            let c = config(p).unwrap();
            assert_eq!(c.duration_ms, 2000);
            assert!(c.rolling_threshold_us.is_none());
            assert_eq!(c.budget().unwrap().exclusive, [EXCLUSIVE]);
        }
        assert!(serde_json::from_str::<Profile>(r#""Other""#).is_err());
    }

    #[test]
    fn incomplete_empty_and_uncertain_are_not_observed() {
        let mut r = Report::empty(Profile::FrameContext);
        assert_eq!(r.outcome(), "CleanupUnconfirmed");
        r.restored = true;
        r.session_clear = true;
        r.fault = Some(Fault::Denied);
        assert_eq!(r.outcome(), "Denied");
        r.fault = None;
        r.diagnostics.insert("watchdog.confirmed".into(), 1);
        r.diagnostics.insert("ControlTraceW.stop".into(), 0);
        r.active_us = Some(200_000);
        r.loss = Some(Loss::default());
        r.counts.insert("cpu.switch".into(), 3);
        assert_eq!(r.outcome(), "MissingEvents");
        r.counts.insert("isr".into(), 1);
        r.counts.insert("disk.read".into(), 1);
        assert_eq!(r.outcome(), "Observed");
        r.loss.as_mut().unwrap().rejected = 1;
        assert_eq!(r.outcome(), "Incomplete");
        r.session_clear = false;
        assert_eq!(r.outcome(), "CleanupUnconfirmed");
    }
}
