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
pub(crate) const AGGREGATE_TARGET: u32 = 2048;
pub(crate) const FAULTS_WINDOW_US: u32 = 100_000;
// Qualify the existing ceiling key rather than adding a 65th field. This
// describes the requested scope even on denial. active_us remains separate.
pub(crate) const PAGE_FAULTS_WINDOW: &str = "faults.page_faults_only.window_us";
const LEGACY_WINDOW: &str = "faults.window_us";

pub(crate) const FULL_WINDOW: &str = "faults.full_v1.window_us";

// Fixed, read-only evidence. No flag, duration or handle is supplied by IPC.
// NO_SYSCONFIG plus page and hard faults. Full adds VIRTUAL_ALLOC.
pub(crate) const BASE_MASK: u32 = 0x1000_3000;
pub(crate) const FULL_MASK: u32 = 0x1000_7000;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FullFaults {
    pub baseline: Option<u32>,
    pub enable_status: Option<u32>,
    pub before_begin: Option<u32>,
    pub after_end: Option<u32>,
    pub restore_status: Option<u32>,
    pub restored: Option<u32>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub leave_fault: Option<Fault>,
}

// Absence is compatible with older messages. An explicit null extension is not.
fn present<'de, D, T>(input: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de>,
{
    T::deserialize(input).map(Some)
}

impl FullFaults {
    fn complete(&self) -> bool {
        self.leave_fault.is_none()
            && self.baseline == Some(BASE_MASK)
            && self.enable_status == Some(0)
            && self.before_begin == Some(FULL_MASK)
            && self.after_end == Some(FULL_MASK)
            && self.restore_status == Some(0)
            && self.restored == Some(BASE_MASK)
    }
}

// A repeated count or status could otherwise hide a failure during decoding.
fn unique_counts<'de, D: serde::Deserializer<'de>>(
    input: D,
) -> Result<BTreeMap<String, u32>, D::Error> {
    struct Counts;
    impl<'de> serde::de::Visitor<'de> for Counts {
        type Value = BTreeMap<String, u32>;

        fn expecting(&self, fmt: &mut std::fmt::Formatter) -> std::fmt::Result {
            fmt.write_str("up to 64 distinct counters")
        }

        fn visit_map<A: serde::de::MapAccess<'de>>(
            self,
            mut map: A,
        ) -> Result<Self::Value, A::Error> {
            let mut out = BTreeMap::new();
            while let Some((key, value)) = map.next_entry()? {
                if out.len() == 64 || out.insert(key, value).is_some() {
                    return Err(serde::de::Error::custom("duplicate or excess counter"));
                }
            }
            Ok(out)
        }
    }
    input.deserialize_map(Counts)
}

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
    full: bool,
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
        (Source::Fault, 98) if full => ("memory.virtual_alloc", 2..=3),
        (Source::Fault, 99) if full => ("memory.virtual_free", 2..=3),
        _ => return None,
    })
}

fn header_family(header: &str, full: bool) -> Option<&'static str> {
    let (provider, event) = header.split_once('.')?;
    let source = match provider {
        "Process" => Source::Process,
        "Fault" => Source::Fault,
        _ => return None,
    };
    let (id, version) = event.split_once(".v")?;
    let id: u16 = id.parse().ok()?;
    let version: u8 = version.parse().ok()?;
    let (family, versions) = faults_family(source, id, full)?;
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
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub full_faults_v1: Option<FullFaults>,
    #[serde(deserialize_with = "unique_counts")]
    pub diagnostics: BTreeMap<String, u32>,
    #[serde(deserialize_with = "unique_counts")]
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
            full_faults_v1: None,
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
    pub(crate) fn require_current_filters(&mut self, full: bool) {
        let window = if full {
            FULL_WINDOW
        } else {
            PAGE_FAULTS_WINDOW
        };
        if self.profile == Profile::Faults
            && self.fault.is_none()
            && (self.diagnostics.get(window) != Some(&FAULTS_WINDOW_US)
                || self.full_faults_v1.is_some() != full
                || self.diagnostics.contains_key(LEGACY_WINDOW)
                || !FILTERED.iter().all(|k| self.diagnostics.contains_key(*k)))
        {
            self.fault = Some(Fault::Invalid);
        }
    }

    fn page_fault_counts(&self, full: bool) -> bool {
        // A matching grand total cannot turn a Process or allocation header
        // into fault.* delivery. Reconcile each accepted family separately.
        let mut expected = BTreeMap::new();
        for (key, &n) in &self.diagnostics {
            let Some(header) = key.strip_prefix("header.") else {
                continue;
            };
            if n == 0 {
                return false;
            }
            let Some(family) = header_family(header, full) else {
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

    fn full_consistent(&self) -> bool {
        let d = &self.diagnostics;
        let privilege = (
            self.privilege_before,
            self.temporary_enable,
            d.get("AdjustTokenPrivileges"),
        );
        let Some(&decoded) = d.get("aggregate.decoded") else {
            return false;
        };
        let met = decoded >= AGGREGATE_TARGET
            && delivered(
                self.profile,
                self.counts.iter().map(|(k, n)| (k.as_str(), *n)),
            );
        matches!(
            privilege,
            (Some(Privilege::Disabled), true, Some(&0)) | (Some(Privilege::Enabled), false, None)
        ) && d.get("aggregate.target_met") == Some(&u32::from(met))
            && d.keys().filter(|k| k.starts_with("header.")).count() <= 24
            && [
                "ControlTraceW.query",
                "retained",
                "events_lost",
                "buffers_lost",
                "dropped",
                "rejected",
                "rotated",
                "clock_step",
            ]
            .iter()
            .all(|key| d.get(*key) == Some(&0))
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
        let full = self.full_faults_v1.is_some();
        let scoped = match (
            d.get(PAGE_FAULTS_WINDOW),
            d.get(LEGACY_WINDOW),
            d.get(FULL_WINDOW),
            &self.full_faults_v1,
        ) {
            (Some(&FAULTS_WINDOW_US), None, None, None) => true,
            (None, Some(&FAULTS_WINDOW_US), None, None) => false,
            (None, None, Some(&FAULTS_WINDOW_US), Some(proof))
                if proof.complete() && self.full_consistent() =>
            {
                true
            }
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
                || (self.page_fault_counts(full)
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
        if (self.full_faults_v1.is_some() || d.keys().any(|k| k.starts_with("faults.")))
            && !self.complete_faults_window()
        {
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
    request, request_full_faults, request_with_route, request_with_signal, worker_entry,
    worker_exit, ApprovalRoute, AttemptFailure,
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

    fn full_report() -> Report {
        let mut r = scoped_faults();
        r.diagnostics.remove(PAGE_FAULTS_WINDOW);
        r.diagnostics.insert(FULL_WINDOW.into(), FAULTS_WINDOW_US);
        r.privilege_before = Some(Privilege::Disabled);
        r.temporary_enable = true;
        for key in [
            "AdjustTokenPrivileges",
            "ControlTraceW.query",
            "retained",
            "events_lost",
            "buffers_lost",
            "dropped",
            "rejected",
            "rotated",
            "clock_step",
        ] {
            r.diagnostics.insert(key.into(), 0);
        }
        r.full_faults_v1 = Some(FullFaults {
            baseline: Some(BASE_MASK),
            enable_status: Some(0),
            before_begin: Some(FULL_MASK),
            after_end: Some(FULL_MASK),
            restore_status: Some(0),
            restored: Some(BASE_MASK),
            leave_fault: None,
        });
        r
    }

    #[test]
    fn full_requires_bracket_proof_and_a_fault_even_when_allocation_was_observed() {
        let mut r = full_report();
        r.require_current_filters(true);
        assert_eq!(r.outcome(), "Observed"); // No allocation need occur.
        r.counts.clear();
        r.diagnostics.remove("header.Fault.10.v2");
        for (key, family) in [
            ("header.Fault.98.v2", "memory.virtual_alloc"),
            ("header.Fault.99.v3", "memory.virtual_free"),
        ] {
            r.diagnostics.insert(key.into(), 1024);
            r.counts.insert(family.into(), 1024);
        }
        r.diagnostics.insert("aggregate.target_met".into(), 0);
        assert_eq!(r.outcome(), "MissingEvents");
        r.diagnostics.insert("aggregate.target_met".into(), 1);
        r.diagnostics.insert("header.Fault.99.v3".into(), 1023);
        r.diagnostics.insert("header.Fault.14.v2".into(), 1);
        r.counts.insert("memory.virtual_free".into(), 1023);
        r.counts.insert("fault.hard".into(), 1);
        assert_eq!(r.outcome(), "Observed");
        for key in [
            "header.Fault.99.v4",
            "header.Fault.098.v2",
            "header.Fault.98.v3",
        ] {
            let mut bad = r.clone();
            bad.diagnostics.remove("header.Fault.99.v3");
            bad.diagnostics.insert(key.into(), 1023);
            assert_eq!(bad.outcome(), "Incomplete");
        }
        for field in [
            "baseline",
            "enable_status",
            "before_begin",
            "after_end",
            "restore_status",
            "restored",
        ] {
            let mut json = serde_json::to_value(&r).unwrap();
            let data = &mut json["full_faults_v1"];
            data.as_object_mut().unwrap().remove(field);
            let bad: Report = serde_json::from_value(json.clone()).unwrap();
            assert_eq!(bad.outcome(), "Incomplete");
            json["full_faults_v1"][field] = 5.into();
            let bad: Report = serde_json::from_value(json).unwrap();
            assert_eq!(bad.outcome(), "Incomplete");
        }
    }

    #[test]
    fn full_never_downgrades_or_relabels_legacy_and_narrow_receipts() {
        for mut r in [scoped_faults(), legacy_faults()] {
            let mut mixed = r.clone();
            mixed.full_faults_v1 = full_report().full_faults_v1;
            assert_eq!(mixed.outcome(), "Incomplete");
            r.require_current_filters(true);
            assert_eq!(r.outcome(), "Failed");
        }
        let mut r = full_report();
        r.require_current_filters(false);
        assert_eq!(r.outcome(), "Failed");
        let mut r = full_report();
        r.full_faults_v1 = None;
        assert_eq!(r.outcome(), "Incomplete");
        for (key, n) in [
            ("ControlTraceW.query", 1),
            ("AdjustTokenPrivileges", 5),
            ("events_lost", 1),
            ("retained", 1),
            ("aggregate.target_met", 0),
            ("aggregate.callbacks", 131072),
            ("faults.filtered.page_other", 1),
            ("faults.overrun_us", 1),
            (PAGE_FAULTS_WINDOW, FAULTS_WINDOW_US),
            (LEGACY_WINDOW, FAULTS_WINDOW_US),
        ] {
            let mut bad = full_report();
            bad.diagnostics.insert(key.into(), n);
            assert_eq!(bad.outcome(), "Incomplete");
        }
        let mut failed = full_report();
        failed.full_faults_v1.as_mut().unwrap().leave_fault = Some(Fault::Disconnected);
        assert_eq!(failed.outcome(), "Incomplete");
        let mut privileged = full_report();
        privileged.privilege_before = Some(Privilege::Enabled);
        privileged.temporary_enable = false;
        assert_eq!(privileged.outcome(), "Incomplete");
        privileged.diagnostics.remove("AdjustTokenPrivileges");
        assert_eq!(privileged.outcome(), "Observed");
        let mut loss = full_report();
        loss.loss.as_mut().unwrap().dropped = 1;
        assert_eq!(loss.outcome(), "Incomplete");
        let raw = serde_json::to_string(&full_report()).unwrap();
        let mut json = serde_json::to_value(scoped_faults()).unwrap();
        json["full_faults_v1"] = serde_json::Value::Null;
        assert!(serde_json::from_value::<Report>(json).is_err());
        for field in ["baseline", "aggregate.callbacks", "fault.transition"] {
            let tag = format!("\"{field}\":");
            let duplicate = raw.replace(&tag, &format!("{tag}7,{tag}"));
            assert!(serde_json::from_str::<Report>(&duplicate).is_err());
        }
    }

    #[test]
    fn same_image_requires_scoped_receipts_but_preserves_denials() {
        let mut r = legacy_faults();
        // Old receipts do not identify the excluded opcodes.
        assert_eq!(r.outcome(), "Observed");
        let mut current = r.clone();
        current.require_current_filters(false);
        assert_eq!(current.fault, Some(Fault::Invalid));
        assert_eq!(current.diagnostics, r.diagnostics);
        let mut denied = r.clone();
        denied.fault = Some(Fault::Denied);
        denied.require_current_filters(false);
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
        r.require_current_filters(false);
        assert_eq!(r.fault, Some(Fault::Invalid));

        let mut scoped = scoped_faults();
        scoped.require_current_filters(false);
        assert_eq!(scoped.outcome(), "Observed");
        for key in [PAGE_FAULTS_WINDOW, FILTERED[0]] {
            let mut partial = scoped.clone();
            partial.diagnostics.remove(key);
            assert_eq!(partial.outcome(), "Incomplete");
            partial.require_current_filters(false);
            assert_eq!(partial.fault, Some(Fault::Invalid));
        }
        let mut mixed = scoped.clone();
        mixed
            .diagnostics
            .insert(LEGACY_WINDOW.into(), FAULTS_WINDOW_US);
        assert_eq!(mixed.outcome(), "Incomplete");
        mixed.require_current_filters(false);
        assert_eq!(mixed.fault, Some(Fault::Invalid));
        for key in FILTERED {
            scoped.diagnostics.remove(key);
        }
        assert_eq!(scoped.outcome(), "Incomplete");
        scoped.fault = Some(Fault::Cancelled);
        scoped.require_current_filters(false);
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
        r.require_current_filters(false);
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
