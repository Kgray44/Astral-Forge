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
pub(crate) const FAULTS_WINDOW_US: u32 = 100_000;
// Qualify the existing ceiling key rather than adding a 65th field. This
// describes the requested scope even on denial. active_us remains separate.
pub(crate) const PAGE_FAULTS_WINDOW: &str = "faults.page_faults_only.window_us";
const LEGACY_WINDOW: &str = "faults.window_us";

// The four subsets of faults.other_id use the remaining diagnostic keys
// with 24 versioned headers and 36 other fields. Keep the wire limit at 64.
pub(crate) const FILTERED: [&str; 4] = [
    "faults.filtered.process",
    "faults.filtered.page_128_v2",
    "faults.filtered.page_129_v2",
    "faults.filtered.page_other",
];

// Only these decoded families can appear in a clean page-fault diagnostic.
// Keep the receipt versions in sync with decode::Header::decode.
pub(super) fn faults_family(
    source: Source,
    id: u16,
) -> Option<(&'static str, std::ops::RangeInclusive<u8>)> {
    Some(match (source, id) {
        (Source::Process, 1) => ("process.start", 0..=4),
        (Source::Process, 2) => ("process.stop", 0..=2),
        (Source::Process, 3) => ("thread.start", 0..=1),
        (Source::Process, 4) => ("thread.stop", 0..=1),
        (Source::Fault, 10) => ("fault.transition", 2..=3),
        (Source::Fault, 11) => ("fault.demand_zero", 2..=3),
        (Source::Fault, 12) => ("fault.copy_on_write", 2..=3),
        (Source::Fault, 13) => ("fault.guard", 2..=3),
        (Source::Fault, 14) => ("fault.hard", 2..=3),
        (Source::Fault, 15) => ("fault.access_violation", 2..=3),
        (Source::Fault, 32) => ("paging.read", 2..=3),
        _ => return None,
    })
}

fn header_family(header: &str) -> Option<&'static str> {
    let (provider, event) = header.split_once('.')?;
    let source = match provider {
        "Process" => Source::Process,
        "Fault" => Source::Fault,
        _ => return None,
    };
    let (id, version) = event.split_once(".v")?;
    let id: u16 = id.parse().ok()?;
    let version: u8 = version.parse().ok()?;
    let (family, versions) = faults_family(source, id)?;
    (versions.contains(&version) && event == format!("{id}.v{version}")).then_some(family)
}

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

pub(crate) fn delivered<'a>(
    profile: Profile,
    counts: impl Iterator<Item = (&'a str, u32)> + Clone,
) -> bool {
    let has = |prefix: &str| counts.clone().any(|(k, n)| n > 0 && k.starts_with(prefix));
    let exact = |name: &str| counts.clone().any(|(k, n)| n > 0 && k == name);
    let disk = exact("disk.read") || exact("disk.write");
    let irq = has("dpc") || has("isr");
    match profile {
        Profile::Lifecycle => has("thread.") || has("process."),
        Profile::Disk => disk,
        Profile::File => has("file.read") || has("file.write"),
        Profile::Network => has("tcp.") || has("udp."),
        Profile::Scheduling => has("cpu.switch") && has("cpu.ready"),
        Profile::Interrupts => irq,
        Profile::Faults => has("fault."),
        Profile::FrameContext => has("cpu.switch") && irq && disk,
        Profile::DiskRequests => ["disk.read", "disk.write"]
            .iter()
            .any(|kind| exact(kind) && has(&format!("{kind}_init"))),
        _ => false,
    }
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

    // A legacy installed worker may lack the scope and breakdown. A
    // same-image report must never downgrade to that interpretation.
    #[cfg(any(windows, test))]
    pub(crate) fn require_current_filters(&mut self) {
        if self.profile == Profile::Faults
            && self.fault.is_none()
            && (self.diagnostics.get(PAGE_FAULTS_WINDOW) != Some(&FAULTS_WINDOW_US)
                || self.diagnostics.contains_key(LEGACY_WINDOW)
                || !FILTERED.iter().all(|k| self.diagnostics.contains_key(*k)))
        {
            self.fault = Some(Fault::Invalid);
        }
    }

    fn page_fault_counts(&self) -> bool {
        // A matching grand total cannot turn a Process or allocation header
        // into fault.* delivery. Reconcile each accepted family separately.
        let mut expected = BTreeMap::new();
        for (key, &n) in &self.diagnostics {
            let Some(header) = key.strip_prefix("header.") else {
                continue;
            };
            let Some(family) = header_family(header) else {
                return false;
            };
            *expected.entry(family).or_insert(0u64) += u64::from(n);
        }
        expected.len() == self.counts.len()
            && self
                .counts
                .iter()
                .all(|(key, &n)| n > 0 && expected.get(key.as_str()) == Some(&u64::from(n)))
    }

    fn complete_faults_window(&self) -> bool {
        let d = &self.diagnostics;
        let (Some(&setup), Some(&elapsed), Some(&raw), Some(&excluded)) = (
            d.get("faults.setup_us"),
            d.get("faults.elapsed_us"),
            d.get("aggregate.callbacks"),
            d.get("faults.other_id"),
        ) else {
            return false;
        };
        let total = |keys: &[&str]| {
            keys.iter()
                .try_fold(0u64, |sum, key| Some(sum + u64::from(*d.get(*key)?)))
        };
        // The previous worker emitted only the total. If a breakdown is
        // present, require the complete partition, including zero buckets.
        let fields = d
            .keys()
            .filter(|k| k.starts_with("faults.filtered."))
            .count();
        let scoped = match (d.get(PAGE_FAULTS_WINDOW), d.get(LEGACY_WINDOW)) {
            (Some(&FAULTS_WINDOW_US), None) => true,
            (None, Some(&FAULTS_WINDOW_US)) => false,
            _ => return false,
        };
        let consistent = (!scoped && fields == 0)
            || (fields == FILTERED.len() && total(&FILTERED) == Some(u64::from(excluded)));
        let arrivals = total(&["faults.before_begin", "faults.after_end"]);
        let selected = total(&[
            "faults.other_source",
            "faults.other_id",
            "aggregate.headers",
        ]);
        // Arrival phase can overlap selection. Only sum disjoint classes.
        let bounded = |n: u64| n <= u64::from(raw);
        let Some(active) = self.active_us else {
            return false;
        };
        let parts = u64::from(setup).saturating_add(active);
        let limit = u64::from(FAULTS_WINDOW_US);
        self.profile == Profile::Faults
            && d.contains_key("aggregate.decoded")
            // Exactly one scope/ceiling and the ten required timing and
            // traffic fields below. Reject unknown or conflicting extensions.
            && d.keys().filter(|k| k.starts_with("faults.")).count() == 11 + fields
            && (!scoped
                || (self.page_fault_counts()
                    && d.get("duration.overrun_us") == Some(&0)
                    && d.get("EnableTraceEx2.Process") == Some(&0)))
            && d.get("faults.overrun_us") == Some(&0)
            && d.get("faults.outer_expired") == Some(&0)
            && (1..=limit).contains(&active)
            && setup <= DURATION_MS * 1000 - FAULTS_WINDOW_US
            && (parts..=parts.saturating_add(1)).contains(&u64::from(elapsed))
            && elapsed <= DURATION_MS * 1000
            && d.contains_key("faults.stop_us")
            && d.contains_key("faults.drain_us")
            && consistent
            && arrivals.is_some_and(bounded)
            && selected.is_some_and(bounded)
            && d.get("OpenTraceW") == Some(&0)
            && d.get("ProcessTrace") == Some(&0)
            && d.get("CloseTrace") == Some(&0)
            && !d.contains_key("ControlTraceW.flush")
    }
    fn complete_counts(&self) -> bool {
        let d = &self.diagnostics;
        // Legacy workers have no faults.* section. Never grade a partial
        // short-window receipt as a legacy capture or hide an overrun.
        if d.keys().any(|k| k.starts_with("faults.")) && !self.complete_faults_window() {
            return false;
        }
        if !d
            .keys()
            .any(|k| k.starts_with("aggregate.") || k.starts_with("header."))
        {
            return true;
        }
        let Some(&n) = d.get("aggregate.decoded") else {
            return false;
        };
        let sum = self.counts.values().copied().map(u64::from).sum::<u64>();
        let headers = d
            .iter()
            .filter(|(k, _)| k.starts_with("header."))
            .map(|(_, v)| u64::from(*v))
            .sum::<u64>();
        sum == u64::from(n)
            && headers == sum
            && d.get("aggregate.headers") == Some(&n)
            && d.get("aggregate.callbacks")
                .is_some_and(|seen| *seen >= n && *seen < 131072)
            && d.get("StartTraceW") == Some(&0)
            && d.get("ControlTraceW.flush").is_none_or(|rc| *rc == 0)
            && d.get("aggregate.target_stop")
                .is_some_and(|s| *s == 0 || (*s == 1 && d.get("aggregate.target_met") == Some(&1)))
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
            || !self.complete_counts()
            || self.loss.is_none_or(|l| l.incomplete())
        {
            return "Incomplete";
        }
        let seen = delivered(
            self.profile,
            self.counts.iter().map(|(k, n)| (k.as_str(), *n)),
        );
        if seen {
            "Observed"
        } else {
            "MissingEvents"
        }
    }
}

#[cfg(windows)]
pub use crate::windows::elevated::service::{installed, ServiceBatch};
#[cfg(windows)]
pub use crate::windows::elevated::{
    request, request_with_route, request_with_signal, worker_entry, worker_exit, ApprovalRoute,
    AttemptFailure,
};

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
    fn event_family_delivery_and_omitted_rights_are_explicit() {
        let cases = [
            (Profile::Lifecycle, vec!["process.start"]),
            (Profile::Disk, vec!["disk.write"]),
            (Profile::Network, vec!["udp.receive"]),
            (Profile::File, vec!["file.write"]),
            (Profile::Faults, vec!["fault.demand_zero"]),
            (Profile::Interrupts, vec!["dpc.timer"]),
            (Profile::Scheduling, vec!["cpu.switch", "cpu.ready"]),
            (
                Profile::FrameContext,
                vec!["dpc", "cpu.switch", "disk.read"],
            ),
            (Profile::DiskRequests, vec!["disk.read_init", "disk.read"]),
        ];
        for (profile, kinds) in cases {
            let mut r = Report::empty(profile);
            r.session_clear = true;
            r.restored = true;
            r.diagnostics.insert("watchdog.confirmed".into(), 1);
            r.diagnostics.insert("ControlTraceW.stop".into(), 0);
            r.active_us = Some(1_900_000);
            r.loss = Some(Loss::default());
            for kind in kinds {
                assert_eq!(r.outcome(), "MissingEvents");
                r.counts.insert(kind.into(), 1);
            }
            assert_eq!(r.outcome(), "Observed");
            let bytes = serde_json::to_vec(&r).unwrap();
            assert_eq!(
                serde_json::from_slice::<Report>(&bytes).unwrap().outcome(),
                "Observed"
            );
            let mut extra = serde_json::to_value(&r).unwrap();
            extra["path"] = "private".into();
            assert!(serde_json::from_value::<Report>(extra).is_err());
            r.limit_reached = true;
            assert_eq!(r.outcome(), "Incomplete");
        }
    }

    #[test]
    fn partial_counters_cannot_certify_delivery() {
        let mut r = Report::empty(Profile::File);
        r.session_clear = true;
        r.restored = true;
        r.loss = Some(Loss::default());
        r.active_us = Some(250_000);
        r.counts.insert("file.read".into(), 1);
        for (key, value) in [
            ("watchdog.confirmed", 1),
            ("ControlTraceW.stop", 0),
            ("StartTraceW", 0),
            ("aggregate.headers", 1),
            ("aggregate.decoded", 1),
            ("aggregate.callbacks", 2),
            ("aggregate.target_stop", 0),
        ] {
            r.diagnostics.insert(key.into(), value);
        }
        assert_eq!(r.outcome(), "Incomplete");
        r.diagnostics.insert("header.File.15.v0".into(), 1);
        assert_eq!(r.outcome(), "Observed");
        r.diagnostics.insert("ControlTraceW.flush".into(), 5);
        assert_eq!(r.outcome(), "Incomplete");
        r.diagnostics.insert("ControlTraceW.flush".into(), 0);
        r.diagnostics.insert("aggregate.callbacks".into(), 131072);
        assert_eq!(r.outcome(), "Incomplete");
    }

    fn legacy_faults() -> Report {
        let mut r = Report::empty(Profile::Faults);
        r.session_clear = true;
        r.restored = true;
        r.loss = Some(Loss::default());
        r.active_us = Some(100_000);
        r.counts.insert("fault.transition".into(), 2048);
        for (key, value) in [
            ("watchdog.confirmed", 1),
            ("ControlTraceW.stop", 0),
            ("StartTraceW", 0),
            ("OpenTraceW", 0),
            ("ProcessTrace", 0),
            ("CloseTrace", 0),
            ("aggregate.headers", 2048),
            ("aggregate.decoded", 2048),
            ("aggregate.callbacks", 131071),
            ("aggregate.target_stop", 0),
            ("aggregate.target_met", 1),
            ("header.Fault.10.v2", 2048),
            ("faults.window_us", 100_000),
            ("faults.setup_us", 420_000),
            ("faults.elapsed_us", 520_000),
            ("faults.before_begin", 10),
            ("faults.after_end", 24000),
            ("faults.other_source", 40000),
            ("faults.other_id", 3),
            ("faults.stop_us", 30_000),
            ("faults.drain_us", 10_000),
            ("faults.outer_expired", 0),
            ("faults.overrun_us", 0),
        ] {
            r.diagnostics.insert(key.into(), value);
        }
        r
    }

    fn scoped_faults() -> Report {
        let mut r = legacy_faults();
        r.diagnostics.remove(LEGACY_WINDOW);
        r.diagnostics
            .insert(PAGE_FAULTS_WINDOW.into(), FAULTS_WINDOW_US);
        r.diagnostics.insert("duration.overrun_us".into(), 0);
        r.diagnostics.insert("EnableTraceEx2.Process".into(), 0);
        for (key, value) in FILTERED.into_iter().zip([0, 1, 2, 0]) {
            r.diagnostics.insert(key.into(), value);
        }
        r
    }

    #[test]
    fn same_image_requires_scoped_receipts_but_preserves_denials() {
        let mut r = legacy_faults();
        // Old receipts do not identify the excluded opcodes.
        assert_eq!(r.outcome(), "Observed");
        let mut current = r.clone();
        current.require_current_filters();
        assert_eq!(current.fault, Some(Fault::Invalid));
        assert_eq!(current.diagnostics, r.diagnostics);
        let mut denied = r.clone();
        denied.fault = Some(Fault::Denied);
        denied.require_current_filters();
        assert_eq!(denied.outcome(), "Denied");
        for (key, value) in FILTERED.into_iter().zip([0, 1, 2, 0]) {
            r.diagnostics.insert(key.into(), value);
        }
        // The intermediate classic scope supplied all four counters.
        assert_eq!(r.outcome(), "Observed");
        let mut stray = r.clone();
        stray
            .diagnostics
            .insert("faults.page_faults_only.extra".into(), 0);
        assert_eq!(stray.outcome(), "Incomplete");
        r.require_current_filters();
        assert_eq!(r.fault, Some(Fault::Invalid));

        let mut scoped = scoped_faults();
        scoped.require_current_filters();
        assert_eq!(scoped.outcome(), "Observed");
        for key in [PAGE_FAULTS_WINDOW, FILTERED[0]] {
            let mut partial = scoped.clone();
            partial.diagnostics.remove(key);
            assert_eq!(partial.outcome(), "Incomplete");
            partial.require_current_filters();
            assert_eq!(partial.fault, Some(Fault::Invalid));
        }
        let mut mixed = scoped.clone();
        mixed
            .diagnostics
            .insert(LEGACY_WINDOW.into(), FAULTS_WINDOW_US);
        assert_eq!(mixed.outcome(), "Incomplete");
        mixed.require_current_filters();
        assert_eq!(mixed.fault, Some(Fault::Invalid));
        for key in FILTERED {
            scoped.diagnostics.remove(key);
        }
        assert_eq!(scoped.outcome(), "Incomplete");
        scoped.fault = Some(Fault::Cancelled);
        scoped.require_current_filters();
        assert_eq!(scoped.outcome(), "Cancelled");
    }

    #[test]
    fn scoped_faults_reconciles_selected_headers_with_each_decoded_family() {
        let r = scoped_faults();
        for (header, name, outcome) in [
            ("Fault.10.v3", "fault.transition", "Observed"),
            ("Fault.14.v2", "fault.hard", "Observed"),
            ("Fault.32.v2", "paging.read", "MissingEvents"),
            ("Process.3.v1", "thread.start", "MissingEvents"),
            ("Fault.98.v2", "memory.virtual_alloc", "Incomplete"),
            ("Fault.99.v3", "memory.virtual_free", "Incomplete"),
            ("Fault.98.v2", "fault.transition", "Incomplete"),
            ("Fault.10.v2", "memory.virtual_free", "Incomplete"),
            ("Fault.10.v2", "fault.unknown", "Incomplete"),
            ("Process.3.v1", "fault.transition", "Incomplete"),
            ("Fault.10.v4", "fault.transition", "Incomplete"),
            ("Fault.010.v2", "fault.transition", "Incomplete"),
            ("Fault.10.v2.x", "fault.transition", "Incomplete"),
        ] {
            let mut sample = r.clone();
            sample.counts.clear();
            sample.counts.insert(name.into(), 2048);
            sample.diagnostics.remove("header.Fault.10.v2");
            sample.diagnostics.insert(format!("header.{header}"), 2048);
            assert_eq!(sample.outcome(), outcome, "{header} {name}");
        }
        let mut mixed = r.clone();
        mixed.diagnostics.insert("header.Fault.10.v2".into(), 1);
        mixed.diagnostics.insert("header.Fault.10.v3".into(), 2047);
        assert_eq!(mixed.outcome(), "Observed");
        mixed.profile = Profile::Lifecycle;
        assert_eq!(mixed.outcome(), "Incomplete");
    }

    #[test]
    fn shortened_faults_still_requires_clean_delivery_through_drain() {
        let mut r = scoped_faults();
        r.require_current_filters();
        assert_eq!(r.outcome(), "Observed");
        // A wrapping u32 sum would equal the reported total of three.
        let mut overflow = r.clone();
        overflow.diagnostics.insert(FILTERED[0].into(), u32::MAX);
        overflow.diagnostics.insert(FILTERED[3].into(), 1);
        assert_eq!(overflow.outcome(), "Incomplete");
        for key in FILTERED {
            let mut bad = r.clone();
            bad.diagnostics.remove(key);
            assert_eq!(bad.outcome(), "Incomplete");
            bad.diagnostics.insert(key.into(), u32::MAX);
            assert_eq!(bad.outcome(), "Incomplete");
        }
        let mut extra = r.clone();
        extra
            .diagnostics
            .insert("faults.filtered.unknown".into(), 0);
        assert_eq!(extra.outcome(), "Incomplete");
        extra.diagnostics.remove(FILTERED[0]);
        assert_eq!(extra.outcome(), "Incomplete");
        let mut unrelated = r.clone();
        unrelated.counts.clear();
        unrelated.counts.insert("process.start".into(), 2048);
        unrelated.diagnostics.remove("header.Fault.10.v2");
        unrelated
            .diagnostics
            .insert("header.Process.1.v4".into(), 2048);
        assert_eq!(unrelated.outcome(), "MissingEvents");
        for (key, value) in [
            ("faults.other_id", 4),
            ("faults.other_id", 2),
            ("aggregate.callbacks", 131072),
            ("aggregate.callbacks", 150000),
            ("faults.overrun_us", 1),
            ("faults.outer_expired", 1),
            (LEGACY_WINDOW, 100_000),
            (PAGE_FAULTS_WINDOW, 100_001),
            ("faults.unknown.window_us", 100_000),
            ("duration.overrun_us", 1),
            ("EnableTraceEx2.Process", 5),
            ("faults.setup_us", 1_900_001),
            ("faults.elapsed_us", 2_000_001),
            ("faults.elapsed_us", 420_000),
            ("faults.elapsed_us", 520_002),
            ("faults.other_source", 131068),
            ("faults.other_id", u32::MAX),
            ("OpenTraceW", 1),
            ("ProcessTrace", 1),
            ("CloseTrace", 1),
            ("faults.after_end", 131071),
            ("ControlTraceW.flush", 0),
        ] {
            let mut failed = r.clone();
            failed.diagnostics.insert(key.into(), value);
            assert_eq!(failed.outcome(), "Incomplete");
        }
        for key in ["OpenTraceW", "ProcessTrace", "CloseTrace"] {
            let mut missing = r.clone();
            missing.diagnostics.remove(key);
            assert_eq!(missing.outcome(), "Incomplete");
        }
        for us in [0, 100_001] {
            r.active_us = Some(us);
            assert_eq!(r.outcome(), "Incomplete");
        }
        r.active_us = Some(85_000);
        r.diagnostics.insert("faults.elapsed_us".into(), 505_001);
        r.diagnostics.insert("faults.after_end".into(), 131061);
        r.diagnostics.insert("faults.other_source".into(), 129020);
        r.diagnostics.insert("aggregate.target_stop".into(), 1);
        assert_eq!(r.outcome(), "Observed");
        r.loss.as_mut().unwrap().dropped = 1;
        assert_eq!(r.outcome(), "Incomplete");
        r.loss.as_mut().unwrap().dropped = 0;
        r.diagnostics.remove("faults.drain_us");
        assert_eq!(r.outcome(), "Incomplete");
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
