//! A single, explicitly requested passive Windows observation. No application launch,
//! global counter changes, injection, subscriptions or arbitrary adapter dispatch.
use super::*;
#[cfg(test)]
mod tests;
use astral_sentinel::{
    admission::{Activity, Budget, Conditions},
    runtime::Runtime,
    schedule::Clock,
};
#[cfg(any(windows, test))]
use std::collections::BTreeMap;
use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    time::{Duration, Instant},
};

pub const MIN_PERIOD_US: u64 = 100_000;
const MAX_PERIOD_US: u64 = 5_000_000;

#[derive(Clone, Copy, Debug)]
pub struct Plan {
    pub duration_us: u64,
    pub period_us: u64,
}

impl Plan {
    pub fn rows(self) -> Result<usize, Fault> {
        if !(MIN_PERIOD_US..=MAX_PERIOD_US).contains(&self.period_us)
            || self.duration_us > MAX_DURATION_US
            || self.duration_us < 2 * self.period_us
        {
            return Err(Fault::Invalid);
        }
        let n = (self.duration_us / self.period_us) as usize;
        if n > MAX_ROWS {
            return Err(Fault::Exhausted);
        }
        Ok(n)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Process,
    Thread,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub scope: Scope,
    pub id: u32,
    pub creation_ticks: u64,
}

pub(crate) trait Counter: Send {
    fn read(&self) -> Result<u64, Fault>;
}

pub(crate) type Open = fn(Target) -> Result<Box<dyn Counter>, Fault>;

/// One open handle per generation. Recovery must revalidate the original target.
pub struct Cycles {
    target: Target,
    boot: String,
    open: Open,
    counter: Option<Box<dyn Counter>>,
    catalog: Catalog,
    health: Health,
    sequence: u64,
    previous: Option<(Stamp, u64)>,
}

impl Cycles {
    #[cfg(any(windows, test))]
    pub(crate) fn new(target: Target, boot: String, open: Open) -> Result<Self, Fault> {
        if target.id == 0
            || target.creation_ticks == 0
            || boot.trim().is_empty()
            || boot.len() > 128
            || boot.chars().any(char::is_control)
        {
            return Err(Fault::Invalid);
        }
        let (kind, original, name, scope) = match target.scope {
            Scope::Process => (
                DeviceKind::Process,
                "QueryProcessCycleTime",
                "process",
                "all process threads",
            ),
            Scope::Thread => (
                DeviceKind::Thread,
                "QueryThreadCycleTime",
                "thread",
                "one thread",
            ),
        };
        let id = format!("windows.{name}.cycles");
        let catalog = Catalog {
            provider: "t6.windows.cycles".into(),
            provider_version: env!("CARGO_PKG_VERSION").into(),
            generation: 0,
            modes: vec![Mode::OnDemand],
            dependencies: BTreeMap::from([("kernel32".into(), Capability::Available)]),
            privileges: BTreeMap::from([("query-limited-and-synchronize".into(), Capability::Available)]),
            conflicts: vec!["t6.task-observation".into()],
            devices: vec![Device {
                local_id: "task".into(),
                kind,
                anchor: Anchor::Task { boot: boot.clone(), id: target.id, creation_ticks: target.creation_ticks.to_string() },
                label: format!("Selected {name}"),
                state: Capability::Available,
            }],
            metrics: vec![Descriptor {
                id,
                original_id: original.into(),
                device: "task".into(),
                taxonomy: format!("cpu.{name}.cycles"),
                semantics: format!("Direct OS cumulative user and kernel CPU cycles for {scope} since creation. Processor-dependent clock basis. No PMU equivalence or time conversion."),
                name: format!("Windows {name} cycles"),
                description: "Task cycle accounting. Subtract only within an uninterrupted generation.".into(),
                kind: Kind::Cumulative { bits: 64, wraps: false },
                unit: "cycles".into(),
                original_unit: "cycles".into(),
                source: format!("kernel32.dll!{original}"),
                class: Class::OperatingSystem,
                state: Capability::Available,
                cadence: Cadence { min_us: MIN_PERIOD_US, default_us: 1_000_000, max_us: MAX_PERIOD_US, stale_us: 2 * MAX_PERIOD_US },
                verification: Verification::Observed,
            }],
        };
        Ok(Self {
            target,
            boot,
            open,
            counter: None,
            catalog,
            health: Health {
                state: Capability::Unavailable,
                last_fault: None,
                diagnostics: BTreeMap::new(),
            },
            sequence: 0,
            previous: None,
        })
    }

    fn reset(&mut self) {
        self.counter = None;
        self.previous = None;
        self.sequence = 0;
        self.health.state = Capability::Unavailable;
    }

    fn sample(&mut self, stamp: Stamp) -> Response {
        if stamp.boot != self.boot
            || stamp.run.trim().is_empty()
            || stamp.run.len() > 128
            || stamp.run.chars().any(char::is_control)
            || stamp.utc_us == 0
            || stamp.utc_us.max(stamp.mono_us) > MAX_SAFE_INTEGER
        {
            return Err(Fault::Invalid);
        }
        let mut gap = self.previous.is_none();
        if let Some((prev, _)) = &self.previous {
            if prev.run != stamp.run {
                return Err(Fault::Incompatible);
            }
            let dt = stamp
                .mono_us
                .checked_sub(prev.mono_us)
                .ok_or(Fault::Invalid)?;
            if dt < MIN_PERIOD_US {
                return Err(Fault::Exhausted);
            }
            gap = dt >= self.catalog.metrics[0].cadence.stale_us || stamp.discontinuity(prev);
        }
        let n = self.counter.as_ref().ok_or(Fault::Unavailable)?.read()?;
        let mut s = sample(&self.catalog.metrics[0].id, Value::Count(n.to_string()), 0);
        if self.previous.as_ref().is_some_and(|(_, old)| n < *old) {
            gap = true;
            s.value = None;
            s.quality = Quality::Reset;
        }
        self.sequence += 1;
        self.previous = Some((stamp.clone(), n));
        let mut b = batch(&self.catalog, self.sequence, stamp, vec![s]);
        b.gap = gap;
        Ok(Reply::Batch(b))
    }

    fn call(&mut self, request: Request) -> Response {
        match request {
            Request::Initialize | Request::Recover => {
                self.reset();
                let counter = (self.open)(self.target)?;
                counter.read()?; // check access before advertising the catalog
                if self.catalog.generation == MAX_SAFE_INTEGER {
                    return Err(Fault::Exhausted);
                }
                self.catalog.generation += 1;
                self.counter = Some(counter);
                self.health.state = Capability::Available;
                self.health.last_fault = None;
                Ok(Reply::Ready)
            }
            Request::Discover if self.counter.is_some() => Ok(Reply::Catalog(self.catalog.clone())),
            Request::Discover => Err(Fault::Unavailable),
            Request::Sample { ids, stamp }
                if ids.len() == 1 && ids[0] == self.catalog.metrics[0].id =>
            {
                self.sample(stamp)
            }
            Request::Health => Ok(Reply::Health(self.health.clone())),
            Request::Shutdown => {
                self.reset();
                Ok(Reply::Stopped)
            }
            _ => Err(Fault::Unsupported),
        }
    }
}

impl Provider for Cycles {
    fn handle(&mut self, request: Request, cancel: &Cancellation) -> Response {
        if request != Request::Shutdown {
            cancel.check()?;
        }
        let result =
            catch_unwind(AssertUnwindSafe(|| self.call(request))).unwrap_or(Err(Fault::Failed));
        if let Err(f) = result {
            if !matches!(
                f,
                Fault::Invalid | Fault::Unsupported | Fault::Incompatible | Fault::Exhausted
            ) {
                self.reset();
                self.health.state = match f {
                    Fault::Denied => Capability::Denied,
                    Fault::Disconnected => Capability::Gone,
                    Fault::Unavailable | Fault::Dependency => Capability::Unavailable,
                    _ => Capability::Failed,
                };
                self.health.last_fault = Some(f);
            }
        }
        result
    }
}

/// Explicit, exclusive host profiling. Use the shared clock and a current safety snapshot
/// from the supervisor. Only trusted native code can supply these, never imported data.
/// The host advances its runtime to the current time before calling. T0 refuses any overlap.
pub fn profile(
    runtime: &mut Runtime,
    provider: Cycles,
    plan: Plan,
    clock: &impl Clock,
    conditions: impl FnMut() -> Conditions,
    cancel: &Cancellation,
) -> Result<Capture, Fault> {
    let mut budget = Budget::observation(&provider.catalog, plan.period_us, 1, plan.duration_us);
    budget.activities.insert(Activity::Profiling);
    collect(runtime, provider, plan, clock, conditions, cancel, budget)
}

/// Standalone passive command. No PMU, stress, trace, high frequency or vendor instrumentation.
#[cfg(any(windows, test))]
pub(crate) fn observe(
    provider: Cycles,
    plan: Plan,
    cancel: &Cancellation,
) -> Result<Capture, Fault> {
    use astral_sentinel::{
        hub::Hub,
        schedule::{Scheduler, SystemClock},
    };
    use std::time::{SystemTime, UNIX_EPOCH};
    plan.rows()?;
    let us = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| Fault::Invalid)?
        .as_micros();
    let run = format!("t6-{us}-{}", std::process::id());
    let clock = SystemClock::new(provider.boot.clone(), run);
    let mut runtime = Runtime::new(
        Hub::new(MAX_ROWS, 1024 * 1024)?,
        Scheduler::new(1)?,
        clock.now()?,
    )?;
    let budget = Budget::observation(&provider.catalog, plan.period_us, 1, plan.duration_us);
    collect(
        &mut runtime,
        provider,
        plan,
        &clock,
        Conditions::default,
        cancel,
        budget,
    )
}

fn collect(
    runtime: &mut Runtime,
    provider: Cycles,
    plan: Plan,
    clock: &impl Clock,
    mut conditions: impl FnMut() -> Conditions,
    cancel: &Cancellation,
    budget: Budget,
) -> Result<Capture, Fault> {
    let rows = plan.rows()?;
    cancel.check()?;
    let key = provider.catalog.provider.clone();
    let started = Instant::now();
    let start = clock.now()?;
    if start.boot != provider.boot {
        return Err(Fault::Incompatible);
    }
    runtime.connect(&key, provider, budget, &conditions(), cancel)?;
    // Only disconnect after a successful connect. A conflicting lease belongs to someone else.
    let result = catch_unwind(AssertUnwindSafe(|| -> Result<Capture, Fault> {
        let catalog = runtime.hub().discover(&key)?.clone();
        let metric = catalog.metrics.first().ok_or(Fault::Unavailable)?;
        if metric.state != Capability::Available || !metric.cadence.supports(plan.period_us) {
            return Err(Fault::Unsupported);
        }
        let mut batches: Vec<Batch> = Vec::with_capacity(rows);
        let mut due = 0;
        let mut recheck = 0;
        let outcome = (|| {
            for _ in 0..rows {
                let stamp = loop {
                    cancel.check()?;
                    let now = clock.now()?;
                    let elapsed = now.elapsed(&start)?;
                    if elapsed >= plan.duration_us
                        || started.elapsed() >= Duration::from_micros(plan.duration_us)
                    {
                        return Err(Fault::Timeout);
                    }
                    if elapsed >= recheck || elapsed >= due {
                        if runtime
                            .advance(now.clone(), &conditions())?
                            .iter()
                            .any(|p| p == &key)
                        {
                            return Err(Fault::Denied);
                        }
                        recheck = elapsed + MIN_PERIOD_US;
                    }
                    if elapsed >= due {
                        due = elapsed + plan.period_us;
                        break now;
                    }
                    std::thread::sleep(Duration::from_micros((due - elapsed).min(10_000)));
                };
                let request = Request::Sample {
                    ids: vec![metric.id.clone()],
                    stamp,
                };
                let Reply::Batch(mut b) = runtime.manage(&key, request, cancel)? else {
                    return Err(Fault::Incompatible);
                };
                cancel.check()?;
                let end = clock.now()?;
                if end.elapsed(&start)? >= plan.duration_us
                    || end.elapsed(&b.stamp)? >= plan.period_us
                    || started.elapsed() >= Duration::from_micros(plan.duration_us)
                {
                    return Err(Fault::Timeout);
                }
                if let Some(prev) = batches.last() {
                    b.gap |= b.stamp.elapsed(&prev.stamp)? >= 2 * plan.period_us;
                }
                batches.push(b);
            }
            Ok(())
        })();
        Ok(Capture {
            catalog,
            batches,
            outcome,
        })
    }))
    .unwrap_or(Err(Fault::Failed));
    match runtime.disconnect(&key) {
        Ok(Reply::Stopped) | Err(Fault::Unavailable) => result,
        Ok(_) => Err(Fault::Invalid),
        Err(f) => Err(f),
    }
}
