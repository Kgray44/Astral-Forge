//! T10 entry point. Native reads stay in fixed T0 worker processes.
//! One controller per runtime. The same guard covers discovery, rediscovery and samples.
use super::*;
use astral_sentinel::{
    admission::Conditions,
    runtime::Runtime,
    worker::{serve, Worker},
};
use std::{
    collections::VecDeque,
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};

const LEAF: &str = "graphics-leaf";
const POWER: &str = "SPDRP_DEVICE_POWER_DATA.PD_MostRecentPowerState";
const MAX_CHANGES: usize = 128;
const BACKOFF: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Profile {
    #[default]
    Passive,
    Standard,
    Gaming,
    Engineering,
}
impl Profile {
    /// None means disabled. These are minimum intervals for complete source reads.
    pub fn period(self, source: Source) -> Option<u64> {
        use Source::*;
        let seconds = match (self, source) {
            (Self::Passive, Power) => 5,
            (Self::Passive, _) => return None,
            (Self::Standard, Power) => 2,
            (_, Power) => 1,
            (Self::Standard, Engines) => 2,
            (Self::Standard, Graphics) => 60,
            // Explicit PCI-bound leaf only. This does not grant LowLevel.
            (Self::Standard, NvmlPower) => 5,
            (_, NvmlPower) => return None,
            (Self::Standard, _) => return None,
            (Self::Gaming, Engines) => 1,
            (Self::Gaming, Graphics) => 60,
            (Self::Gaming, Nvml | Adl | Igcl) => 5,
            (Self::Gaming, _) => return None,
            (Self::Engineering, Graphics | Nvapi) => 30,
            (Self::Engineering, Clients) => 10,
            (Self::Engineering, Compute | Engines) => 1,
            (Self::Engineering, _) => 5,
        };
        Some(seconds * 1_000_000)
    }
}
/// Windows' last reported device power state. D0 is not evidence of GPU work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    D0,
    D1,
    D2,
    D3,
    Unknown,
}
impl Power {
    pub(crate) fn from_report(raw: &str) -> Self {
        match raw {
            "D0" => Self::D0,
            "D1" => Self::D1,
            "D2" => Self::D2,
            "D3" => Self::D3,
            _ => Self::Unknown,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub device: String,
    pub from: Power,
    pub to: Power,
    pub stamp: Stamp,
}
#[derive(Default)]
struct Tracker {
    stamp: Option<Stamp>,
    received: Option<Instant>,
    // Snapshot continuity for graphics-only and whole-machine enumeration.
    display_epoch: u64,
    compute_epoch: u64,
    refreshing: bool,
    sequence: u64,
    generation: u64,
    states: BTreeMap<String, (Power, bool)>,
    changes: VecDeque<Change>,
    lost: u32,
    cooldown: BTreeMap<String, Instant>,
    discoveries: BTreeMap<String, Instant>,
    last_sample: BTreeMap<String, Stamp>,
}
impl Tracker {
    fn epoch(&self, source: Source) -> u64 {
        match source {
            Source::Compute | Source::Clients => self.compute_epoch,
            _ => self.display_epoch,
        }
    }
    fn invalidate(&mut self) {
        self.display_epoch += 1;
        self.compute_epoch += 1;
        self.refreshing = false;
        self.stamp = None;
        self.received = None;
        self.states.clear();
    }
    fn ingest(&mut self, c: &Catalog, b: &Batch, period: u64, at: Instant) -> Result<(), Fault> {
        if c.provider != "graphics.pnp" {
            return Err(Fault::Incompatible);
        }
        c.validate()?.check(c, b)?;
        let continuous = self.stamp.as_ref().is_some_and(|old| {
            !b.gap
                && self.received.is_some_and(|then| {
                    at.saturating_duration_since(then).as_micros() < u128::from(period * 2)
                })
                && self.sequence + 1 == b.sequence
                && c.generation == self.generation
                && !b.stamp.discontinuity(old)
                && b.stamp.mono_us.saturating_sub(old.mono_us) >= period
                && b.stamp.mono_us - old.mono_us < period * 2
        });
        let by_id: BTreeMap<_, _> = b.samples.iter().map(|s| (&s.id, s)).collect();
        let mut next = BTreeMap::new();
        for m in c.metrics.iter().filter(|m| m.original_id == POWER) {
            let value = by_id
                .get(&m.id)
                .filter(|s| s.quality == Quality::Good && s.age_us == 0)
                .and_then(|s| s.value.as_ref());
            let new = match value {
                Some(Value::Enumeration(d)) => Power::from_report(d),
                _ => Power::Unknown,
            };
            let prev = self
                .states
                .get(&m.device)
                .filter(|_| continuous)
                .map(|v| v.0)
                .unwrap_or(Power::Unknown);
            if new != prev && prev != Power::Unknown && new != Power::Unknown {
                if self.changes.len() == MAX_CHANGES {
                    self.changes.pop_front();
                    self.lost = self.lost.saturating_add(1);
                }
                self.changes.push_back(Change {
                    device: m.device.clone(),
                    from: prev,
                    to: new,
                    stamp: b.stamp.clone(),
                });
            }
            next.insert(
                m.device.clone(),
                (new, new == Power::D0 && prev == Power::D0),
            );
        }
        if next.len() != c.devices.len() || next.is_empty() {
            return Err(Fault::Unavailable);
        }
        // No counter pair may cross a lost power observation, including a
        // brief sleep followed by two D0s between slower vendor samples.
        let lost_ready = |displays_only: bool| {
            self.states.iter().any(|(key, (_, ready))| {
                *ready
                    && (!displays_only || key.starts_with("pci."))
                    && !next.get(key).is_some_and(|(_, ok)| *ok)
            })
        };
        if lost_ready(true) {
            self.display_epoch += 1;
        }
        if lost_ready(false) {
            self.compute_epoch += 1;
        }
        self.states = next;
        self.received = Some(at);
        self.sequence = b.sequence;
        self.generation = b.generation;
        self.stamp = Some(b.stamp.clone());
        Ok(())
    }
    // T0 charges per requested series. Each native snapshot reads the entire
    // source, so rotating series must also respect the source-wide floor.
    fn admit(
        &mut self,
        profile: Profile,
        source: Source,
        r: &Request,
        at: Instant,
    ) -> Result<(), Fault> {
        let now = if let Request::Sample { stamp, .. } = r {
            Some(stamp)
        } else {
            None
        };
        self.allow(profile, source, now)?;
        let period = profile.period(source).ok_or(Fault::Denied)?;
        let name = source.name();
        if let Some(stamp) = now {
            if let Some(old) = self.last_sample.get(name) {
                if stamp.elapsed(old)? < period {
                    return Err(Fault::Exhausted);
                }
            }
            self.last_sample.insert(name.into(), stamp.clone());
        } else if matches!(r, Request::Discover) {
            if self.discoveries.get(name).is_some_and(|old| {
                at.saturating_duration_since(*old) < Duration::from_micros(period)
            }) {
                return Err(Fault::Exhausted);
            }
            self.discoveries.insert(name.into(), at);
        }
        Ok(())
    }
    fn nvidia_target(&self) -> Result<&str, Fault> {
        let mut keys = self.states.keys().filter(|k| k.starts_with("pci.4318."));
        let target = keys.next().ok_or(Fault::Unavailable)?;
        if keys.next().is_some() {
            return Err(Fault::Conflict);
        }
        power::address(target)?;
        Ok(target)
    }

    fn allow(&self, profile: Profile, source: Source, now: Option<&Stamp>) -> Result<(), Fault> {
        profile.period(source).ok_or(Fault::Denied)?;
        if source == Source::Power {
            return Ok(());
        }
        if self
            .cooldown
            .get(source.name())
            .is_some_and(|t| t.elapsed() < BACKOFF)
        {
            return Err(Fault::Unavailable);
        }
        if self.refreshing {
            return Err(Fault::Unavailable);
        }
        let ttl = 2 * profile.period(Source::Power).ok_or(Fault::Denied)?;
        let last = self.stamp.as_ref().ok_or(Fault::Unavailable)?;
        if self
            .received
            .is_none_or(|t| t.elapsed().as_micros() >= u128::from(ttl))
            || now.is_some_and(|t| {
                t.elapsed(last).is_err()
                    || t.discontinuity(last)
                    || t.mono_us.saturating_sub(last.mono_us) >= ttl
            })
        {
            return Err(Fault::Unavailable);
        }
        // Driver enumeration may touch other boards. Require all display-class PCI
        // devices to be ready, including other vendors. Full DXCore also visits NPUs.
        if source == Source::NvmlPower {
            self.nvidia_target()?;
        }
        let mut target = false;
        for (key, (_, ready)) in &self.states {
            let gpu = key.starts_with("pci.");
            if (gpu || matches!(source, Source::Compute | Source::Clients)) && !ready {
                return Err(Fault::Unavailable);
            }
            target |= match source {
                Source::Nvml | Source::NvmlPower | Source::Nvapi => key.starts_with("pci.4318."),
                Source::Adl => key.starts_with("pci.4098."),
                Source::Igcl => key.starts_with("pci.32902."),
                Source::Compute | Source::Clients => true,
                _ => gpu,
            };
        }
        if !target {
            return Err(Fault::Unsupported);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;

pub struct Controller {
    profile: Profile,
    boot: String,
    state: Arc<Mutex<Tracker>>,
}
impl Controller {
    pub fn new(profile: Profile, boot: &str) -> Result<Self, Fault> {
        if !valid(boot) {
            return Err(Fault::Invalid);
        }
        Ok(Self {
            profile,
            boot: boot.into(),
            state: Arc::default(),
        })
    }
    pub fn changes(&self) -> Result<(Vec<Change>, u32), Fault> {
        let mut t = self.state.lock().map_err(|_| Fault::Failed)?;
        Ok((t.changes.drain(..).collect(), std::mem::take(&mut t.lost)))
    }
    /// Invalidate cached evidence immediately on host sleep, reset or adapter change.
    pub fn invalidate(&self) -> Result<(), Fault> {
        self.state.lock().map_err(|_| Fault::Failed)?.invalidate();
        Ok(())
    }
    /// Call after Runtime::advance. Pass the native host's trusted installation directory.
    /// New workers do no discovery until Runtime::connect has acquired its lease.
    pub fn connect(
        &self,
        host: &mut Runtime,
        source: Source,
        install: &Path,
        conditions: &Conditions,
        cancel: &Cancellation,
    ) -> Result<(), Fault> {
        cancel.check()?;
        if source == Source::NvmlPower {
            // No path-only launcher can establish the required PCI binding.
            return Err(Fault::Denied);
        }
        let period = self.profile.period(source).ok_or(Fault::Denied)?;
        let budget = source.budget(period, 300_000_000, MAX_SERIES as u32)?;
        self.state
            .lock()
            .map_err(|_| Fault::Failed)?
            .allow(self.profile, source, None)?;
        let path = install.join(format!(
            "gpu-{}{}",
            source.name(),
            std::env::consts::EXE_SUFFIX
        ));
        let worker = Worker::start(&path, Duration::from_millis(2500))?;
        let bound = self.bind(source, worker, LEAF.into());
        host.connect(
            &format!("graphics.{}", source.name()),
            bound,
            budget,
            conditions,
            cancel,
        )
    }

    /// T10 can retain its existing trusted astral-gpu <source> <boot> launcher.
    /// Supply this guarded worker to Runtime::connect, including for Power.
    pub fn bind_worker(&self, source: Source, worker: Worker) -> impl Provider + 'static {
        self.bind(source, worker, self.boot.clone())
    }
    fn bind<P: Provider>(&self, source: Source, worker: P, leaf_boot: String) -> Bound<P> {
        Bound {
            leaf_boot,
            source,
            worker,
            profile: self.profile,
            boot: self.boot.clone(),
            state: self.state.clone(),
            catalog: None,
            opened_epoch: ReadEpoch::Closed,
        }
    }
}
pub fn leaf(source: Source) -> Result<(), Fault> {
    serve(Graphics::new(source, LEAF.into()))
}
#[derive(Clone, Copy)]
enum ReadEpoch {
    Closed,
    Open(u64),
    Interrupted,
}
impl ReadEpoch {
    fn needs_recovery(self, current: u64) -> bool {
        match self {
            Self::Closed => false,
            Self::Interrupted => true,
            Self::Open(e) => e != current,
        }
    }
}
struct Bound<P> {
    leaf_boot: String,
    source: Source,
    worker: P,
    profile: Profile,
    boot: String,
    state: Arc<Mutex<Tracker>>,
    catalog: Option<Catalog>,
    opened_epoch: ReadEpoch,
}
impl<P: Provider> Bound<P> {
    fn forward(&mut self, mut r: Request, cancel: &Cancellation) -> Response {
        if r != Request::Shutdown {
            cancel.check()?;
        }
        let at = Instant::now();
        let now = if let Request::Sample { stamp, .. } = &r {
            Some(stamp)
        } else {
            None
        };
        if now.is_some_and(|s| s.boot != self.boot) {
            return Err(Fault::Incompatible);
        }
        let power = self.source == Source::Power;
        let reading = matches!(r, Request::Sample { .. } | Request::Discover);
        let epoch = {
            let mut state = self.state.lock().map_err(|_| Fault::Failed)?;
            if reading || matches!(r, Request::Recover | Request::Initialize) {
                if !power && reading && self.opened_epoch.needs_recovery(state.epoch(self.source)) {
                    return Err(Fault::Unavailable);
                }
                if self.source == Source::NvmlPower {
                    if let Request::Sample { ids, .. } = &r {
                        power::check_ids(state.nvidia_target()?, ids)?;
                    }
                }
                state.admit(self.profile, self.source, &r, at)?;
            }
            if power {
                if matches!(r, Request::Recover | Request::Shutdown | Request::Discover) {
                    state.invalidate();
                } else if now.is_some() {
                    state.refreshing = true;
                }
            }
            state.epoch(self.source)
        };
        let recovering = r == Request::Recover;
        if let Request::Sample { stamp, .. } = &mut r {
            stamp.boot.clone_from(&self.leaf_boot)
        }
        let mut reply = self.worker.handle(r, cancel)?;
        if recovering {
            self.opened_epoch = ReadEpoch::Closed;
        }
        if !power && reading {
            let state = self.state.lock().map_err(|_| Fault::Failed)?;
            self.opened_epoch = ReadEpoch::Open(epoch);
            if epoch != state.epoch(self.source)
                || state.allow(self.profile, self.source, None).is_err()
            {
                // Require recovery before accepting another counter from this worker.
                self.opened_epoch = ReadEpoch::Interrupted;
                return Err(Fault::Unavailable);
            }
        }
        match &mut reply {
            Reply::Health(h) if !power => {
                let state = self.state.lock().map_err(|_| Fault::Failed)?;
                if self.opened_epoch.needs_recovery(state.epoch(self.source)) {
                    h.state = Capability::Unavailable;
                    h.last_fault.get_or_insert(Fault::Unavailable);
                    h.diagnostics.insert("rediscover".into(), 1);
                }
            }
            Reply::Catalog(c) => {
                if c.provider != format!("graphics.{}", self.source.name()) {
                    return Err(Fault::Incompatible);
                }
                if self.source == Source::NvmlPower {
                    let t = self.state.lock().map_err(|_| Fault::Failed)?;
                    if c.devices.len() != 1 || c.devices[0].local_id != t.nvidia_target()? {
                        return Err(Fault::Incompatible);
                    }
                }
                for device in &mut c.devices {
                    match &mut device.anchor {
                        Anchor::Boot { boot, .. } | Anchor::Task { boot, .. }
                            if *boot == self.leaf_boot =>
                        {
                            *boot = self.boot.clone()
                        }
                        _ => return Err(Fault::Invalid),
                    }
                }
                if self.source == Source::Power {
                    self.catalog = Some(c.clone())
                }
            }
            Reply::Batch(b) => {
                if b.stamp.boot != self.leaf_boot {
                    return Err(Fault::Incompatible);
                }
                b.stamp.boot = self.boot.clone();
                if self.source == Source::Power {
                    let Reply::Health(h) = self.worker.handle(Request::Health, cancel)? else {
                        return Err(Fault::Invalid);
                    };
                    let mut t = self.state.lock().map_err(|_| Fault::Failed)?;
                    if epoch != t.epoch(self.source) || !t.refreshing {
                        return Err(Fault::Unavailable);
                    }
                    t.refreshing = false;
                    if h.state != Capability::Available
                        || h.diagnostics.get("rediscover") != Some(&0)
                    {
                        t.invalidate();
                    } else {
                        t.ingest(
                            self.catalog.as_ref().ok_or(Fault::Unavailable)?,
                            b,
                            self.profile.period(self.source).ok_or(Fault::Denied)?,
                            at,
                        )?;
                    }
                }
            }
            _ => {}
        }
        Ok(reply)
    }
}
impl<P: Provider> Provider for Bound<P> {
    fn handle(&mut self, r: Request, cancel: &Cancellation) -> Response {
        let result = self.forward(r, cancel);
        if let Err(e) = result {
            if let Ok(mut state) = self.state.lock() {
                if self.source == Source::Power
                    || matches!(e, Fault::Timeout | Fault::Disconnected | Fault::Failed)
                {
                    state.invalidate();
                }
                if self.source != Source::Power
                    && matches!(
                        e,
                        Fault::Failed | Fault::Disconnected | Fault::Timeout | Fault::Dependency
                    )
                {
                    state
                        .cooldown
                        .insert(self.source.name().into(), Instant::now());
                }
            }
        }
        result
    }
}
