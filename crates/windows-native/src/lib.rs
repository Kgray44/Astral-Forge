//! Read-only Windows adapters. One instance per supervised Sentinel worker.
use astral_sentinel::v1::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    time::Instant,
};
use windows_sys::Win32::Foundation::GetLastError;

mod events;
mod inventory;
mod media;
mod pdh;
mod system;
mod tasks;
pub use pdh::explore;

const VERSION_STR: &str = env!("CARGO_PKG_VERSION");
pub const GROUPS: &[&str] = &[
    "core",
    "disk",
    "gpu",
    "memory",
    "network",
    "power",
    "process",
    "thread",
    "inventory",
    "display",
    "audio",
    "events",
];

fn cadence(group: &str) -> Cadence {
    let (min, default, max) = match group {
        "inventory" => (30, 300, 3600),
        "display" | "audio" | "events" => (5, 30, 600),
        "process" | "thread" | "gpu" => (2, 5, 12),
        "core" | "network" | "disk" => (1, 1, 2),
        "power" => (1, 5, 60),
        _ => (1, 1, 60),
    };
    Cadence {
        min_us: min * 1_000_000,
        default_us: default * 1_000_000,
        max_us: max * 1_000_000,
        stale_us: default * 3_000_000,
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn win_error(code: u32) -> Quality {
    match code {
        5 | 0x80070005 => Quality::Denied,
        50 | 120 | 0x80004001 => Quality::Unsupported,
        2 | 6 | 1167 | 1168 => Quality::Gone,
        21 | 259 => Quality::Unavailable,
        _ => Quality::Failed,
    }
}
fn last_error() -> Quality {
    win_error(unsafe { GetLastError() })
}
fn capability(q: Quality) -> Capability {
    match q {
        Quality::Denied => Capability::Denied,
        Quality::Unsupported => Capability::Unsupported,
        Quality::Gone => Capability::Gone,
        Quality::Failed | Quality::Invalid => Capability::Failed,
        Quality::Unavailable | Quality::Stale => Capability::Unavailable,
        _ => Capability::Available,
    }
}
type Reading = Result<Value, Quality>;
fn opaque(s: &str) -> u64 {
    s.bytes().fold(14695981039346656037u64, |v, b| {
        (v ^ b as u64).wrapping_mul(1099511628211)
    })
}
fn fault(q: Quality) -> Fault {
    match q {
        Quality::Denied => Fault::Denied,
        Quality::Unsupported => Fault::Unsupported,
        Quality::Gone | Quality::Unavailable => Fault::Unavailable,
        _ => Fault::Failed,
    }
}
fn gauge(v: f64) -> Reading {
    if v.is_finite() {
        Ok(Value::Gauge(v))
    } else {
        Err(Quality::Invalid)
    }
}
fn en(v: impl ToString) -> Reading {
    let s = v.to_string();
    if s.trim().is_empty() || s.len() > 512 || s.chars().any(char::is_control) {
        return Err(Quality::Invalid);
    }
    Ok(Value::Enumeration(s))
}
fn count(v: u64) -> Reading {
    Ok(Value::Count(v.to_string()))
}
fn cumulative(bits: u8) -> Kind {
    Kind::Cumulative { bits, wraps: false }
}

// Transient acquisition state only. Never serialized separately from Sentinel.
struct Frame<'a> {
    pid: Option<u32>,
    group: &'a str,
    boot: &'a str,
    cancel: &'a Cancellation,
    devices: BTreeMap<String, Device>,
    rows: BTreeMap<String, Reading>,
    descriptors: Vec<Descriptor>,
    discovering: bool,
    inaccessible: BTreeMap<u32, Quality>,
    failed_arrays: Vec<(String, String, Quality)>,
    diagnostics: BTreeMap<String, u32>,
    device: String,
    source: String,
    class: Class,
    interval: u64,
    previous: &'a BTreeMap<String, u64>,
    next: BTreeMap<String, u64>,
}
impl Frame<'_> {
    fn note(&mut self, key: &str) {
        *self.diagnostics.entry(key.to_owned()).or_default() += 1;
    }
    fn device(&mut self, id: &str, kind: DeviceKind) {
        self.device = id.to_owned();
        if !self.discovering && self.group != "inventory" {
            return;
        }
        if self.devices.len() >= MAX_SERIES {
            self.note("device_limit");
            return;
        }
        self.devices.entry(id.into()).or_insert_with(|| Device {
            local_id: id.into(),
            kind,
            label: id.into(),
            state: Capability::Available,
            anchor: Anchor::Boot {
                boot: self.boot.into(),
                key: id.into(),
            },
        });
    }
    fn task(&mut self, id: u32, ticks: u64, thread: bool) {
        let (prefix, kind) = if thread {
            ("thread", DeviceKind::Thread)
        } else {
            ("process", DeviceKind::Process)
        };
        self.device(&format!("{prefix}.{id}.{ticks}"), kind);
        if !self.discovering {
            return;
        }
        let Some(device) = self.devices.get_mut(&self.device) else {
            return;
        };
        device.anchor = Anchor::Task {
            boot: self.boot.into(),
            id,
            creation_ticks: ticks.to_string(),
        };
    }
    fn source(&mut self, s: &str, c: Class) {
        self.source = s.into();
        self.class = c
    }
    fn put(&mut self, key: &str, raw: &str, unit: &str, kind: Kind, value: Reading) {
        if self.rows.len() >= MAX_SERIES {
            self.note("series_limit");
            return;
        }
        let id = format!("{}.{}", self.device, key);
        if !self.discovering {
            if self.rows.insert(id, value).is_some() {
                self.note("duplicate_id")
            }
            return;
        }
        if !self.devices.contains_key(&self.device) {
            self.note("device_limit");
            return;
        }
        let source = &self.source;
        let desc = Descriptor {
            id: id.clone(),
            original_id: raw.into(),
            device: self.device.clone(),
            taxonomy: format!("windows.{}.{}", self.group, key),
            semantics: format!("{source}/{raw} per {} ({unit}, {kind:?})", self.device),
            name: key.into(),
            description: raw.into(),
            kind,
            unit: unit.into(),
            original_unit: unit.into(),
            source: source.clone(),
            class: self.class,
            state: value
                .as_ref()
                .err()
                .map_or(Capability::Available, |q| capability(*q)),
            cadence: cadence(self.group),
            verification: if value.is_ok() {
                Verification::Observed
            } else {
                Verification::Unverified
            },
        };
        if self.rows.insert(id, value).is_some() {
            self.note("duplicate_id")
        } else {
            self.descriptors.push(desc)
        }
    }
    fn number(&mut self, key: &str, unit: &str, v: f64) {
        self.put(key, key, unit, Kind::Gauge, gauge(v))
    }
    fn rate(&mut self, key: &str, raw: &str, unit: &str, total: u64, scale: f64) {
        let id = format!("{}.{}", self.device, key);
        self.next.insert(id.clone(), total);
        let value = delta(self.previous.get(&id).copied(), total, self.interval, scale);
        let class = self.class;
        self.class = Class::Derived;
        self.put(key, raw, unit, Kind::Gauge, value);
        self.class = class;
    }
}
fn delta(before: Option<u64>, now: u64, us: u64, scale: f64) -> Reading {
    let diff = before
        .and_then(|old| now.checked_sub(old))
        .filter(|_| us > 0)
        .ok_or(Quality::Reset)?;
    gauge(diff as f64 * scale / us as f64)
}
pub struct WindowsProvider {
    pid: Option<u32>,
    group: String,
    boot: String,
    generation: u64,
    seq: u64,
    ready: bool,
    catalog: Option<Catalog>,
    last: Option<Stamp>,
    health: Health,
    pdh: Option<pdh::Query>,
    previous: BTreeMap<String, u64>,
}
impl WindowsProvider {
    pub fn for_pid(mut self, pid: u32) -> Self {
        self.pid = Some(pid);
        self
    }
    pub fn new(group: &str, boot: &str) -> Result<Self, Fault> {
        if !GROUPS.contains(&group)
            || boot.trim().is_empty()
            || boot.len() > 96
            || boot.chars().any(char::is_control)
        {
            return Err(Fault::Invalid);
        }
        Ok(Self {
            pid: None,
            group: group.into(),
            boot: boot.into(),
            generation: 0,
            seq: 0,
            ready: false,
            catalog: None,
            last: None,
            health: Health {
                state: Capability::Unavailable,
                last_fault: None,
                diagnostics: BTreeMap::new(),
            },
            pdh: None,
            previous: BTreeMap::new(),
        })
    }
    fn clear(&mut self) {
        self.catalog = None;
        self.last = None;
        self.previous.clear();
        self.pdh = None;
    }
    fn read(
        &mut self,
        cancel: &Cancellation,
        interval: u64,
    ) -> Result<(Catalog, BTreeMap<String, Reading>), Fault> {
        let mut f = Frame {
            pid: self.pid,
            group: &self.group,
            boot: &self.boot,
            cancel,
            devices: BTreeMap::new(),
            rows: BTreeMap::new(),
            discovering: self.catalog.is_none(),
            descriptors: vec![],
            inaccessible: BTreeMap::new(),
            failed_arrays: Vec::new(),
            device: String::new(),
            source: String::new(),
            class: Class::OperatingSystem,
            interval,
            previous: &self.previous,
            next: BTreeMap::new(),
            diagnostics: BTreeMap::new(),
        };
        f.device("system", DeviceKind::System);
        match self.group.as_str() {
            "core" | "disk" | "gpu" => {
                if self.pdh.is_none() {
                    self.pdh = Some(pdh::Query::new(&self.group)?)
                }
                self.pdh.as_mut().unwrap().read(&mut f)?;
            }
            "memory" => system::memory(&mut f),
            "network" => system::network(&mut f)?,
            "power" => system::power(&mut f),
            "process" | "thread" => tasks::collect(&mut f)?,
            "inventory" => inventory::read(&mut f)?,
            "display" => media::display(&mut f)?,
            "audio" => media::audio(&mut f)?,
            "events" => events::read(&mut f)?,
            _ => return Err(Fault::Invalid),
        }
        cancel.check()?;
        self.health.diagnostics = f.diagnostics;
        let metrics = f.descriptors;
        let mut values = f.rows;
        if let Some(current) = &self.catalog {
            // A wildcard query may fail as a whole. The instances did not
            // necessarily disappear. Preserve that source error on each row.
            for (prefix, suffix, q) in f.failed_arrays {
                for d in &current.metrics {
                    if d.original_id.starts_with(&prefix) && d.original_id.ends_with(&suffix) {
                        values.insert(d.id.clone(), Err(q));
                    }
                }
            }
            // Preserve an access failure for a known task without joining
            // measurements to a PID whose creation time could not be read.
            if !f.inaccessible.is_empty() {
                let blocked: BTreeMap<_, _> = current
                    .devices
                    .iter()
                    .filter_map(|d| match d.anchor {
                        Anchor::Task { id, .. } => {
                            f.inaccessible.get(&id).map(|q| (&d.local_id, *q))
                        }
                        _ => None,
                    })
                    .collect();
                for m in &current.metrics {
                    if let Some(q) = blocked.get(&m.device) {
                        values.insert(m.id.clone(), Err(*q));
                    }
                }
            }
        }
        self.health.state = if values.values().any(Result::is_ok) {
            Capability::Available
        } else {
            values
                .values()
                .find_map(|r| r.as_ref().err().map(|q| capability(*q)))
                .unwrap_or(Capability::Unavailable)
        };
        let catalog = Catalog {
            provider: format!("windows.{}", self.group),
            provider_version: VERSION_STR.into(),
            generation: self.generation,
            modes: if matches!(
                self.group.as_str(),
                "inventory" | "audio" | "events" | "gpu"
            ) || (matches!(self.group.as_str(), "thread" | "process")
                && self.pid.is_none())
            {
                vec![Mode::OnDemand]
            } else {
                vec![Mode::Poll, Mode::OnDemand]
            },
            dependencies: BTreeMap::from([("windows".into(), Capability::Available)]),
            privileges: BTreeMap::from([("caller token".into(), Capability::Available)]),
            conflicts: if self.pdh.is_some() {
                vec![format!("pdh.windows.{}", self.group)]
            } else {
                vec![]
            },
            devices: f.devices.into_values().collect(),
            metrics,
        };
        self.previous = f.next;
        Ok((catalog, values))
    }
    fn dispatch(&mut self, r: Request, c: &Cancellation) -> Response {
        if matches!(r, Request::Shutdown) {
            self.clear();
            self.ready = false;
            self.health.state = Capability::Unavailable;
            return Ok(Reply::Stopped);
        }
        c.check()?;
        match r {
            Request::Initialize | Request::Recover => {
                self.clear();
                self.ready = true;
                self.health.diagnostics.clear();
                self.health.last_fault = None;
                self.health.state = Capability::Available;
                Ok(Reply::Ready)
            }
            Request::Health => Ok(Reply::Health(self.health.clone())),
            _ if !self.ready => Err(Fault::Disconnected),
            Request::Discover => {
                self.clear();
                self.generation += 1;
                self.seq = 0;
                let (catalog, _) = self.read(c, 0)?;
                catalog.validate()?;
                self.catalog = Some(catalog.clone());
                Ok(Reply::Catalog(catalog))
            }
            Request::Sample { ids, stamp } => {
                let catalog = self.catalog.as_ref().ok_or(Fault::Unavailable)?;
                let allowed: BTreeSet<_> = catalog.metrics.iter().map(|d| &d.id).collect();
                if ids.is_empty()
                    || ids.len() > MAX_SERIES
                    || ids.iter().any(|id| !allowed.contains(id))
                    || ids.iter().collect::<BTreeSet<_>>().len() != ids.len()
                    || stamp.boot != self.boot
                    || stamp.validate().is_err()
                {
                    return Err(Fault::Invalid);
                }
                let policy = cadence(&self.group);
                let elapsed = match &self.last {
                    Some(s) if s.run == stamp.run && s.mono_us >= stamp.mono_us => {
                        return Err(Fault::Invalid)
                    }
                    Some(s) if s.run == stamp.run => stamp.mono_us - s.mono_us,
                    _ => 0,
                };
                let gap = elapsed == 0
                    || elapsed > policy.stale_us
                    || self.last.as_ref().is_some_and(|s| stamp.discontinuity(s));
                let interval = if gap { 0 } else { elapsed };
                let start = Instant::now();
                let (_, mut values) = self.read(c, interval)?;
                let current = self.catalog.as_ref().ok_or(Fault::Unavailable)?;
                if current.metrics.len() != values.len()
                    || current.metrics.iter().any(|m| {
                        values
                            .get(&m.id)
                            .is_none_or(|r| r.is_ok() && m.state != Capability::Available)
                    })
                {
                    self.health.diagnostics.insert("rediscover".into(), 1);
                }
                for m in &current.metrics {
                    if m.state != Capability::Available {
                        if let Some(v) = values.get_mut(&m.id) {
                            if v.is_ok() {
                                *v = Err(Quality::Unavailable)
                            }
                        }
                    }
                }
                let stale = start.elapsed().as_micros() > policy.stale_us as u128;
                let omitted = if self
                    .health
                    .diagnostics
                    .keys()
                    .any(|k| k.ends_with("_limit"))
                {
                    Quality::Missing
                } else {
                    Quality::Gone
                };
                let mut samples = Vec::with_capacity(ids.len());
                for id in ids {
                    let mut result = values.remove(&id).unwrap_or(Err(omitted));
                    let mut age_us = 0;
                    if let Ok(Value::Event(fields)) = &result {
                        match events::occurrence_age(fields, &stamp, interval) {
                            Ok(age) => age_us = age,
                            Err(q) => result = Err(q),
                        }
                    }
                    let result = if stale && result.is_ok() {
                        Err(Quality::Stale)
                    } else {
                        result
                    };
                    samples.push(Sample {
                        id,
                        quality: result.as_ref().err().copied().unwrap_or(Quality::Good),
                        value: result.ok(),
                        interval_us: interval,
                        age_us,
                        uncertainty: None,
                    });
                }
                if stale {
                    self.previous.clear();
                    self.last = None;
                    self.pdh = None
                } else {
                    self.last = Some(stamp.clone())
                }
                self.seq += 1;
                Ok(Reply::Batch(Batch {
                    provider: format!("windows.{}", self.group),
                    provider_version: VERSION_STR.into(),
                    generation: self.generation,
                    sequence: self.seq,
                    stamp,
                    gap: gap || stale,
                    samples,
                }))
            }
            _ => Err(Fault::Unsupported),
        }
    }
}
impl Provider for WindowsProvider {
    fn handle(&mut self, r: Request, c: &Cancellation) -> Response {
        let response =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.dispatch(r, c)))
                .unwrap_or(Err(Fault::Failed));
        if let Err(fault) = response {
            self.health.last_fault = Some(fault);
            self.health.state = match fault {
                Fault::Denied => Capability::Denied,
                Fault::Unsupported => Capability::Unsupported,
                Fault::Unavailable | Fault::Disconnected => Capability::Unavailable,
                _ => Capability::Failed,
            };
            self.last = None;
            self.previous.clear();
            self.pdh = None;
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gaps_decreases_and_unsupported_values() {
        assert_eq!(delta(None, 55, 1, 1.), Err(Quality::Reset));
        assert_eq!(delta(Some(50), 49, 100, 1.), Err(Quality::Reset));
        assert_eq!(delta(Some(50), 55, 0, 1.), Err(Quality::Reset));
        assert_eq!(delta(Some(50), 60, 500000, 1e6), Ok(Value::Gauge(20.)));
        assert_eq!(
            delta(Some(50), 60, 500000, 1e6),
            delta(Some(u64::MAX - 10), u64::MAX, 500000, 1e6)
        );
        assert_eq!(gauge(f64::NAN), Err(Quality::Invalid));
        assert_eq!(en("bad\0label"), Err(Quality::Invalid));
        assert_eq!(win_error(5), Quality::Denied);
        assert_eq!(win_error(50), Quality::Unsupported);
    }
    #[test]
    fn bounded_series_and_provider_defaults() {
        for group in GROUPS {
            let policy = cadence(group);
            assert!(policy.supports(policy.default_us));
            assert!(policy.min_us >= 1_000_000);
        }
        assert!(cadence("inventory").default_us > cadence("core").default_us);
    }
}
