//! Sentinel v1 providers for isolated workers. Hardware reads are synchronous.
//! The caller owns cadence, process isolation, exclusive leases and deadlines.
use astral_sentinel::{
    admission::{Activity, Budget},
    v1::*,
};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
mod ffi;
pub mod power;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Source {
    Power,
    Graphics,
    Compute,
    Nvml,
    Nvapi,
    Adl,
    Igcl,
    Clients,
    Engines,
    NvmlPower,
}
pub const SOURCES: [Source; 10] = [
    Source::Power,
    Source::Graphics,
    Source::Compute,
    Source::Nvml,
    Source::Nvapi,
    Source::Adl,
    Source::Igcl,
    Source::Clients,
    Source::Engines,
    Source::NvmlPower,
];

impl Source {
    pub fn name(self) -> &'static str {
        [
            "pnp",
            "dxgi",
            "dxcore",
            "nvml",
            "nvapi",
            "adl",
            "igcl",
            "clients",
            "engines",
            "nvml-power",
        ][self as usize]
    }
    fn dependency(self) -> &'static str {
        [
            "setupapi.dll",
            "dxgi.dll",
            "dxcore.dll",
            "nvml.dll",
            "nvapi64.dll",
            "atiadlxx.dll",
            "ControlLib.dll",
            "dxcore.dll",
            "dxcore.dll",
            "nvml.dll",
        ][self as usize]
    }
    /// The host must acquire this lease before discovery. Only PnP is passive.
    pub fn budget(self, period_us: u64, duration_us: u64, series: u32) -> Result<Budget, Fault> {
        if period_us < self.cadence().min_us
            || period_us > self.cadence().max_us
            || series == 0
            || series as usize > MAX_SERIES
        {
            return Err(Fault::Invalid);
        }
        let mut activities = BTreeSet::from([Activity::Background]);
        if matches!(
            self,
            Self::Adl | Self::Nvml | Self::NvmlPower | Self::Nvapi | Self::Igcl
        ) {
            activities.insert(Activity::LowLevel);
        }
        Ok(Budget {
            activities,
            period_us,
            duration_us,
            series,
            write_bytes: [0; 2],
            exclusive: self.conflicts(),
        })
    }
    fn conflicts(self) -> Vec<String> {
        match self {
            Self::Nvml | Self::NvmlPower | Self::Nvapi => vec![
                "sensor.low-level".into(),
                "phase1.nvml".into(),
                "nvidia.driver".into(),
            ],
            Self::Adl => vec!["sensor.low-level".into(), "amd.adl".into()],
            Self::Igcl => vec!["sensor.low-level".into(), "intel.igcl".into()],
            Self::Compute | Self::Engines => vec!["dxcore.engines".into()],
            _ => vec![],
        }
    }
    fn cadence(self) -> Cadence {
        let default_us = match self {
            Self::Compute | Self::Engines => 1_000_000,
            Self::Graphics | Self::Nvapi => 30_000_000,
            _ => 5_000_000,
        };
        Cadence {
            min_us: if self == Self::NvmlPower {
                5_000_000
            } else {
                1_000_000
            },
            default_us,
            max_us: 300_000_000,
            stale_us: default_us * 3,
        }
    }
}
fn capability(q: Quality) -> Capability {
    match q {
        Quality::Good => Capability::Available,
        Quality::Denied => Capability::Denied,
        Quality::Gone => Capability::Gone,
        Quality::Unsupported => Capability::Unsupported,
        Quality::Failed | Quality::Invalid => Capability::Failed,
        _ => Capability::Unavailable,
    }
}

#[cfg_attr(
    not(all(windows, target_arch = "x86_64", target_env = "msvc")),
    allow(dead_code)
)]
struct Reading<'a> {
    key: &'a str,
    label: &'a str,
    original: &'a str,
    unit: &'a str,
    note: &'a str,
    quality: Quality,
    number: f64,
    text: &'a str,
    pid: u32,
    birth: u64,
    interval: u64,
}
#[cfg(any(test, all(windows, target_arch = "x86_64", target_env = "msvc")))]
fn valid_runtime(text: &str, uptime_ms: u64) -> bool {
    text.parse::<u64>()
        .is_ok_and(|n| n <= uptime_ms.saturating_add(1000).saturating_mul(1000))
}

fn valid(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 512 && !s.chars().any(char::is_control)
}
#[derive(Default)]
struct Frame {
    devices: BTreeMap<String, Device>,
    rows: BTreeMap<String, (Descriptor, Sample)>,
}
#[cfg_attr(
    not(all(windows, target_arch = "x86_64", target_env = "msvc")),
    allow(dead_code)
)]
impl Frame {
    fn insert(&mut self, source: Source, boot: &str, r: Reading<'_>) -> Result<(), Fault> {
        if self.rows.len() >= MAX_SERIES {
            return Err(Fault::Exhausted);
        }
        let Reading {
            key,
            label,
            original,
            unit,
            note,
            mut quality,
            number,
            text,
            pid,
            birth,
            interval,
        } = r;
        if ![key, label, original, unit, note].into_iter().all(valid) || (birth == 0) != (pid == 0)
        {
            return Err(Fault::Invalid);
        }
        let npu = key.starts_with("npu.");
        let generic = key.starts_with("compute.");
        self.devices.entry(key.into()).or_insert_with(|| Device {
            local_id: key.into(),
            kind: if npu {
                DeviceKind::Npu
            } else if generic {
                DeviceKind::Sensor
            } else {
                DeviceKind::Gpu
            },
            anchor: Anchor::Boot {
                boot: boot.into(),
                key: key.into(),
            },
            label: label.into(),
            state: Capability::Available,
        });
        if source == Source::Graphics {
            if let Some(target) = display_target(key, original) {
                self.devices.insert(
                    target.clone(),
                    Device {
                        local_id: target.clone(),
                        kind: DeviceKind::Display,
                        anchor: Anchor::Boot {
                            boot: boot.into(),
                            key: target,
                        },
                        label: "Active display target".into(),
                        state: capability(quality),
                    },
                );
            }
        }
        let mut device = key.to_string();
        let mut id = format!("{key}/{original}");
        if pid != 0 {
            device = format!("task.{pid}.{birth}");
            self.devices
                .entry(device.clone())
                .or_insert_with(|| Device {
                    local_id: device.clone(),
                    kind: DeviceKind::Process,
                    anchor: Anchor::Task {
                        boot: boot.into(),
                        id: pid,
                        creation_ticks: birth.to_string(),
                    },
                    label: "Graphics client".into(),
                    state: Capability::Available,
                });
            id.push_str(&format!("/{device}"));
        }
        if self.devices.len() > MAX_SERIES {
            return Err(Fault::Exhausted);
        }
        if !valid(&id) {
            return Err(Fault::Invalid);
        }
        let kind = match unit {
            "enum" => Kind::Enumeration,
            "bool" => Kind::Boolean,
            _ if !text.is_empty() => Kind::Cumulative {
                bits: if unit == "replays" { 32 } else { 64 },
                wraps: false,
            },
            _ => Kind::Gauge,
        };
        let value = if quality != Quality::Good {
            None
        } else {
            let v = match kind {
                Kind::Enumeration if valid(text) => Some(Value::Enumeration(text.into())),
                Kind::Boolean if number == 0. || number == 1. => Some(Value::Boolean(number != 0.)),
                Kind::Cumulative { bits, .. }
                    if text.parse::<u64>().is_ok_and(|v| {
                        v.leading_zeros() >= 64 - u32::from(bits) && v.to_string() == text
                    }) =>
                {
                    Some(Value::Count(text.into()))
                }
                Kind::Gauge
                    if number.is_finite()
                        && (unit != "%" || (0.0..=100.).contains(&number))
                        && (unit != "B" || (0.0..=MAX_SAFE_INTEGER as f64).contains(&number)) =>
                {
                    Some(Value::Gauge(number))
                }
                _ => None,
            };
            if v.is_none() {
                quality = Quality::Invalid
            }
            v
        };
        let class = if original.ends_with(".unresolved")
            || original == "QueryDisplayConfig.activeTargets"
        {
            Class::Derived
        } else if source == Source::Power
            || original.starts_with("Query")
            || original.starts_with("DXCore.")
        {
            Class::OperatingSystem
        } else {
            Class::DriverReport
        };
        let semantics = format!("{original} on {key}. {note}");
        if !valid(&semantics) {
            return Err(Fault::Invalid);
        }
        let descriptor = Descriptor {
            id: id.clone(),
            device,
            original_id: original.into(),
            original_unit: unit.into(),
            unit: unit.into(),
            taxonomy: if npu {
                "npu"
            } else if generic {
                "accelerator"
            } else {
                "gpu"
            }
            .into(),
            semantics,
            name: original.into(),
            description: note.into(),
            source: source.name().into(),
            class,
            kind,
            state: capability(quality),
            verification: if quality == Quality::Good {
                Verification::Observed
            } else {
                Verification::Unverified
            },
            cadence: source.cadence(),
        };
        let sample = Sample {
            id: id.clone(),
            quality,
            value,
            interval_us: interval,
            age_us: 0,
            uncertainty: None,
        };
        if self.rows.insert(id, (descriptor, sample)).is_some() {
            return Err(Fault::Conflict);
        }
        Ok(())
    }
}

type Capture = fn(Source, &str, &Cancellation) -> Result<Frame, Fault>;
fn capture(source: Source, boot: &str, cancel: &Cancellation) -> Result<Frame, Fault> {
    // The narrow leaf requires a validated PCI target and its own owner lifetime.
    if source == Source::NvmlPower {
        return Err(Fault::Denied);
    }
    #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
    {
        ffi::read(source, boot, cancel)
    }
    #[cfg(not(all(windows, target_arch = "x86_64", target_env = "msvc")))]
    {
        let _ = (source, boot, cancel);
        Err(Fault::Unsupported)
    }
}

/// One source per leaf process. Only Power is intended for passive monitoring.
pub struct Graphics {
    source: Source,
    boot: String,
    reader: Capture,
    generation: u64,
    sequence: u64,
    initialized: bool,
    catalog: Option<Catalog>,
    last: Option<Stamp>,
    fault: Option<Fault>,
    counters: BTreeMap<String, u64>,
    refresh: bool,
    costs: BTreeMap<String, u32>,
}
impl Graphics {
    pub fn new(source: Source, boot: String) -> Self {
        Self {
            source,
            boot,
            reader: capture,
            generation: 0,
            sequence: 0,
            initialized: false,
            catalog: None,
            last: None,
            fault: None,
            counters: BTreeMap::new(),
            refresh: false,
            costs: BTreeMap::new(),
        }
    }
    fn clear(&mut self) {
        self.catalog = None;
        self.sequence = 0;
        self.last = None;
        self.refresh = false;
        self.counters.clear();
    }
    fn acquire(&mut self, operation: &str, cancel: &Cancellation) -> Result<Frame, Fault> {
        let start = Instant::now();
        let result = (self.reader)(self.source, &self.boot, cancel);
        let us = start.elapsed().as_micros().min(u32::MAX as u128) as u32;
        self.costs.insert(format!("{operation}.last_us"), us);
        let peak = self
            .costs
            .entry(format!("{operation}.peak_us"))
            .or_default();
        *peak = (*peak).max(us);
        let attempts = self
            .costs
            .entry(format!("{operation}.attempts"))
            .or_default();
        *attempts = attempts.saturating_add(1);
        if result.is_err() {
            let errors = self.costs.entry(format!("{operation}.faults")).or_default();
            *errors = errors.saturating_add(1);
        }
        result
    }
    fn discover(&mut self, cancel: &Cancellation) -> Response {
        let source = self.source;
        let frame = self.acquire("discover", cancel)?;
        cancel.check()?;
        if frame.rows.is_empty() {
            return Err(Fault::Unavailable);
        }
        let mut c = Catalog {
            provider: format!("graphics.{}", source.name()),
            provider_version: env!("CARGO_PKG_VERSION").into(),
            generation: self.generation,
            modes: vec![Mode::Poll, Mode::OnDemand],
            dependencies: BTreeMap::from([(source.dependency().into(), Capability::Available)]),
            privileges: BTreeMap::new(),
            conflicts: source.conflicts(),
            devices: frame.devices.into_values().collect(),
            metrics: frame.rows.into_values().map(|(d, _)| d).collect(),
        };
        if self.catalog.as_ref() != Some(&c) {
            if self.generation >= MAX_SAFE_INTEGER {
                return Err(Fault::Exhausted);
            }
            c.generation += 1;
            c.validate()?;
            if serde_json::to_vec(&c).map_err(|_| Fault::Invalid)?.len() > MAX_FRAME - 128 {
                return Err(Fault::Exhausted);
            }
            self.clear();
            self.generation = c.generation;
            self.catalog = Some(c.clone());
        }
        self.refresh = false;
        Ok(Reply::Catalog(c))
    }
    fn sample(&mut self, ids: Vec<String>, stamp: Stamp, cancel: &Cancellation) -> Response {
        let c = self.catalog.as_ref().ok_or(Fault::Unavailable)?;
        if stamp.boot != self.boot || self.last.as_ref().is_some_and(|p| p.run != stamp.run) {
            return Err(Fault::Incompatible);
        }
        if ids.is_empty()
            || ids.len() > MAX_SERIES
            || !valid(&stamp.run)
            || stamp.mono_us.max(stamp.utc_us) > MAX_SAFE_INTEGER
            || self
                .last
                .as_ref()
                .is_some_and(|p| p.mono_us >= stamp.mono_us)
            || ids.iter().collect::<BTreeSet<_>>().len() != ids.len()
        {
            return Err(Fault::Invalid);
        }
        let mut selected = Vec::with_capacity(ids.len());
        for id in &ids {
            let idx = c
                .metrics
                .binary_search_by(|d| d.id.cmp(id))
                .map_err(|_| Fault::Unsupported)?;
            selected.push(idx);
        }
        if self.sequence >= MAX_SAFE_INTEGER {
            return Err(Fault::Exhausted);
        }
        let start = Instant::now();
        let frame = self.acquire("sample", cancel)?;
        let c = self.catalog.as_ref().ok_or(Fault::Unavailable)?;
        cancel.check()?;
        let elapsed = start.elapsed().as_micros();
        let gap = self.last.as_ref().is_none_or(|p| {
            let dt = stamp.mono_us - p.mono_us;
            dt > self.source.cadence().stale_us || stamp.discontinuity(p)
        }) || self.fault.is_some();
        if gap {
            self.counters.clear()
        }
        self.refresh |= frame.rows.len() != c.metrics.len()
            || frame.rows.keys().ne(c.metrics.iter().map(|m| &m.id));
        // A reused LUID or PCI location must not silently inherit a prior descriptor.
        let changed: BTreeSet<_> = c
            .devices
            .iter()
            .filter(|d| frame.devices.get(&d.local_id) != Some(*d))
            .map(|d| d.local_id.as_str())
            .collect();
        self.refresh |= !changed.is_empty();
        self.counters.retain(|id, _| {
            frame
                .rows
                .get(id)
                .is_some_and(|(_, s)| s.quality == Quality::Good)
                && id
                    .split_once('/')
                    .is_some_and(|(key, _)| !changed.contains(key))
        });
        let mut samples = Vec::with_capacity(ids.len());
        for idx in selected {
            let d = &c.metrics[idx];
            let mut v = if let Some((next, s)) = frame.rows.get(&d.id) {
                if next != d {
                    self.refresh = true
                }
                let mut v = s.clone();
                if next.kind != d.kind
                    || next.unit != d.unit
                    || next.semantics != d.semantics
                    || (v.quality == Quality::Good && d.state != Capability::Available)
                {
                    v.quality = Quality::Unavailable;
                }
                v
            } else {
                self.refresh = true;
                Sample {
                    id: d.id.clone(),
                    quality: Quality::Gone,
                    value: None,
                    interval_us: 0,
                    age_us: 0,
                    uncertainty: None,
                }
            };
            if d.id
                .split_once('/')
                .is_some_and(|(key, _)| changed.contains(key))
            {
                v.quality = Quality::Gone;
            }
            if elapsed > u128::from(d.cadence.stale_us) && v.quality == Quality::Good {
                v.quality = Quality::Stale
            }
            if v.quality != Quality::Good {
                v.value = None;
                self.counters.remove(&d.id);
            } else if let Some(Value::Count(n)) = &v.value {
                let n = n.parse().map_err(|_| Fault::Invalid)?;
                if self
                    .counters
                    .insert(d.id.clone(), n)
                    .is_some_and(|old| n < old)
                {
                    v.quality = Quality::Reset;
                    v.value = None;
                }
            }
            samples.push(v);
        }
        self.sequence += 1;
        self.last = Some(stamp.clone());
        Ok(Reply::Batch(Batch {
            provider: c.provider.clone(),
            provider_version: c.provider_version.clone(),
            generation: c.generation,
            sequence: self.sequence,
            stamp,
            gap,
            samples,
        }))
    }
    fn request(&mut self, r: Request, cancel: &Cancellation) -> Response {
        if r == Request::Shutdown {
            self.clear();
            self.initialized = false;
            return Ok(Reply::Stopped);
        }
        cancel.check()?;
        match r {
            Request::Initialize | Request::Recover => {
                if !valid(&self.boot) {
                    return Err(Fault::Invalid);
                }
                if r == Request::Recover {
                    self.clear()
                }
                self.initialized = true;
                Ok(Reply::Ready)
            }
            Request::Health => Ok(Reply::Health(Health {
                state: match self.fault {
                    Some(Fault::Denied) => Capability::Denied,
                    Some(Fault::Unsupported) => Capability::Unsupported,
                    Some(Fault::Unavailable | Fault::Dependency) => Capability::Unavailable,
                    Some(_) => Capability::Failed,
                    None if self.initialized => Capability::Available,
                    _ => Capability::Unavailable,
                },
                last_fault: self.fault,
                diagnostics: {
                    let mut d = self.costs.clone();
                    d.insert("rediscover".into(), self.refresh as u32);
                    d
                },
            })),
            _ if !self.initialized => Err(Fault::Unavailable),
            Request::Discover => self.discover(cancel),
            Request::Sample { ids, stamp } => self.sample(ids, stamp, cancel),
            _ => Err(Fault::Unsupported),
        }
    }
}
impl Provider for Graphics {
    fn handle(&mut self, r: Request, cancel: &Cancellation) -> Response {
        let health = r == Request::Health;
        let result = self.request(r, cancel);
        if !health {
            self.fault = result.as_ref().err().copied();
            if matches!(
                self.fault,
                Some(Fault::Disconnected | Fault::Timeout | Fault::Failed | Fault::Dependency)
            ) {
                self.clear();
                self.refresh = true;
            }
            if self.fault.is_some() {
                self.counters.clear();
            }
        }
        result
    }
}
pub mod activity;
pub mod host;
#[cfg(test)]
mod tests;
pub mod xrt;
/// Return task-local IDs and the adapters whose per-process engine clocks
/// advanced in the same window. This cannot establish a DMA transfer or its direction.
/// Input must be a pair of adjacent batches from this provider, with their catalog.
pub fn multi_adapter_activity(
    c: &Catalog,
    old: &Batch,
    new: &Batch,
) -> Result<BTreeMap<String, BTreeSet<String>>, Fault> {
    if c.provider != "graphics.clients" {
        return Err(Fault::Incompatible);
    }
    let (metrics, batch) = activity::utilization(c, old, new)?;
    let mut active: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let devices: BTreeMap<_, _> = c.devices.iter().map(|d| (d.local_id.as_str(), d)).collect();
    for (d, s) in metrics.metrics.iter().zip(&batch.samples) {
        if !d
            .original_id
            .ends_with(".AdapterEngineRunningTimeByProcessMicroseconds")
            || !matches!(s.value, Some(Value::Gauge(x)) if x>0.)
        {
            continue;
        }
        let (adapter, _) = d.id.split_once('/').ok_or(Fault::Invalid)?;
        if !matches!(devices[d.device.as_str()].anchor, Anchor::Task { .. })
            || !d.id.ends_with(&format!("/{}/busy", d.device))
            || !devices
                .get(adapter)
                .is_some_and(|v| matches!(v.anchor, Anchor::Boot { .. }))
        {
            return Err(Fault::Invalid);
        }
        active
            .entry(d.device.clone())
            .or_default()
            .insert(adapter.to_string());
    }
    active.retain(|_, adapters| adapters.len() > 1);
    Ok(active)
}
/// Derive active target edges only for this exact DisplayConfig catalog epoch.
/// The endpoint denotes the path target, never a persistent monitor identity.
pub fn display_links(c: &Catalog) -> Result<Envelope<Vec<astral_sentinel::topology::Link>>, Fault> {
    use astral_sentinel::topology::{Endpoint, Link, Relation};
    if c.provider != "graphics.dxgi" {
        return Err(Fault::Incompatible);
    }
    c.validate()?;
    let mut links = Vec::new();
    let endpoint = |device: String| Endpoint {
        provider: c.provider.clone(),
        generation: c.generation,
        device,
    };
    for d in &c.metrics {
        if d.state != Capability::Available {
            continue;
        }
        if let Some(target) = display_target(&d.device, &d.original_id) {
            links.push(Link {
                from: endpoint(d.device.clone()),
                to: endpoint(target),
                relation: Relation::DrivesDisplay,
                source: d.original_id.clone(),
                verification: d.verification,
            });
        }
    }
    Ok(Envelope::new(links))
}
fn display_target(key: &str, id: &str) -> Option<String> {
    let target = id
        .strip_prefix("QueryDisplayConfig.target[")?
        .strip_suffix("].outputTechnology")?
        .parse::<u32>()
        .ok()?;
    Some(format!("{key}.target.{target}"))
}
