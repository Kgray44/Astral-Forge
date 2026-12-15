//! Read-only Sentinel v1 providers. Run blocking providers inside a supervised worker.
use astral_sentinel::v1::*;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    time::Instant,
};

/// A passive presence hint only. The supervised read still validates the full map.
pub fn shared_memory_available() -> Result<(), Fault> {
    #[cfg(windows)]
    {
        windows::mapping().map(drop)
    }
    #[cfg(not(windows))]
    {
        Err(Fault::Unsupported)
    }
}
pub mod host;
mod hwinfo;
mod managed;
pub mod semantics;
mod storage;
pub mod thermal;
pub use storage::ata_recording;
#[cfg(test)]
mod tests;
#[cfg(windows)]
mod windows;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Hwinfo,
    Storage,
    Platform,
    Libre,
}
impl Source {
    pub fn id(self) -> &'static str {
        match self {
            Self::Hwinfo => "hardware.hwinfo",
            Self::Storage => "hardware.storage",
            Self::Platform => "hardware.platform",
            Self::Libre => "hardware.libre",
        }
    }
    /// Keys for the T0 admission budget, including discovery.
    pub fn resources(self) -> Vec<String> {
        let keys: &[&str] = match self {
            // SM2 consumption is passive, but the enrolled publisher can already
            // own drive polling. Don't schedule another health reader alongside it.
            Self::Hwinfo | Self::Libre => &["sensor.low-level", "storage.health"],
            Self::Storage => &["storage.health"],
            Self::Platform => &[],
        };
        keys.iter().map(|s| s.to_string()).collect()
    }
    pub fn cadence(self) -> Cadence {
        let (min, period, max, ttl) = match self {
            Self::Hwinfo => (1, 2, 60, 10),
            Self::Storage => (30, 60, 600, 180),
            Self::Platform => (5, 30, 300, 90),
            Self::Libre => (10, 30, 300, 90),
        };
        Cadence {
            min_us: min * 1_000_000,
            default_us: period * 1_000_000,
            max_us: max * 1_000_000,
            stale_us: ttl * 1_000_000,
        }
    }
}
fn opaque(key: &[u8]) -> String {
    format!("{:x}", Sha256::digest(key))
}
fn valid(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 512 && !s.chars().any(char::is_control)
}

struct Snapshot {
    catalog: Catalog,
    data: BTreeMap<String, Result<Value, Quality>>,
    diagnostics: BTreeMap<String, u32>,
    poll_us: Option<u64>,
    observed: Instant,
    boot: String,
    cadence: Cadence,
}
impl Snapshot {
    fn new(source: Source, boot: &str, version: &str, api: &str) -> Self {
        Self {
            catalog: Catalog {
                provider: source.id().into(),
                provider_version: format!("{}/{}", env!("CARGO_PKG_VERSION"), version),
                modes: vec![Mode::Poll],
                generation: 1,
                devices: vec![],
                metrics: vec![],
                conflicts: source.resources(),
                dependencies: BTreeMap::from([(api.into(), Capability::Available)]),
                privileges: BTreeMap::from([("standard-user".into(), Capability::Available)]),
            },
            data: BTreeMap::new(),
            diagnostics: BTreeMap::new(),
            poll_us: None,
            observed: Instant::now(),
            boot: boot.into(),
            cadence: source.cadence(),
        }
    }
    fn device(&mut self, id: &str, label: &str, kind: DeviceKind) -> Result<(), Fault> {
        if self.catalog.devices.len() >= MAX_SERIES {
            return Err(Fault::Exhausted);
        }
        if !valid(id) || !valid(label) || self.catalog.devices.iter().any(|d| d.local_id == id) {
            return Err(Fault::Invalid);
        }
        self.catalog.devices.push(Device {
            local_id: id.into(),
            kind,
            label: label.into(),
            state: Capability::Available,
            anchor: Anchor::Boot {
                boot: self.boot.clone(),
                key: format!("{}/{}", self.catalog.provider, opaque(id.as_bytes())),
            },
        });
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    fn add(
        &mut self,
        device: &str,
        original: &str,
        name: &str,
        unit: &str,
        taxonomy: &str,
        description: &str,
        class: Class,
        kind: Kind,
        value: Result<Value, Quality>,
    ) -> Result<(), Fault> {
        if self.data.len() >= MAX_SERIES {
            return Err(Fault::Exhausted);
        }
        let id = format!("{device}:{original}");
        if ![id.as_str(), original, name, unit, taxonomy, description]
            .into_iter()
            .all(valid)
        {
            return Err(Fault::Invalid);
        }
        let value = match value {
            Ok(Value::Gauge(n)) if !n.is_finite() => Err(Quality::Invalid),
            other => other,
        };
        let state = match value {
            Err(Quality::Denied) => Capability::Denied,
            Err(Quality::Unsupported) => Capability::Unsupported,
            _ => Capability::Available,
        };
        if self.data.insert(id.clone(), value).is_some() {
            return Err(Fault::Invalid);
        }
        self.catalog.metrics.push(Descriptor {
            id,
            original_id: original.into(),
            device: device.into(),
            taxonomy: taxonomy.into(),
            semantics: format!("{taxonomy}/{original}"),
            name: name.into(),
            description: description.into(),
            kind,
            unit: unit.into(),
            original_unit: unit.into(),
            source: self.catalog.provider.clone(),
            class,
            state,
            cadence: self.cadence,
            verification: Verification::Observed,
        });
        Ok(())
    }
    fn finish(&mut self) -> Result<(), Fault> {
        self.catalog
            .devices
            .sort_by(|a, b| a.local_id.cmp(&b.local_id));
        self.catalog.metrics.sort_by(|a, b| a.id.cmp(&b.id));
        if self.data.is_empty() {
            return Err(Fault::Unavailable);
        }
        self.catalog.validate()?;
        if serde_json::to_vec(&self.catalog)
            .map_err(|_| Fault::Invalid)?
            .len()
            > MAX_FRAME - 128
        {
            return Err(Fault::Exhausted);
        }
        Ok(())
    }
}

type Read = fn(Source, &str, &Cancellation) -> Result<Snapshot, Fault>;
pub struct Hardware {
    source: Source,
    boot: String,
    read: Read,
    current: Option<Snapshot>,
    health: Health,
    generation: u64,
    sequence: u64,
    last: Option<Stamp>,
    ready: bool,
    gap: bool,
    attempted: Option<Instant>,
    poll: Option<(u64, Instant)>,
    poll_mono_us: Option<u64>,
    // Keep the last invalidated publisher tick across rediscovery and Recover.
    // A fresh mapping handle alone cannot establish a fresh measurement.
    retired_poll_us: Option<u64>,
}
impl Hardware {
    /// Libre requires explicit exclusive admission by the native host.
    pub fn new(source: Source, boot: &str) -> Result<Self, Fault> {
        if source == Source::Libre {
            return Err(Fault::Conflict);
        }
        Self::create(source, boot)
    }
    fn create(source: Source, boot: &str) -> Result<Self, Fault> {
        if !valid(boot) {
            return Err(Fault::Invalid);
        }
        #[cfg(windows)]
        let read = windows::read;
        #[cfg(not(windows))]
        let read: Read = |_, _, _| Err(Fault::Unsupported);
        Ok(Self {
            source,
            boot: boot.into(),
            read,
            current: None,
            ready: false,
            generation: 0,
            sequence: 0,
            last: None,
            attempted: None,
            poll: None,
            poll_mono_us: None,
            retired_poll_us: None,
            gap: true,
            health: Health {
                state: Capability::Unavailable,
                last_fault: None,
                diagnostics: BTreeMap::new(),
            },
        })
    }
    fn refresh(&mut self, c: &Cancellation) -> Result<bool, Fault> {
        c.check()?;
        if self
            .attempted
            .is_some_and(|t| t.elapsed().as_micros() < self.source.cadence().min_us as u128)
        {
            return if self.health.state == Capability::Available {
                Ok(false)
            } else {
                Err(self.health.last_fault.unwrap_or(Fault::Unavailable))
            };
        }
        let started = Instant::now();
        let result = (self.read)(self.source, &self.boot, c).and_then(|mut s| {
            s.observed = started;
            s.finish()?;
            Ok(s)
        });
        self.attempted = Some(started);
        c.check()?;
        let mut next = match result {
            Ok(s) => s,
            Err(e) => {
                self.gap = true;
                self.health.state = match e {
                    Fault::Denied => Capability::Denied,
                    Fault::Unsupported => Capability::Unsupported,
                    Fault::Disconnected => Capability::Gone,
                    Fault::Unavailable if self.current.is_some() => Capability::Gone,
                    Fault::Dependency | Fault::Unavailable | Fault::Conflict => {
                        Capability::Unavailable
                    }
                    _ => Capability::Failed,
                };
                self.health.last_fault = Some(e);
                // Losing access breaks continuity even when the reason is
                // denial or a malformed frame. Keep the actual fault distinct.
                self.retire_poll();
                let key = if self.source == Source::Hwinfo && self.health.state == Capability::Gone
                {
                    "mapping_closed_or_session_expired"
                } else {
                    "read_errors"
                };
                let n = self.health.diagnostics.entry(key.into()).or_default();
                *n = n.saturating_add(1);
                return Err(e);
            }
        };
        next.catalog.generation = self.generation;
        let mut changed = self.health.state != Capability::Available
            || self
                .current
                .as_ref()
                .is_none_or(|s| s.catalog != next.catalog);
        if let Some(time) = next.poll_us {
            changed |= self.poll.is_some_and(|(t, _)| time < t);
            if changed {
                // Preserve the highest known tick before replacing the map.
                self.retire_poll();
            }
            match self.poll {
                Some((old, _)) if old == time => {
                    next.diagnostics.insert("unchanged_poll".into(), 1);
                }
                _ => {
                    self.poll = Some((time, next.observed));
                    self.poll_mono_us = None;
                }
            }
        }
        if changed {
            self.generation += 1;
            self.gap = true;
        }
        next.catalog.generation = self.generation;
        next.diagnostics.insert(
            "read_us".into(),
            u32::try_from(started.elapsed().as_micros()).unwrap_or(u32::MAX),
        );
        self.health = Health {
            state: Capability::Available,
            last_fault: None,
            diagnostics: std::mem::take(&mut next.diagnostics),
        };
        self.current = Some(next);
        Ok(changed)
    }
    fn retire_poll(&mut self) {
        if let Some((t, _)) = self.poll {
            self.retired_poll_us = Some(self.retired_poll_us.unwrap_or(0).max(t));
        }
    }
    fn sample(&mut self, ids: Vec<String>, stamp: Stamp, c: &Cancellation) -> Response {
        if stamp.boot != self.boot
            || !valid(&stamp.run)
            || stamp.mono_us.max(stamp.utc_us) > MAX_SAFE_INTEGER
            || ids.is_empty()
            || ids.len() > MAX_SERIES
            || ids.iter().collect::<BTreeSet<_>>().len() != ids.len()
        {
            return Err(Fault::Invalid);
        }
        if let Some(old) = &self.last {
            if old.run != stamp.run || old.mono_us >= stamp.mono_us {
                return Err(Fault::Invalid);
            }
            let dt = stamp.mono_us - old.mono_us;
            self.gap |= old.utc_us.saturating_add(dt).abs_diff(stamp.utc_us) > 500_000
                || dt > self.source.cadence().stale_us;
        }
        let old = self.current.as_ref().ok_or(Fault::Unavailable)?;
        if ids.iter().any(|id| !old.data.contains_key(id)) {
            return Err(Fault::Unsupported);
        }
        let refresh = self.refresh(c);
        if matches!(refresh, Ok(true)) {
            return Err(Fault::Incompatible);
        }
        c.check()?;
        let current = self.current.as_ref().ok_or(Fault::Unavailable)?;
        let mut age = current.observed.elapsed().as_micros() as u64;
        let stale_us = current.cadence.stale_us;
        let mut invalid = match self.health.state {
            Capability::Available => None,
            Capability::Gone => Some(Quality::Gone),
            Capability::Denied => Some(Quality::Denied),
            Capability::Unsupported => Some(Quality::Unsupported),
            Capability::Unavailable => Some(Quality::Unavailable),
            Capability::Failed => Some(Quality::Failed),
        };
        if let Some((t, first)) = self.poll {
            if invalid.is_none() && t > stamp.utc_us.saturating_add(1_000_000) {
                invalid = Some(Quality::Invalid)
            }
            age = stamp
                .utc_us
                .saturating_sub(t)
                .max(first.elapsed().as_micros() as u64);
            // A single publisher tick has a single acquisition instant. Recomputing
            // it against two clocks on each request can regress T0's live cursor.
            // Always check the conservative age before stabilizing the projection.
            if invalid.is_none() && age < stale_us && age <= stamp.mono_us.min(stamp.utc_us) {
                let anchor = *self.poll_mono_us.get_or_insert(stamp.mono_us - age);
                age = stamp.mono_us.saturating_sub(anchor);
            }
        }
        let retired =
            matches!((self.poll, self.retired_poll_us), (Some((t, _)), Some(last)) if t <= last);
        if invalid.is_none() && (age >= stale_us || retired) {
            self.retire_poll();
            invalid = Some(Quality::Stale);
            self.health.diagnostics.insert("stale".into(), 1);
        }
        if age > stamp.mono_us.min(stamp.utc_us) {
            invalid = invalid.or(Some(Quality::Unavailable));
            age = 0;
        }
        let s = self.current.as_ref().ok_or(Fault::Unavailable)?;
        let samples = ids
            .into_iter()
            .map(|id| {
                let result = invalid.map_or_else(|| s.data[&id].clone(), Err);
                Sample {
                    id,
                    quality: result.as_ref().err().copied().unwrap_or(Quality::Good),
                    value: result.ok(),
                    uncertainty: None,
                    age_us: age,
                    interval_us: 0,
                }
            })
            .collect();
        self.sequence += 1;
        self.last = Some(stamp.clone());
        let gap = self.gap || invalid.is_some();
        self.gap = invalid.is_some();
        Ok(Reply::Batch(Batch {
            provider: s.catalog.provider.clone(),
            provider_version: s.catalog.provider_version.clone(),
            generation: self.generation,
            sequence: self.sequence,
            stamp,
            gap,
            samples,
        }))
    }
}
impl Provider for Hardware {
    fn handle(&mut self, r: Request, c: &Cancellation) -> Response {
        if r != Request::Shutdown {
            c.check()?
        }
        match r {
            Request::Shutdown => {
                self.ready = false;
                self.current = None;
                self.last = None;
                self.poll = None;
                self.poll_mono_us = None;
                self.retired_poll_us = None;
                self.health.state = Capability::Gone;
                Ok(Reply::Stopped)
            }
            Request::Initialize if self.ready => Ok(Reply::Ready),
            Request::Initialize | Request::Recover => {
                if self
                    .attempted
                    .is_some_and(|t| t.elapsed().as_micros() < self.source.cadence().min_us as u128)
                {
                    return Err(Fault::Exhausted);
                }
                // Recovery can precede the first failed or stale sample.
                self.retire_poll();
                self.attempted = None;
                self.poll = None;
                self.poll_mono_us = None;
                self.ready = true;
                self.gap = true;
                self.last = None;
                self.current = None;
                self.health.state = Capability::Unavailable;
                self.health.last_fault = None;
                Ok(Reply::Ready)
            }
            Request::Health => {
                let mut health = self.health.clone();
                #[cfg(windows)]
                if self.source != Source::Libre {
                    windows::cost(&mut health.diagnostics);
                }
                Ok(Reply::Health(health))
            }
            _ if !self.ready => Err(Fault::Unavailable),
            Request::Discover => {
                self.refresh(c)?;
                Ok(Reply::Catalog(
                    self.current
                        .as_ref()
                        .ok_or(Fault::Unavailable)?
                        .catalog
                        .clone(),
                ))
            }
            Request::Sample { ids, stamp } => self.sample(ids, stamp, c),
            _ => Err(Fault::Unsupported),
        }
    }
}
