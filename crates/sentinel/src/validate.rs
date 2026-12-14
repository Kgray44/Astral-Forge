//! Validation shared by the registry, replay and adapter conformance tests.
use crate::v1::*;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn text(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 512 && !s.chars().any(char::is_control)
}
fn valid_unit(s: &str) -> bool {
    text(s)
        && s.trim() == s
        && s.len() <= 64
        && !matches!(
            s.to_ascii_lowercase().as_str(),
            "unknown" | "null" | "n/a" | "?"
        )
}
fn count(s: &str) -> Option<u64> {
    let n = s.parse::<u64>().ok()?;
    (s == n.to_string()).then_some(n)
}

impl Device {
    /// The kind and length-delimited components keep independently scoped IDs disjoint.
    pub fn canonical(&self) -> Result<String, Fault> {
        let task = matches!(self.kind, DeviceKind::Process | DeviceKind::Thread);
        let key = match &self.anchor {
            Anchor::Persistent(key) if !task && text(key) => format!("persistent/{key}"),
            Anchor::Boot { boot, key } if !task && text(boot) && text(key) => {
                format!("boot/{}:{boot}/{key}", boot.len())
            }
            Anchor::Task {
                boot,
                id,
                creation_ticks,
            } if task && text(boot) && count(creation_ticks).is_some_and(|t| t > 0) => {
                format!("task/{}:{boot}/{id}/{creation_ticks}", boot.len())
            }
            _ => return Err(Fault::Invalid),
        };
        Ok(format!("{:?}/{key}", self.kind))
    }
}
impl Stamp {
    pub fn validate(&self) -> Result<(), Fault> {
        if text(&self.boot) && text(&self.run) && self.mono_us.max(self.utc_us) <= MAX_SAFE_INTEGER
        {
            Ok(())
        } else {
            Err(Fault::Invalid)
        }
    }
    pub fn elapsed(&self, old: &Self) -> Result<u64, Fault> {
        self.validate()?;
        if self.boot != old.boot || self.run != old.run {
            return Err(Fault::Incompatible);
        }
        self.mono_us.checked_sub(old.mono_us).ok_or(Fault::Invalid)
    }
    pub fn discontinuity(&self, old: &Self) -> bool {
        self.elapsed(old).map_or(true, |dt| {
            old.utc_us.saturating_add(dt).abs_diff(self.utc_us) > 500_000
        })
    }
}

impl Cadence {
    pub fn supports(&self, period: u64) -> bool {
        self.min_us > 0
            && self.max_us <= MAX_SAFE_INTEGER
            && (self.min_us..=self.max_us).contains(&period)
            && (1..=MAX_SAFE_INTEGER).contains(&self.stale_us)
    }
}

#[derive(Debug)]
pub struct Index {
    devices: BTreeMap<String, usize>,
    metrics: BTreeMap<String, usize>,
}
impl Catalog {
    pub fn validate(&self) -> Result<Index, Fault> {
        if !text(&self.provider)
            || !text(&self.provider_version)
            || !(1..=MAX_SAFE_INTEGER).contains(&self.generation)
            || self.modes.is_empty()
            || self.modes.len() > 4
            || self
                .modes
                .iter()
                .enumerate()
                .any(|(i, m)| self.modes[..i].contains(m))
            || self
                .dependencies
                .keys()
                .chain(self.privileges.keys())
                .chain(&self.conflicts)
                .any(|s| !text(s))
        {
            return Err(Fault::Invalid);
        }
        if self.metrics.len() > MAX_SERIES || self.devices.len() > MAX_SERIES {
            return Err(Fault::Exhausted);
        }
        let mut devices = BTreeMap::new();
        let mut metrics = BTreeMap::new();
        let mut keys = BTreeSet::new();
        for (i, d) in self.devices.iter().enumerate() {
            if !text(&d.local_id)
                || !text(&d.label)
                || !keys.insert(d.canonical()?)
                || devices.insert(d.local_id.clone(), i).is_some()
            {
                return Err(Fault::Invalid);
            }
        }
        for (i, m) in self.metrics.iter().enumerate() {
            if [
                &m.id,
                &m.original_id,
                &m.unit,
                &m.original_unit,
                &m.semantics,
                &m.taxonomy,
                &m.description,
                &m.name,
                &m.source,
            ]
            .iter()
            .any(|s| !text(s))
                || !valid_unit(&m.unit)
                || !valid_unit(&m.original_unit)
                || !devices.contains_key(&m.device)
                || !m.cadence.supports(m.cadence.default_us)
                || matches!(m.kind, Kind::Cumulative { bits: 0 | 65.., .. })
                || metrics.insert(m.id.clone(), i).is_some()
            {
                return Err(Fault::Invalid);
            }
        }
        Ok(Index { devices, metrics })
    }
}
impl Index {
    pub(crate) fn metric<'a>(&self, c: &'a Catalog, id: &str) -> Result<&'a Descriptor, Fault> {
        self.metrics
            .get(id)
            .and_then(|i| c.metrics.get(*i))
            .filter(|m| m.id == id)
            .ok_or(Fault::Unsupported)
    }
    pub(crate) fn device<'a>(&self, c: &'a Catalog, m: &Descriptor) -> Result<&'a Device, Fault> {
        self.devices
            .get(&m.device)
            .and_then(|i| c.devices.get(*i))
            .filter(|d| d.local_id == m.device)
            .ok_or(Fault::Invalid)
    }
    pub fn check(&self, c: &Catalog, b: &Batch) -> Result<(), Fault> {
        if c.provider != b.provider
            || c.provider_version != b.provider_version
            || c.generation != b.generation
        {
            return Err(Fault::Incompatible);
        }
        b.stamp.validate()?;
        if !(1..=MAX_SAFE_INTEGER).contains(&b.sequence)
            || b.samples.is_empty()
            || b.samples.len() > MAX_SERIES
        {
            return Err(Fault::Invalid);
        }
        let mut seen = BTreeSet::new();
        for s in &b.samples {
            let m = self.metric(c, &s.id)?;
            let d = self.device(c, m)?;
            if !seen.insert(&s.id)
                || s.age_us > b.stamp.mono_us.min(b.stamp.utc_us)
                || s.interval_us > MAX_SAFE_INTEGER
                || s.uncertainty.is_some_and(|n| !n.is_finite() || n < 0.0)
            {
                return Err(Fault::Invalid);
            }
            if let Anchor::Boot { boot, .. } | Anchor::Task { boot, .. } = &d.anchor {
                if boot != &b.stamp.boot {
                    return Err(Fault::Incompatible);
                }
            }
            if !matches!(s.quality, Quality::Good | Quality::Wrapped) {
                if s.value.is_some() || s.uncertainty.is_some() {
                    return Err(Fault::Invalid);
                }
                continue;
            }
            if d.state != Capability::Available
                || m.state != Capability::Available
                || (s.quality == Quality::Wrapped
                    && !matches!(m.kind, Kind::Cumulative { wraps: true, .. }))
            {
                return Err(Fault::Invalid);
            }
            let valid = match (&m.kind, s.value.as_ref().ok_or(Fault::Invalid)?) {
                (Kind::Gauge, Value::Gauge(v)) => v.is_finite(),
                (
                    Kind::Cumulative {
                        bits: bits @ 1..=64,
                        ..
                    },
                    Value::Count(n),
                ) => count(n).is_some_and(|v| v.leading_zeros() >= 64 - u32::from(*bits)),
                (Kind::Delta, Value::Count(n)) => count(n).is_some() && s.interval_us > 0,
                (Kind::Boolean, Value::Boolean(_)) => true,
                (Kind::Enumeration, Value::Enumeration(e)) => text(e),
                (Kind::Histogram, Value::Histogram { bounds, counts }) => {
                    bounds.len() < 1024
                        && counts.len() == bounds.len() + 1
                        && bounds.iter().all(|v| v.is_finite())
                        && bounds.windows(2).all(|w| w[0] < w[1])
                        && counts.iter().all(|n| count(n).is_some())
                }
                (Kind::Event, Value::Event(fields)) => {
                    !fields.is_empty()
                        && fields.len() <= 64
                        && fields.iter().all(|(k, v)| text(k) && text(v))
                }
                _ => false,
            };
            if !valid {
                return Err(Fault::Invalid);
            }
        }
        Ok(())
    }
}

impl Sample {
    pub fn expire(&mut self, quality: Quality) {
        self.value = None;
        self.uncertainty = None;
        self.quality = quality;
    }
}
/// A decrease alone cannot distinguish a reset from wraparound.
pub fn counter_delta(
    kind: &Kind,
    old: u64,
    new: u64,
    quality: Quality,
    gap: bool,
) -> Result<u64, Quality> {
    let Kind::Cumulative {
        bits: bits @ 1..=64,
        wraps,
    } = *kind
    else {
        return Err(Quality::Invalid);
    };
    let max = u64::MAX >> (64 - bits);
    if old > max || new > max {
        return Err(Quality::Invalid);
    }
    if gap {
        return Err(Quality::Reset);
    }
    match quality {
        Quality::Good => new.checked_sub(old).ok_or(Quality::Reset),
        Quality::Wrapped if wraps && new < old => Ok(max - old + 1 + new),
        Quality::Wrapped => Err(Quality::Invalid),
        q => Err(q),
    }
}
