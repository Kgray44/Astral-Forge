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

const REVISION: &str = concat!("ignite-11a37df+fusion-", env!("CARGO_PKG_VERSION"));
const TTL: u64 = 300 * SECOND;
#[derive(Clone, Serialize)]
pub struct ProviderState {
    pub provider: String,
    pub dependency: String,
    pub status: String,
    pub retry_ms: Option<u64>,
    pub metrics: usize,
    pub health: Option<Health>,
}
#[derive(Serialize)]
pub struct Update {
    pub run: String,
    pub mono_us: u64,
    pub cursor: u64,
    pub lost: u64,
    pub frames: Vec<Frame>,
    pub providers: Vec<ProviderState>,
    pub skipped: u64,
    pub dropped: u64,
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
// Only the newest full poll per source is retained for T9 selected-series
// reads. No subscription, query or webview visibility change initiates a poll.
#[derive(Default)]
struct Projection {
    directory: Directory,
    current: BTreeMap<String, (u64, Arc<Mutex<Batch>>)>,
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
        if let Some((generation, slot)) = self.current.get(&c.provider) {
            if *generation == c.generation {
                *slot.lock().map_err(|_| Fault::Failed)? = b.clone();
                return Ok(());
            }
        }
        let slot = Arc::new(Mutex::new(b.clone()));
        let shared = slot.clone();
        self.directory.register(c.clone(), move |id| {
            let guard = shared.try_lock().map_err(|_| Fault::Exhausted)?;
            let Some(sample) = guard.samples.iter().find(|s| s.id == id) else {
                return Ok(None);
            };
            let mut v = sample.clone();
            let mut stamp = guard.stamp.clone();
            let elapsed = (metrics::ticks() * 1000).saturating_sub(stamp.mono_us);
            v.age_us += elapsed;
            stamp.mono_us += elapsed;
            stamp.utc_us += elapsed;
            Ok(Some(Batch {
                provider: guard.provider.clone(),
                provider_version: guard.provider_version.clone(),
                generation: guard.generation,
                sequence: guard.sequence,
                stamp,
                gap: guard.gap,
                samples: vec![v],
            }))
        })?;
        self.current
            .insert(c.provider.clone(), (c.generation, slot));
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
pub struct Fusion {
    projection: Projection,
    host: Runtime,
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
    cancel: Cancellation,
    adaptive: Sampling,
    core_due: u64,
    diagnostics: Vec<ProviderState>,
    last_attempt: u64,
}
fn row(name: &str, dep: &str, status: &str) -> ProviderState {
    ProviderState {
        provider: name.into(),
        dependency: dep.into(),
        status: status.into(),
        retry_ms: None,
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
fn diagnostics(dir: &std::path::Path, policy: &Policy) -> Vec<ProviderState> {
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
        row(
            "windows.process / thread / inventory / gpu",
            "Windows",
            "On demand · no broad scans",
        ),
        row(
            "hardware.platform",
            "Power and battery",
            "Aggregate owned by Phase 1",
        ),
    ];
    if policy.diagnostics.contains(&"ETW") {
        let permissions = astral_etw::permissions(astral_etw::Profile::Lifecycle);
        out[1].dependency = format!(
            "ETW lifecycle · {} sources · session check {:?}",
            permissions.discovery.sources.len(),
            permissions.session_conflict_check
        );
    }
    if policy.diagnostics.contains(&"Profiling") {
        out[2].dependency = match astral_profiling::windows::sources() {
            Ok(v) => format!("{} Windows PMU sources reported", v.len()),
            Err(f) => format!("PMU source query · {f:?}"),
        };
    }
    for src in astral_gpu::SOURCES {
        if src != astral_gpu::Source::Power {
            out.push(row(
                &format!("graphics.{}", src.name()),
                "Driver API",
                "Inactive · adapter activation restricted",
            ));
        }
    }
    out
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
            projection: Projection {
                directory,
                current: BTreeMap::new(),
            },
            host,
            clock,
            stamp,
            core: None,
            storage: None,
            permit,
            bytes,
            sensor: None,
            policy: selection.policy()?,
            selection,
            diagnostics: diagnostics(&install, &selection.policy()?),
            install,
            active: BTreeMap::new(),
            retry: BTreeMap::new(),
            cancel,
            adaptive: Sampling::default(),
            core_due: 0,
            last_attempt: 0,
        })
    }
    fn leases(&mut self, c: &Conditions) -> Result<(), Fault> {
        let t = self.stamp.mono_us;
        let revoked = self.host.advance(self.stamp.clone(), c)?;
        for id in &revoked {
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
        if self.storage.is_none() && !volatile_store() {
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
        self.projection.forget(s.id());
        let _ = self.host.disconnect(s.id());
        self.active.remove(&s);
        self.retry
            .insert(s, (self.stamp.mono_us + s.period().max(30) * SECOND, f));
    }
    fn start(&mut self, s: Source, c: &Conditions) -> Result<(), Fault> {
        let id = s.id();
        let path = self.install.join(s.binary());
        if !path.is_file() {
            return Err(Fault::Dependency);
        }
        let boot = &self.stamp.boot;
        let t = Instant::now();
        match s {
            Source::Hwinfo | Source::Storage => {
                let src = if s == Source::Hwinfo {
                    astral_hardware::Source::Hwinfo
                } else {
                    astral_hardware::Source::Storage
                };
                src.connect(&mut self.host, boot, &self.install, c, &self.cancel)?;
            }
            _ => {
                let (args, budget) = if s == Source::Pnp {
                    (
                        vec!["pnp", boot.as_str()],
                        astral_gpu::Source::Power.budget(
                            s.period() * SECOND,
                            TTL,
                            self.policy.series as u32,
                        )?,
                    )
                } else {
                    (
                        vec![
                            "serve",
                            id.strip_prefix("windows.").ok_or(Fault::Invalid)?,
                            boot.as_str(),
                        ],
                        background(s.period() * SECOND, self.policy.series, &[]),
                    )
                };
                let worker = Worker::start_with_args(&path, &args, Duration::from_millis(900))?;
                self.host.connect(id, worker, budget, c, &self.cancel)?;
            }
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
        if used + cat.metrics.len() > self.policy.series {
            return Err(Fault::Exhausted);
        }
        let mut configured = 0;
        for m in &cat.metrics {
            if m.state == Capability::Available {
                self.host.configure(id, &m.id, m.cadence.default_us)?;
                configured += 1;
            }
        }
        if configured == 0 {
            return Err(Fault::Unavailable);
        }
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
    fn rebuild(&mut self) -> Result<(), Fault> {
        let mut sampling = Sampling::default();
        for (src, a) in &self.active {
            let cat = self.host.hub().discover(src.id())?;
            for m in cat
                .metrics
                .iter()
                .filter(|m| m.state == Capability::Available)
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
            d.verification = Verification::Observed;
            d.cadence.default_us = self.policy.core_seconds * SECOND;
            d.cadence.max_us = 10 * SECOND;
            d.cadence.stale_us = 3_100_000.max(d.cadence.default_us * 2);
            if d.state != Capability::Available {
                d.verification = Verification::Unverified;
            }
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
        let c = conditions();
        self.leases(&c)?;
        if self.policy.core_seconds == 0 {
            return Ok(());
        }
        if resumed {
            self.sensor = None;
            for src in self.active.keys().copied().collect::<Vec<_>>() {
                self.retire(src, Fault::Disconnected);
            }
        }
        if t >= self.core_due {
            let mut b = self.clock.next(utc, mono);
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
        // Stage discovery. A missing optional dependency never aborts the core.
        if t >= self.last_attempt + SECOND && !pressure {
            let next = self.policy.sources.iter().copied().find(|s| {
                !self.active.contains_key(s)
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
        let results = self
            .host
            .tick(self.stamp.clone(), &c, &self.cancel, Some(&self.adaptive))?;
        for (p, r) in results {
            let Some(s) = self.active.keys().find(|s| s.id() == p).copied() else {
                continue;
            };
            match r {
                Err(f) => self.retire(s, f),
                Ok(n) => {
                    deliver(None, self.record(n)?);
                    match self.host.manage(&p, Request::Health, &self.cancel) {
                        Ok(Reply::Health(h))
                            if h.state == Capability::Available
                                && h.diagnostics.get("rediscover").copied().unwrap_or(0) == 0 =>
                        {
                            ()
                        }
                        Ok(Reply::Health(h)) => {
                            self.retire(s, h.last_fault.unwrap_or(Fault::Incompatible))
                        }
                        Err(f) => self.retire(s, f),
                        _ => self.retire(s, Fault::Invalid),
                    }
                }
            }
        }
        Ok(())
    }
    fn providers(&self) -> Vec<ProviderState> {
        let mut out = self.diagnostics.clone();
        for (name, dep) in std::iter::once((CORE, "Windows counters"))
            .chain(Source::ALL.iter().map(|s| (s.id(), s.binary())))
        {
            let mut r = row(name, dep, "Disabled by profile");
            let src = Source::ALL.iter().find(|s| s.id() == name);
            if src.is_none() && self.core.is_some()
                || src.is_some_and(|s| self.active.contains_key(s))
            {
                r.status = "Active".into();
                r.health = self.host.hub().health(name).ok().cloned();
                r.metrics = self
                    .host
                    .hub()
                    .discover(name)
                    .map_or(0, |c| c.metrics.len());
            } else if let Some(s) = src.filter(|s| self.policy.sources.contains(s)) {
                r.status = "Discovering".into();
                if let Some((retry, f)) = self.retry.get(s) {
                    r.retry_ms = Some(retry.saturating_sub(self.stamp.mono_us) / 1000);
                    r.status = format!("{f:?}");
                }
            }
            out.push(r);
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
            lost: page.lost,
            frames,
            providers: self.providers(),
            skipped: self.host.scheduler().skipped,
            dropped: self.host.scheduler().dropped,
        }))
    }
}

#[cfg(test)]
mod tests;
