//! The desktop's only acquisition owner. All workers and the existing native
//! snapshot share one boot/run clock, one Governor, one Hub and one writer.
use crate::{
    archive::{Permit, Record},
    directory::Directory,
    metrics::{self, Clock},
    observation::*,
    sentinel::Collector,
};
use astral_echo::runtime::Sampling;
use astral_sentinel::{
    admission::{Activity, Conditions},
    hub::Hub,
    phase1,
    runtime::Runtime,
    schedule::Scheduler,
    v1::*,
    worker::Worker,
};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::Mutex,
    sync::{atomic::Ordering, Arc},
    time::{Duration, Instant},
};

mod gpu;
mod power;
mod windows;
#[cfg(test)]
mod windows_profile_tests;

const REVISION: &str = concat!("ignite-d9b3b54+fusion-", env!("CARGO_PKG_VERSION"));
const TTL: u64 = 300 * SECOND;

// Count the latest full catalogs even while their worker is disconnected.
// PnP, one process page, one thread page, display, audio, and events.
const WINDOWS_HEADROOM: usize = 64 + 40 + 24 + 96 + 192 + 32;

fn reserve_ok(c: &Conditions) -> bool {
    c.free.is_some_and(|values| {
        values
            .iter()
            .all(|n| *n > astral_sentinel::admission::RESERVE)
    })
}
#[derive(Clone, Serialize)]
pub struct ProviderState {
    pub provider: String,
    pub dependency: String,
    pub status: String,
    pub retry_ms: Option<u64>,
    pub policy_us: Option<u64>,
    pub scheduled_us: Option<[u64; 2]>,
    pub spacing_us: Option<u64>,
    pub setup_us: Option<u64>,
    pub metrics: usize,
    pub health: Option<Health>,
}
#[derive(Serialize)]
pub struct Update {
    pub run: String,
    pub mono_us: u64,
    pub cursor: u64,
    pub more: bool,
    pub lost: u64,
    pub frames: Vec<Frame>,
    pub changes: Vec<Transition>,
    pub lost_changes: u64,
    pub providers: Vec<ProviderState>,
    pub skipped: u64,
    pub dropped: u64,
}
#[derive(Clone, Serialize)]
pub struct Transition {
    pub cursor: u64,
    pub device: String,
    pub utc_us: u64,
    pub from: String,
    pub to: String,
}
#[derive(Serialize)]
pub struct Frame {
    pub catalog: Option<Catalog>,
    pub batch: Batch,
}
#[derive(Default)]
pub struct Subscription {
    pub run: String,
    pub after: u64,
    pub known: BTreeMap<String, u64>,
}
impl Subscription {
    pub fn validate(&self) -> Result<(), Fault> {
        if self.run.len() > 128
            || self.known.len() > 32
            || self.after > MAX_SAFE_INTEGER
            || self
                .known
                .iter()
                .any(|(k, v)| k.len() > 128 || *v > MAX_SAFE_INTEGER)
        {
            return Err(Fault::Invalid);
        }
        Ok(())
    }
}
struct Active {
    expires: u64,
    cost: Duration,
}
// Directory reads are views of committed samples. They never start a poll.
#[derive(Default)]
struct Projection {
    directory: Directory,
    current: BTreeMap<String, Projected>,
}
struct Projected {
    generation: u64,
    batch: Arc<Mutex<DirectoryBatch>>,
    spacing_us: Option<u64>,
}

struct DirectoryBatch {
    latest: Batch,
    // At most one observation per ID in the current bounded T1 catalog.
    // Keep its own clock and sequence, never an entire batch per missed ID.
    rotated: BTreeMap<String, (Stamp, u64, bool, Sample)>,
}
impl DirectoryBatch {
    fn replace(&mut self, next: &Batch) -> Option<u64> {
        let spacing = spacing_us(&self.latest, next);
        let old = std::mem::replace(&mut self.latest, next.clone());
        if spacing.is_none() || next.stamp.discontinuity(&old.stamp) {
            // Includes T0's explicit one-shot gap. Never splice independent
            // snapshots or carry a task across a worker restart.
            self.rotated.clear();
        } else if matches!(
            next.provider.as_str(),
            "windows.process"
                | "windows.thread"
                | "windows.display"
                | "windows.audio"
                | "windows.events"
        ) {
            for sample in old.samples {
                self.rotated.insert(
                    sample.id.clone(),
                    (old.stamp.clone(), old.sequence, old.gap, sample),
                );
            }
            for sample in &next.samples {
                // Explicit nulls supersede older good readings as well.
                self.rotated.remove(&sample.id);
            }
        }
        spacing
    }

    fn selected(&self, id: &str, now: u64, stale_us: u64) -> Option<Batch> {
        let b = &self.latest;
        let (mut stamp, sequence, gap, mut v) =
            if let Some(v) = b.samples.iter().find(|v| v.id == id) {
                (b.stamp.clone(), b.sequence, b.gap, v.clone())
            } else {
                self.rotated.get(id)?.clone()
            };
        let elapsed = now.saturating_sub(stamp.mono_us);
        v.age_us += elapsed;
        if v.age_us >= stale_us && v.value.is_some() {
            v.expire(Quality::Stale);
        }
        stamp.mono_us += elapsed;
        stamp.utc_us += elapsed;
        Some(Batch {
            provider: b.provider.clone(),
            provider_version: b.provider_version.clone(),
            generation: b.generation,
            sequence,
            stamp,
            gap,
            samples: vec![v],
        })
    }
}

fn spacing_us(last: &Batch, next: &Batch) -> Option<u64> {
    // Batch receipt spacing, independent of any individual counter's integration interval.
    if next.gap
        || last.sequence.checked_add(1) != Some(next.sequence)
        || last.generation != next.generation
        || last.stamp.boot != next.stamp.boot
        || last.stamp.run != next.stamp.run
    {
        return None;
    }
    next.stamp
        .mono_us
        .checked_sub(last.stamp.mono_us)
        .filter(|us| *us > 0)
}
impl Projection {
    fn forget(&mut self, id: &str) {
        self.current.remove(id);
        let _ = self.directory.remove(id);
    }
    fn update(&mut self, c: &Catalog, b: &Batch) -> Result<(), Fault> {
        #[cfg(feature = "smoke")]
        if std::env::var_os("AF_DIRECTORY_OUTPUT").is_some() {
            return Ok(());
        }
        if let Some(previous) = self.current.get_mut(&c.provider) {
            if previous.generation == c.generation {
                let mut prior = previous.batch.lock().map_err(|_| Fault::Failed)?;
                previous.spacing_us = prior.replace(b);
                return Ok(());
            }
        }
        let slot = Arc::new(Mutex::new(DirectoryBatch {
            latest: b.clone(),
            rotated: BTreeMap::new(),
        }));
        let shared = slot.clone();
        let stale: BTreeMap<_, _> = c
            .metrics
            .iter()
            .map(|d| (d.id.clone(), d.cadence.stale_us))
            .collect();
        self.directory.register(c.clone(), move |id| {
            let guard = shared.try_lock().map_err(|_| Fault::Exhausted)?;
            let limit = *stale.get(id).ok_or(Fault::Invalid)?;
            Ok(guard.selected(id, metrics::ticks() * 1000, limit))
        })?;
        self.current.insert(
            c.provider.clone(),
            Projected {
                generation: c.generation,
                batch: slot,
                spacing_us: None,
            },
        );
        Ok(())
    }
}
impl Drop for Projection {
    fn drop(&mut self) {
        for id in self.current.keys() {
            let _ = self.directory.remove(id);
        }
    }
}
/// Only an authenticated, interactive request can reserve this lease. The
/// controller holds the strong reference until it has reaped its worker.
struct TraceLease {
    id: u64,
    owner: std::sync::Weak<()>,
    cancel: Cancellation,
}

impl Drop for TraceLease {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

// Only the sampler owns this map. Transfer it across Fusion epochs, including
// failed ticks, without retaining a worker, cursor, or previous run's readings.
#[derive(Default)]
pub(crate) struct WindowsStarts(BTreeMap<Source, Instant>);

impl WindowsStarts {
    fn claim(&mut self, source: Source, now: Instant) -> Result<(), Duration> {
        if let Some(&until) = self.0.get(&source) {
            if until > now {
                return Err(until - now);
            }
        }
        self.0
            .insert(source, now + Duration::from_secs(source.period()));
        Ok(())
    }
}

pub struct Fusion {
    pub(crate) windows_starts: WindowsStarts,
    trace: Option<TraceLease>,
    projection: Projection,
    host: Runtime,
    graphics: astral_gpu::host::Controller,
    gpu: gpu::Gate,
    watts: power::Power,
    windows: windows::Rotation,
    changes: std::collections::VecDeque<Transition>,
    lost_changes: u64,
    clock: Clock,
    stamp: Stamp,
    core: Option<u64>,
    storage: Option<u64>,
    permit: Permit,
    bytes: u64,
    sensor: Option<Collector>,
    policy: Policy,
    selection: Selection,
    install: PathBuf,
    active: BTreeMap<Source, Active>,
    retry: BTreeMap<Source, (u64, Fault)>,
    once: BTreeMap<Source, (u64, Health, usize)>,
    cancel: Cancellation,
    adaptive: Sampling,
    core_due: u64,
    core_period_us: Option<u64>,
    diagnostics: Vec<ProviderState>,
    last_attempt: u64,
}
fn row(name: &str, dep: &str, status: &str) -> ProviderState {
    ProviderState {
        provider: name.into(),
        dependency: dep.into(),
        status: status.into(),
        retry_ms: None,
        policy_us: None,
        scheduled_us: None,
        spacing_us: None,
        setup_us: None,
        metrics: 0,
        health: None,
    }
}
fn volatile_store() -> bool {
    #[cfg(feature = "smoke")]
    {
        std::env::var("AF_SMOKE_MEMORY").as_deref() == Ok("1")
    }
    #[cfg(not(feature = "smoke"))]
    {
        false
    }
}
fn diagnostics(dir: &std::path::Path, policy: &Policy, profile: Profile) -> Vec<ProviderState> {
    let present = if dir.join("PresentMon.exe").is_file() {
        "PresentMon 2.6.1 · unverified"
    } else {
        "PresentMon 2.6.1 · absent"
    };
    let mut out = vec![
        row(
            astral_graphics::NAME,
            present,
            "Requires supervised ETW session",
        ),
        row(
            astral_etw::NAME,
            "Windows ETW",
            "Capture off · explicit admission required",
        ),
        row(
            "t6.windows.cycles",
            "Windows task cycles",
            "Exclusive profiling only",
        ),
        row(
            "hardware.libre",
            "LibreHardwareMonitor 0.9.6",
            "Low-level access disabled",
        ),
        row(
            "windows.core / disk / memory / network / power",
            "Phase 1",
            "Shared acquisition · second reader excluded",
        ),
    ];
    if profile == Profile::Windows {
        out.push(row(
            "windows.inventory",
            "Windows",
            "Held · inventory scan excluded",
        ));
        out.push(row(
            "windows.gpu",
            "Windows PDH",
            "Held · GPU polling excluded",
        ));
    } else {
        out.push(row(
            "windows.process / thread / inventory / gpu",
            "Windows",
            "Inactive · broad scan excluded",
        ));
    }
    if policy.diagnostics.contains(&"ETW") {
        let permissions = astral_etw::permissions(astral_etw::Profile::Lifecycle);
        out[1].dependency = format!(
            "ETW lifecycle · {} sources · session check {:?}",
            permissions.discovery.sources.len(),
            permissions.session_conflict_check
        );
    }
    if policy.diagnostics.contains(&"Profiling") {
        out[2].dependency = profile_inventory(astral_profiling::windows::sources());
    }
    for src in astral_gpu::SOURCES {
        // Power and Engines already have Source rows. Graphics also has a
        // live DXGI state, so never shadow it with a static inactive row.
        if matches!(src, astral_gpu::Source::Power | astral_gpu::Source::Engines)
            || (profile == Profile::Graphics
                && matches!(
                    src,
                    astral_gpu::Source::Graphics | astral_gpu::Source::NvmlPower
                ))
        {
            continue;
        }
        out.push(row(
            &format!("graphics.{}", src.name()),
            "Driver API",
            "Inactive · adapter activation restricted",
        ));
    }
    out
}

fn profile_inventory(sources: Result<Vec<astral_profiling::windows::Source>, Fault>) -> String {
    // HAL inventory can include software sources such as Timer. It cannot establish PMU access.
    match sources {
        Ok(v) => format!("Windows profile sources · {}", v.len()),
        Err(f) => format!("Windows profile source query · {f:?}"),
    }
}

impl Fusion {
    pub fn new(
        directory: Directory,
        selection: Selection,
        permit: Permit,
        bytes: u64,
        cancel: Cancellation,
    ) -> Result<Self, Fault> {
        let clock = Clock::new();
        let stamp = clock.stamp(metrics::now(), metrics::ticks());
        let host = Runtime::new(Hub::new(96, 12 << 20)?, Scheduler::new(8)?, stamp.clone())?;
        let install = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|v| v.to_owned()))
            .ok_or(Fault::Dependency)?;
        Ok(Self {
            trace: None,
            projection: Projection {
                directory,
                current: BTreeMap::new(),
            },
            host,
            graphics: astral_gpu::host::Controller::new(
                if selection.profile == Profile::Graphics {
                    astral_gpu::host::Profile::Standard
                } else {
                    astral_gpu::host::Profile::Passive
                },
                &stamp.boot,
            )?,
            gpu: gpu::Gate::for_profile(selection.profile),
            watts: Default::default(),
            windows: windows::Rotation::default(),
            windows_starts: WindowsStarts::default(),
            changes: Default::default(),
            lost_changes: 0,
            clock,
            stamp,
            core: None,
            storage: None,
            permit,
            bytes,
            sensor: None,
            policy: selection.policy()?,
            selection,
            diagnostics: diagnostics(&install, &selection.policy()?, selection.profile),
            install,
            active: BTreeMap::new(),
            retry: BTreeMap::new(),
            once: BTreeMap::new(),
            cancel,
            adaptive: Sampling::default(),
            core_due: 0,
            core_period_us: None,
            last_attempt: 0,
        })
    }
    fn current_conditions(&self) -> Conditions {
        let mut c = conditions();
        if self.trace.is_some() {
            astral_etw::diagnostic::authorize(&mut c);
        }
        c
    }

    pub(crate) fn admit_trace(
        &mut self,
        profile: astral_etw::Profile,
        owner: std::sync::Weak<()>,
        cancel: Cancellation,
    ) -> Result<(), Fault> {
        self.cancel.check()?;
        cancel.check()?;
        if !self.policy.diagnostics.contains(&"ETW") || owner.upgrade().is_none() {
            return Err(Fault::Denied);
        }
        self.stamp = self.clock.stamp(metrics::now(), metrics::ticks());
        self.reserve_trace(profile, owner, cancel, self.current_conditions())
    }

    fn reserve_trace(
        &mut self,
        profile: astral_etw::Profile,
        owner: std::sync::Weak<()>,
        cancel: Cancellation,
        mut c: Conditions,
    ) -> Result<(), Fault> {
        self.leases(&c)?;
        if self.trace.is_some() {
            return Err(Fault::Conflict);
        }
        if !reserve_ok(&c) {
            return Err(Fault::Exhausted);
        }
        astral_etw::diagnostic::authorize(&mut c);
        let id = self
            .host
            .reserve_host(astral_etw::diagnostic::config(profile)?.budget()?, &c)?;
        self.trace = Some(TraceLease { id, owner, cancel });
        Ok(())
    }

    fn invalidate(&mut self) -> Result<(), Fault> {
        self.clear_watts(None);
        if self.selection.profile == Profile::Windows {
            self.windows_stop();
        }
        self.graphics.invalidate()?;
        self.gpu.reset();
        self.sensor = None;
        self.core_due = 0;
        self.core_period_us = None;
        for src in self.active.keys().copied().collect::<Vec<_>>() {
            self.retire(src, Fault::Disconnected);
        }
        for s in std::mem::take(&mut self.once).keys() {
            self.projection.forget(s.id());
        }
        Ok(())
    }
    fn leases(&mut self, c: &Conditions) -> Result<(), Fault> {
        let t = self.stamp.mono_us;
        let revoked = self.host.advance(self.stamp.clone(), c)?;
        if let Some(trace) = &self.trace {
            if trace.owner.upgrade().is_none() {
                self.host.release_host(trace.id);
                self.trace = None;
            } else if !reserve_ok(c) || !self.host.host_valid(trace.id, c) {
                // Retain exclusion through cleanup even on revocation.
                trace.cancel.cancel();
            }
        }
        for id in &revoked {
            if id == Source::Pnp.id() {
                self.clear_watts(None);
                self.gpu.reset();
                self.graphics.invalidate()?;
                self.hold_engines();
            } else if id == Source::Engines.id() {
                self.clear_engines();
            }
            self.projection.forget(id);
        }
        self.active
            .retain(|s, _| !revoked.iter().any(|id| id == s.id()));
        if self.storage.is_some_and(|id| {
            !self.host.host_valid(id, c) || self.permit.load(Ordering::Acquire) <= t + 10 * SECOND
        }) {
            self.permit.store(0, Ordering::Release);
            self.host.release_host(self.storage.take().unwrap());
        }
        if self.storage.is_none() && self.policy.core_seconds > 0 && !volatile_store() {
            let mut b = background(SECOND, 1, &["echo.history"]);
            b.activities = [Activity::Storage].into();
            b.write_bytes = [self.bytes; 2];
            if let Ok(id) = self.host.reserve_host(b, c) {
                self.storage = Some(id);
                self.permit.store(t + TTL, Ordering::Release);
            }
        }
        if self.core.is_some_and(|id| !self.host.host_valid(id, c)) {
            self.host.release_host(self.core.take().unwrap());
            self.sensor = None;
        }
        if self.core.is_none() && self.policy.core_seconds > 0 {
            self.core = Some(
                self.host
                    .reserve_host(background(SECOND, self.policy.series, &CORE_KEYS), c)?,
            );
        }
        Ok(())
    }
    fn retire(&mut self, s: Source, f: Fault) {
        if s == Source::Pnp {
            self.clear_watts(None);
            let _ = self.graphics.invalidate();
            self.gpu.reset();
            self.hold_engines();
        } else if s == Source::Engines {
            self.clear_engines();
        }
        self.projection.forget(s.id());
        let _ = self.host.disconnect(s.id());
        self.active.remove(&s);
        self.retry
            .insert(s, (self.stamp.mono_us + s.period().max(30) * SECOND, f));
    }
    fn start(&mut self, s: Source, c: &Conditions) -> Result<(), Fault> {
        if !self.policy.sources.contains(&s)
            || !matches!(s, Source::Pnp | Source::Platform | Source::Engines)
            || (s == Source::Engines && !self.may_open_engines())
        {
            return Err(Fault::Denied);
        }
        let id = s.id();
        let path = self.install.join(s.binary());
        if !path.is_file() {
            return Err(Fault::Dependency);
        }
        let t = Instant::now();
        if s == Source::Platform {
            astral_hardware::Source::Platform.connect(
                &mut self.host,
                &self.stamp.boot,
                &self.install,
                c,
                &self.cancel,
            )?;
        } else {
            let source = if s == Source::Engines {
                astral_gpu::Source::Engines
            } else {
                astral_gpu::Source::Power
            };
            let budget = source.budget(self.gpu_period(s), TTL, 64)?;
            let worker = Worker::start_with_args(
                &path,
                &[source.name(), &self.stamp.boot],
                Duration::from_millis(900),
            )?;
            let guarded = self.graphics.bind_worker(source, worker);
            self.host.connect(id, guarded, budget, c, &self.cancel)?;
        }
        let cat = self.host.hub().discover(id)?.clone();
        let used: usize = self
            .host
            .hub()
            .providers()
            .iter()
            .filter(|p| p.as_str() == CORE || self.active.keys().any(|s| s.id() == p.as_str()))
            .filter_map(|p| self.host.hub().discover(p).ok())
            .map(|c| c.metrics.len())
            .sum();
        let summary_series = if s == Source::Engines {
            5 * cat.devices.len()
        } else {
            0
        };
        if used + cat.metrics.len() + summary_series > self.policy.series {
            return Err(Fault::Exhausted);
        }
        if s == Source::Pnp && cat.metrics.len() > 64 {
            return Err(Fault::Exhausted);
        }
        let fixed = self.selection.profile == Profile::Graphics;
        if fixed {
            // The only scheduled sources are PnP and Engines. Each charged catalog
            // fits 1 MiB and <=64 scalar samples (512-byte IDs and enum strings)
            // fit another 256 KiB, well below 12 MiB even together with summary.
            if cat.metrics.len() > 256
                || cat.metrics.iter().any(|d| {
                    !matches!(
                        d.kind,
                        Kind::Boolean | Kind::Gauge | Kind::Enumeration | Kind::Cumulative { .. }
                    )
                })
                || serde_json::to_vec(&cat).map_err(|_| Fault::Invalid)?.len() > 1 << 20
            {
                return Err(Fault::Exhausted);
            }
            if s == Source::Engines {
                if cat.devices.is_empty()
                    || cat.devices.len() > 8
                    || cat.conflicts != ["dxcore.engines"]
                {
                    return Err(Fault::Incompatible);
                }
                self.gpu.lease = Some(
                    self.host
                        .reserve_host(background(gpu::PERIOD, summary_series, &[]), c)?,
                );
                self.gpu.due = self.stamp.mono_us + gpu::PERIOD;
            }
        }
        let mut configured = 0;
        for m in &cat.metrics {
            if s == Source::Engines && !gpu::selected_in(&cat, m) {
                continue;
            }
            if s == Source::Engines && configured == 64 && m.state == Capability::Available {
                return Err(Fault::Exhausted);
            }
            if m.state == Capability::Available && configured < 64 {
                let period = if fixed {
                    gpu::PERIOD
                } else {
                    m.cadence.default_us
                };
                self.host.configure(id, &m.id, period)?;
                configured += 1;
            }
        }
        if configured == 0 {
            return Err(Fault::Unavailable);
        }
        self.host.defer_initial(id);
        self.active.insert(
            s,
            Active {
                expires: self.stamp.mono_us + TTL,
                cost: t.elapsed(),
            },
        );
        self.retry.remove(&s);
        self.rebuild()?;
        Ok(())
    }
    /// Only the named group is opened, once per explicit request, never by a
    /// subscription or timer. A new registration starts a new catalog epoch.
    pub(crate) fn read_once(&mut self, s: Source) -> Result<Record, Fault> {
        if !self.policy.sources.contains(&s) || !s.manual() {
            return Err(Fault::Denied);
        }
        self.windows_starts
            .claim(s, Instant::now())
            .map_err(|_| Fault::Exhausted)?;
        self.cancel.check()?;
        let now = metrics::ticks();
        let t = now * 1000;
        if self.once.get(&s).is_some_and(|(until, _, _)| *until > t)
            || self.retry.get(&s).is_some_and(|(until, _)| *until > t)
        {
            return Err(Fault::Exhausted);
        }
        if t.saturating_sub(self.stamp.mono_us) > 15 * SECOND {
            self.invalidate()?;
        }
        self.stamp = self.clock.stamp(metrics::now(), now);
        let c = self.current_conditions();
        self.leases(&c)?;
        let plan = windows_plan(s)?;
        let id = s.id();
        let next = t + s.period() * SECOND;
        let result = (|| {
            let mut budget = background(s.period() * SECOND, plan.active_limit as usize, &[]);
            budget.duration_us = plan.lease_us;
            budget.exclusive = plan.exclusive;
            let path = self.install.join(s.binary());
            if !path.is_file() {
                return Err(Fault::Dependency);
            }
            let worker =
                Worker::start_with_boot(&path, &self.stamp.boot, Duration::from_millis(1400))?;
            self.host.connect(id, worker, budget, &c, &self.cancel)?;
            let cat = self.host.hub().discover(id)?;
            if cat.metrics.len() > plan.catalog_limit {
                return Err(Fault::Exhausted);
            }
            let ids: Vec<String> = cat
                .metrics
                .iter()
                .filter(|m| m.state == Capability::Available)
                .take(plan.active_limit as usize)
                .map(|m| m.id.clone())
                .collect();
            if ids.is_empty() {
                return Err(Fault::Unavailable);
            }
            let count = ids.len();
            self.stamp = self.clock.stamp(metrics::now(), metrics::ticks());
            self.leases(&self.current_conditions())?;
            let cursor = self.host.sample_once(id, ids, &self.cancel)?;
            let Reply::Health(h) = self.host.manage(id, Request::Health, &self.cancel)? else {
                return Err(Fault::Invalid);
            };
            let record = self.record(cursor)?;
            self.once.insert(s, (next, h, count));
            Ok(record)
        })();
        let stop = self.host.disconnect(id);
        if let Err(f) = result {
            self.once.remove(&s);
            self.projection.forget(id);
            self.retry.insert(s, (next, f));
        } else {
            self.retry.remove(&s);
            if let Err(f) = stop {
                self.retry.insert(s, (next, f));
            }
        }
        result
    }
    fn rebuild(&mut self) -> Result<(), Fault> {
        // Both Graphics lanes are fixed. Idle doubling would expire D0
        // continuity and invalidate adjacent counters.
        if self.selection.profile == Profile::Graphics {
            return Ok(());
        }
        let mut sampling = Sampling::default();
        for (src, a) in &self.active {
            let cat = self.host.hub().discover(src.id())?;
            for m in cat
                .metrics
                .iter()
                .filter(|m| m.state == Capability::Available)
                .take(64)
            {
                sampling.configure(
                    cat,
                    &m.id,
                    m.cadence.default_us,
                    src.period() * SECOND,
                    a.cost,
                    false,
                )?;
            }
        }
        self.adaptive = sampling;
        Ok(())
    }
    fn snapshot(&mut self, raw: &metrics::Batch, c: &Conditions) -> Result<u64, Fault> {
        let previous = self.host.hub().discover(CORE).ok();
        let generation = previous.map_or(1, |cat| cat.generation);
        let (mut cat, mut batch) = phase1::decode(
            &serde_json::to_vec(raw).map_err(|_| Fault::Invalid)?,
            REVISION,
            generation,
        )?;
        cat.conflicts = CORE_KEYS.iter().map(|k| k.to_string()).collect();
        for d in &mut cat.metrics {
            let value = raw.metrics.get(&d.id).and_then(|m| m.value);
            if matches!(d.id.as_str(), "memory" | "rx" | "tx") {
                d.class = Class::Derived;
            }
            d.verification = if value.is_some() {
                Verification::Observed
            } else {
                Verification::Unverified
            };
            d.cadence.default_us = self.policy.core_seconds * SECOND;
            d.cadence.max_us = 10 * SECOND;
            d.cadence.stale_us = 3_100_000.max(d.cadence.default_us * 2);
        }
        if previous.is_some_and(|old| old != &cat) {
            cat.generation += 1;
            batch.generation += 1;
        }
        self.host
            .publish(self.core.ok_or(Fault::Denied)?, c, cat, batch)
    }
    fn record(&mut self, cursor: u64) -> Result<Record, Fault> {
        let (cat, b) = self.host.hub().evidence(cursor).ok_or(Fault::Unavailable)?;
        self.projection.update(cat, b)?;
        Ok(Record {
            catalog: Arc::new(cat.clone()),
            batch: b.clone(),
        })
    }
    /// Return original Core data only after its v1 counterpart committed.
    pub(crate) fn step(
        &mut self,
        pressure: bool,
        mut deliver: impl FnMut(Option<metrics::Batch>, Record),
    ) -> Result<(), Fault> {
        self.cancel.check()?;
        let utc = metrics::now();
        let mono = metrics::ticks();
        let t = mono * 1000;
        let resumed = t.saturating_sub(self.stamp.mono_us) > 15 * SECOND;
        self.stamp = self.clock.stamp(utc, mono);
        let c = self.current_conditions();
        self.leases(&c)?;
        if pressure || resumed {
            if let Some(trace) = &self.trace {
                trace.cancel.cancel();
            }
        }
        if self.policy.core_seconds == 0 {
            return Ok(());
        }
        if resumed {
            self.invalidate()?;
        }
        if t >= self.core_due {
            let mut b = self
                .clock
                .next_at(utc, mono, self.policy.core_seconds * 1000);
            if self.sensor.is_none() {
                b.gap = true;
            }
            let raw = self
                .sensor
                .get_or_insert_with(|| Collector::with_nvml(false))
                .read(b);
            let cursor = self.snapshot(&raw, &c)?;
            let active = raw
                .metrics
                .get("busy")
                .and_then(|m| m.value)
                .is_none_or(|v| v >= 15.);
            let memory = raw
                .metrics
                .get("memory")
                .and_then(|m| m.value)
                .is_some_and(|v| v >= 90.);
            let context = self.selection.context(
                active,
                pressure || memory || self.storage.is_none() && !volatile_store(),
            );
            self.core_due =
                t + self
                    .policy
                    .core_seconds
                    .max(if context.resource_pressure { 2 } else { 1 })
                    * SECOND;
            self.core_period_us = Some(self.core_due - t);
            self.adaptive.context = context;
            deliver(Some(raw), self.record(cursor)?);
        }
        for src in self
            .active
            .iter()
            .filter(|(_, a)| a.expires <= t + 3 * SECOND)
            .map(|(s, _)| *s)
            .collect::<Vec<_>>()
        {
            self.retire(src, Fault::Disconnected);
            self.retry.remove(&src);
        }
        self.screen_engines(&c, pressure);
        // Stage discovery. A missing optional dependency never aborts the core.
        if t >= self.last_attempt + SECOND && !pressure {
            let next = self.policy.sources.iter().copied().find(|s| {
                !s.manual()
                    && !s.restricted()
                    && !self.active.contains_key(s)
                    && (*s != Source::Engines || self.may_open_engines())
                    && self.retry.get(s).is_none_or(|(retry, _)| *retry <= t)
            });
            if let Some(src) = next {
                self.last_attempt = t;
                let ctx = self.adaptive.context;
                if let Err(e) = self.start(src, &c) {
                    self.retire(src, e);
                }
                self.adaptive.context = ctx;
            }
        }
        self.dispatch(&c, &mut deliver)?;
        if self.selection.driver_power() {
            if let Some(record) = self.power_step(&c, pressure || resumed, t) {
                deliver(None, record);
            }
        } else if self.selection.profile == Profile::Windows {
            self.cancel.check()?;
            // Always finish the scheduled handoff first. Never discover two
            // workers on the same tick, or let a pressure hold start a read.
            if self.windows_held(&c, pressure) {
                self.windows_stop();
            } else if !resumed && self.last_attempt != t {
                self.windows_step(&c, pressure, &mut deliver);
            }
        }
        Ok(())
    }
    fn windows_held(&self, c: &Conditions, pressure: bool) -> bool {
        pressure
            || self.adaptive.context.resource_pressure
            || self.adaptive.context.thermal_pressure
            || (self.selection.profile == Profile::Windows
                && self
                    .host
                    .hub()
                    .discover(CORE)
                    .map_or(0, |cat| cat.metrics.len())
                    + WINDOWS_HEADROOM
                    > self.policy.series.min(MAX_SERIES))
            || (!volatile_store()
                && (!reserve_ok(c)
                    || self.permit.load(Ordering::Acquire) <= self.stamp.mono_us
                    || self.storage.is_none_or(|id| !self.host.host_valid(id, c))))
    }
    fn dispatch(
        &mut self,
        c: &Conditions,
        mut deliver: impl FnMut(Option<metrics::Batch>, Record),
    ) -> Result<(), Fault> {
        let policy = (self.selection.profile != Profile::Graphics)
            .then_some(&self.adaptive as &dyn astral_sentinel::schedule::Adaptive);
        let results = self
            .host
            .tick_records(self.stamp.clone(), c, &self.cancel, policy)?;
        for (p, r) in results {
            let Some(s) = self.active.keys().find(|s| s.id() == p).copied() else {
                continue;
            };
            match r {
                Err(f) => self.retire(s, f),
                Ok(committed) => {
                    let n = committed.cursor;
                    let record = Record {
                        catalog: committed.catalog,
                        batch: committed.batch,
                    };
                    // A directory or event projection failure cannot erase
                    // a commit or suppress delivery for a healthy sibling.
                    let projection = self.projection.update(&record.catalog, &record.batch);
                    if let Err(fault) = projection {
                        deliver(None, record);
                        self.retire(s, fault);
                        continue;
                    }
                    let health = match self.host.manage(&p, Request::Health, &self.cancel) {
                        Ok(Reply::Health(h))
                            if h.state == Capability::Available
                                && h.diagnostics.get("rediscover").copied().unwrap_or(0) == 0 =>
                        {
                            Ok(())
                        }
                        Ok(Reply::Health(h)) => Err(h.last_fault.unwrap_or(Fault::Incompatible)),
                        Err(f) => Err(f),
                        _ => Err(Fault::Invalid),
                    };
                    if let Err(f) = health {
                        deliver(None, record);
                        self.retire(s, f);
                        continue;
                    }
                    if s == Source::Engines {
                        let summary = self.commit_engines(c, &record);
                        deliver(None, record);
                        match summary {
                            Ok(frame) => {
                                deliver(None, frame);
                                if let Some(dx) = self.dxgi_step(c) {
                                    deliver(None, dx);
                                }
                            }
                            Err(f) => self.retire(s, f),
                        }
                        continue;
                    }
                    if s == Source::Pnp && self.selection.profile == Profile::Graphics {
                        self.gpu.observe(&record.catalog, &record.batch);
                        if !self.gpu.fresh(&self.stamp) {
                            self.hold_engines();
                        }
                    }
                    deliver(None, record);
                    if s == Source::Pnp {
                        let (edges, lost) = match self.graphics.changes() {
                            Ok(changes) => changes,
                            Err(fault) => {
                                self.retire(s, fault);
                                continue;
                            }
                        };
                        self.lost_changes += u64::from(lost);
                        for e in edges {
                            if self.changes.len() == 64 {
                                self.changes.pop_front();
                                self.lost_changes += 1;
                            }
                            self.changes.push_back(Transition {
                                cursor: n,
                                utc_us: e.stamp.utc_us,
                                device: e.device,
                                from: format!("{:?}", e.from),
                                to: format!("{:?}", e.to),
                            });
                        }
                    }
                }
            }
        }
        Ok(())
    }
    fn providers(&self) -> Vec<ProviderState> {
        let mut out = self.diagnostics.clone();
        // Report feasibility with the same resource budgets as the requesting
        // adapters. Current tokens have no grant for diagnostic sessions.
        for (i, name) in ["PresentMon", "ETW", "Profiling"].iter().enumerate() {
            if !self.policy.diagnostics.contains(name) {
                out[i].status = "Disabled by profile".into();
            } else if let Ok(b) = diagnostic(name, &self.policy) {
                out[i].status = format!(
                    "{} · {} s budget · {} series",
                    out[i].status,
                    b.duration_us / SECOND,
                    b.series
                );
            } else {
                out[i].status = "Unsupported configuration".into();
            }
        }
        for (name, dep) in std::iter::once((CORE, "Windows counters")).chain(
            Source::ALL
                .iter()
                .filter(|s| self.selection.profile != Profile::Windows || !s.manual())
                .map(|s| (s.id(), s.binary())),
        ) {
            let mut r = row(name, dep, "Disabled by profile");
            let src = Source::ALL.iter().find(|s| s.id() == name);
            if src.is_none() && self.core.is_some()
                || src.is_some_and(|s| self.active.contains_key(s))
            {
                r.status = "Active".into();
                r.spacing_us = self.projection.current.get(name).and_then(|p| p.spacing_us);
                if let Some(s) = src {
                    r.policy_us = Some(self.gpu_period(*s));
                    r.scheduled_us = self.host.scheduler().periods_us(name);
                    r.setup_us = self
                        .active
                        .get(s)
                        .map(|a| a.cost.as_micros().min(MAX_SAFE_INTEGER as u128) as u64);
                } else {
                    r.policy_us = Some(self.policy.core_seconds * SECOND);
                    r.scheduled_us = self.core_period_us.map(|us| [us; 2]);
                }
                r.health = self.host.hub().health(name).ok().cloned();
                r.metrics = self
                    .host
                    .hub()
                    .discover(name)
                    .map_or(0, |c| c.metrics.len());
            } else if let Some(s) = src.filter(|s| self.policy.sources.contains(s)) {
                r.status = if s.restricted() {
                    "Held · independent low-level clearance required"
                } else if *s == Source::Engines && !self.may_open_engines() {
                    "Held for fresh display D0 and resources"
                } else if s.manual() {
                    "On demand"
                } else {
                    "Discovering"
                }
                .into();
                if let Some((_, health, count)) = self.once.get(s) {
                    r.status = "Snapshot · read on demand".into();
                    r.health = Some(health.clone());
                    r.metrics = *count;
                }
                if let Some((retry, f)) = self.retry.get(s) {
                    r.retry_ms = Some(retry.saturating_sub(self.stamp.mono_us) / 1000);
                    r.status = format!("{f:?}");
                }
            }
            out.push(r);
        }
        if self.selection.profile == Profile::Graphics {
            out.push(self.summary_state());
            out.push(self.dxgi_state());
            out.push(self.power_state());
        } else if self.selection.profile == Profile::Windows {
            out.extend(self.windows_states());
        }
        out
    }
    pub fn read(&self, mut q: Subscription) -> Result<Envelope<Update>, Fault> {
        q.validate()?;
        let hub = self.host.hub();
        if q.run != self.stamp.run {
            q.after = 0;
            q.known.clear();
        }
        let page = hub.subscribe(q.after, 16)?;
        let mut frames = vec![];
        let mut cursor = q.after + page.lost;
        let mut size = 0;
        for batch in page.batches {
            let catalog = if q.known.get(&batch.provider) == Some(&batch.generation) {
                None
            } else {
                q.known.insert(batch.provider.clone(), batch.generation);
                Some(hub.catalog_for(&batch).ok_or(Fault::Unavailable)?.clone())
            };
            let frame = Frame { catalog, batch };
            size += serde_json::to_vec(&frame)
                .map_err(|_| Fault::Invalid)?
                .len()
                + 1;
            if size > MAX_FRAME - 65536 {
                if frames.is_empty() {
                    return Err(Fault::Exhausted);
                }
                break;
            }
            cursor += 1;
            frames.push(frame);
        }
        Ok(Envelope::new(Update {
            run: self.stamp.run.clone(),
            mono_us: metrics::ticks() * 1000,
            cursor,
            // A page can stop on the byte budget before reaching 16 batches.
            // Check for another committed cursor without scheduling any work.
            more: hub.evidence(cursor + 1).is_some(),
            lost: page.lost,
            frames,
            changes: self
                .changes
                .iter()
                .filter(|e| e.cursor > q.after && e.cursor <= cursor)
                .cloned()
                .collect(),
            lost_changes: self.lost_changes,
            providers: self.providers(),
            skipped: self.host.scheduler().skipped,
            dropped: self.host.scheduler().dropped,
        }))
    }
}

#[cfg(test)]
mod tests;
