//! PresentMon console 2.6.1. A single target per session, one event per CSV row.
pub mod analysis;
pub mod attribution;
#[doc(hidden)]
pub mod recording;
mod schema;
pub mod sequence;
use astral_sentinel::v1::*;
use schema::*;
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex, Weak};

pub const NAME: &str = "graphics.presentmon";
pub const VERSION_ID: &str = concat!(env!("CARGO_PKG_VERSION"), "+pm2.6.1");
pub const MAX_LINE: usize = 4096;
pub const STALE_US: u64 = 2_000_000;
/// Reserve before opening the console. Hosts must admit this through their shared
/// governor, including the ETW exclusion with T5. No worker-local grant.
pub fn capture_budget(
    seconds: u32,
    drive: usize,
) -> Result<astral_sentinel::admission::Budget, Fault> {
    use astral_sentinel::admission::{Activity::*, Budget};
    if !(1..=60).contains(&seconds) || drive > 1 {
        return Err(Fault::Invalid);
    }
    let mut write_bytes = [0; 2];
    write_bytes[drive] = 96 * 1024 * 1024;
    Ok(Budget {
        activities: [HighFrequency, Etw, Storage].into(),
        duration_us: (u64::from(seconds) + 8) * 1_000_000,
        period_us: 1000,
        series: 48,
        write_bytes,
        exclusive: vec!["AstralForge.Sentinel.T5".into()],
    })
}
const QUEUE: usize = 256;

/// The supervisor pins the target handle and supplies its real creation FILETIME.
/// Timestamps in the provider are in the host clock, QPC is preserved separately.
pub struct PresentMon {
    catalog: Catalog,
    pid: u32,
    columns: Vec<String>,
    active: bool,
    subscription: HashSet<String>,
    queue: VecDeque<(u64, Vec<Sample>)>,
    sequence: u64,
    last_stamp: Option<Stamp>,
    gap: bool,
    health: Health,
}

/// Only the provider owns the session. A pipe reader cannot extend a revoked lease.
pub struct FrameInput(Weak<Mutex<PresentMon>>);
struct Shared(Arc<Mutex<PresentMon>>);

impl FrameInput {
    /// Publish the console's real header only after Runtime::connect admitted
    /// the pending adapter. Rediscover and subscribe before unblocking CSV rows.
    pub fn bind_header(&self, header: &str) -> Result<(), Fault> {
        let owner = self.0.upgrade().ok_or(Fault::Disconnected)?;
        let mut p = owner.lock().map_err(|_| Fault::Failed)?;
        if !p.active || !p.columns.is_empty() {
            return Err(Fault::Conflict);
        }
        let anchor = p.catalog.devices[0].anchor.clone();
        let mut bound = PresentMon::new(anchor, header, Verification::Observed)?;
        bound.catalog.generation = p.catalog.generation + 1;
        bound.active = true;
        bound.health.state = Capability::Available;
        bound.health.diagnostics = std::mem::take(&mut p.health.diagnostics);
        bound.gap = p.gap;
        *p = bound;
        Ok(())
    }

    /// The supervisor must stop the owned trace on revocation, even while the
    /// pipe is silent. Checking this handle never extends the runtime lease.
    pub fn is_attached(&self) -> bool {
        self.0
            .upgrade()
            .is_some_and(|owner| owner.lock().is_ok_and(|p| p.active))
    }

    pub fn ingest(&self, line: &str, mono_us: u64) -> Result<(), Fault> {
        let owner = self.0.upgrade().ok_or(Fault::Disconnected)?;
        let mut p = owner.lock().map_err(|_| Fault::Failed)?;
        p.ingest(line, mono_us)
    }
    pub fn disconnect(&self, fault: Fault) -> Result<(), Fault> {
        let owner = self.0.upgrade().ok_or(Fault::Disconnected)?;
        owner.lock().map_err(|_| Fault::Failed)?.disconnect(fault);
        Ok(())
    }
}
impl Provider for Shared {
    fn handle(&mut self, r: Request, cancel: &Cancellation) -> Response {
        self.0.lock().map_err(|_| Fault::Failed)?.handle(r, cancel)
    }
}
impl PresentMon {
    /// Split before Runtime::connect. Only bounded in-memory operations hold the
    /// lock. Never hold it while reading the console, writing files or calling IPC.
    pub fn split(self) -> (impl Provider, FrameInput) {
        let owner = Arc::new(Mutex::new(self));
        let input = FrameInput(Arc::downgrade(&owner));
        (Shared(owner), input)
    }
    pub fn new(anchor: Anchor, header: &str, evidence: Verification) -> Result<Self, Fault> {
        Self::build(anchor, parse_header(header)?, evidence)
    }

    /// An observed session starts without a schema. This lets the host admit
    /// ETW before launching any process, without claiming a capability in advance.
    pub fn pending(anchor: Anchor) -> Result<Self, Fault> {
        let mut p = Self::build(anchor, vec![], Verification::Observed)?;
        for metric in &mut p.catalog.metrics {
            metric.state = Capability::Unavailable;
        }
        for capability in p
            .catalog
            .dependencies
            .values_mut()
            .chain(p.catalog.privileges.values_mut())
        {
            *capability = Capability::Unavailable;
        }
        Ok(p)
    }

    fn build(anchor: Anchor, columns: Vec<String>, evidence: Verification) -> Result<Self, Fault> {
        let Anchor::Task {
            ref boot,
            id: pid,
            ref creation_ticks,
        } = anchor
        else {
            return Err(Fault::Invalid);
        };
        if pid == 0
            || !token(boot)
            || creation_ticks.parse::<u64>().unwrap_or(0) == 0
            || creation_ticks.len() > 20
            || !creation_ticks.bytes().all(|b| b.is_ascii_digit())
            || creation_ticks.starts_with('0')
            || !matches!(
                evidence,
                Verification::Synthetic | Verification::Recorded | Verification::Observed
            )
        {
            return Err(Fault::Invalid);
        }
        let device = format!("process.{boot}.{pid}.{creation_ticks}");
        let catalog = Catalog {
            provider: NAME.into(),
            provider_version: VERSION_ID.into(),
            generation: 0,
            modes: vec![Mode::Event],
            dependencies: BTreeMap::from([(
                "PresentMon.console.2.6.1".into(),
                Capability::Available,
            )]),
            privileges: if evidence == Verification::Observed {
                BTreeMap::from([("ETW.realtime".into(), Capability::Available)])
            } else {
                BTreeMap::new()
            },
            conflicts: if evidence == Verification::Observed {
                vec!["AstralForge.Sentinel.T5".into()]
            } else {
                vec![]
            },
            metrics: descriptors(&columns, &device, evidence),
            devices: vec![Device {
                local_id: device,
                kind: DeviceKind::Process,
                anchor,
                label: "Target process".into(),
                state: Capability::Available,
            }],
        };
        Ok(Self {
            catalog,
            pid,
            columns,
            active: false,
            subscription: HashSet::new(),
            queue: VecDeque::new(),
            sequence: 0,
            last_stamp: None,
            gap: false,
            health: Health {
                state: Capability::Unavailable,
                last_fault: None,
                diagnostics: BTreeMap::new(),
            },
        })
    }

    fn count(&mut self, key: &str) {
        let n = self.health.diagnostics.entry(key.into()).or_default();
        *n = n.saturating_add(1)
    }

    pub fn disconnect(&mut self, reason: Fault) {
        self.active = false;
        self.queue.clear();
        self.subscription.clear();
        self.gap = true;
        self.health.last_fault = Some(reason);
        self.health.state = match reason {
            Fault::Denied => Capability::Denied,
            Fault::Unsupported => Capability::Unsupported,
            Fault::Dependency | Fault::Unavailable | Fault::Cancelled => Capability::Unavailable,
            Fault::Disconnected => Capability::Gone,
            _ => Capability::Failed,
        };
        self.count("disconnects");
    }

    /// Nonblocking ingress. The timestamp is the observation time in the host run.
    pub fn ingest(&mut self, line: &str, mono_us: u64) -> Result<(), Fault> {
        if !self.active || self.subscription.is_empty() {
            return Err(Fault::Conflict);
        }
        if mono_us > MAX_SAFE_INTEGER
            || self.queue.back().is_some_and(|(t, _)| *t > mono_us)
            || self
                .last_stamp
                .as_ref()
                .is_some_and(|s| s.mono_us > mono_us)
        {
            self.gap = true;
            return Err(Fault::Invalid);
        }
        let samples = match decode(&self.columns, line, self.pid, &self.subscription) {
            Ok(s) => s,
            Err(e) => {
                self.gap = true;
                self.count("invalid_rows");
                return Err(e);
            }
        };
        if self.queue.len() == QUEUE {
            self.queue.pop_front();
            self.gap = true;
            self.count("overruns");
        }
        self.queue.push_back((mono_us, samples));
        Ok(())
    }

    fn next(&mut self, stamp: Stamp) -> Response {
        let Anchor::Task { boot, .. } = &self.catalog.devices[0].anchor else {
            return Err(Fault::Invalid);
        };
        if self.subscription.is_empty() {
            return Err(Fault::Conflict);
        }
        if *boot != stamp.boot
            || !token(&stamp.run)
            || stamp.mono_us > MAX_SAFE_INTEGER
            || stamp.utc_us == 0
            || stamp.utc_us > MAX_SAFE_INTEGER
            || self
                .last_stamp
                .as_ref()
                .is_some_and(|s| s.run != stamp.run || s.mono_us > stamp.mono_us)
        {
            return Err(Fault::Invalid);
        }
        if self
            .last_stamp
            .as_ref()
            .is_some_and(|old| stamp.discontinuity(old))
        {
            self.gap = true;
            self.count("clock_changes");
        }
        let Some((time, _)) = self.queue.front() else {
            self.last_stamp = Some(stamp);
            return Ok(Reply::Idle);
        };
        let age = stamp
            .mono_us
            .checked_sub(*time)
            .filter(|v| *v <= stamp.utc_us)
            .ok_or(Fault::Invalid)?;
        if self.sequence >= MAX_SAFE_INTEGER {
            return Err(Fault::Exhausted);
        }
        let (_, mut samples) = self.queue.pop_front().ok_or(Fault::Failed)?;
        if age >= STALE_US {
            self.gap = true;
            self.count("stale");
        }
        for s in &mut samples {
            s.age_us = age;
            if age >= STALE_US {
                s.quality = Quality::Stale;
                s.value = None
            }
        }
        self.last_stamp = Some(stamp.clone());
        self.sequence += 1;
        Ok(Reply::Batch(Batch {
            provider: NAME.into(),
            provider_version: VERSION_ID.into(),
            generation: self.catalog.generation,
            sequence: self.sequence,
            stamp,
            gap: std::mem::take(&mut self.gap),
            samples,
        }))
    }
}

impl Provider for PresentMon {
    fn handle(&mut self, request: Request, cancel: &Cancellation) -> Response {
        if request == Request::Shutdown {
            self.queue.clear();
            self.subscription.clear();
            self.active = false;
            self.health.state = Capability::Unavailable;
            return Ok(Reply::Stopped);
        }
        if request == Request::Health {
            return Ok(Reply::Health(self.health.clone()));
        }
        if let Err(e) = cancel.check() {
            self.disconnect(e);
            return Err(e);
        }
        match request {
            Request::Initialize | Request::Recover => {
                if self.active {
                    return Err(Fault::Conflict);
                }
                if self.catalog.generation >= MAX_SAFE_INTEGER {
                    return Err(Fault::Exhausted);
                }
                self.gap |= self.catalog.generation > 0;
                self.catalog.generation += 1;
                self.active = true;
                self.health.last_fault = None;
                self.health.state = if self.columns.is_empty() {
                    Capability::Unavailable
                } else {
                    Capability::Available
                };
                self.last_stamp = None;
                self.sequence = 0;
                Ok(Reply::Ready)
            }
            _ if !self.active => Err(self.health.last_fault.unwrap_or(Fault::Unavailable)),
            Request::Discover => Ok(Reply::Catalog(self.catalog.clone())),
            Request::Subscribe {
                mode: Mode::Event,
                ids,
            } => {
                if self.columns.is_empty() {
                    return Err(Fault::Unavailable);
                }
                if !self.subscription.is_empty() {
                    return Err(Fault::Conflict);
                }
                if ids.is_empty() || ids.len() > self.catalog.metrics.len() {
                    return Err(Fault::Invalid);
                }
                let mut selected = HashSet::new();
                for id in ids {
                    let d = self
                        .catalog
                        .metrics
                        .iter()
                        .find(|d| d.id == id)
                        .ok_or(Fault::Invalid)?;
                    if d.state != Capability::Available {
                        return Err(Fault::Unsupported);
                    }
                    if !selected.insert(id) {
                        return Err(Fault::Invalid);
                    }
                }
                self.subscription = selected;
                Ok(Reply::Ready)
            }
            Request::Next { stamp } => self.next(stamp),
            Request::Unsubscribe => {
                self.queue.clear();
                self.subscription.clear();
                self.gap = true;
                Ok(Reply::Ready)
            }
            _ => Err(Fault::Unsupported),
        }
    }
}

pub fn token(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 96
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
}
