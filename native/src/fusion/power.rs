//! Graphics-only driver power and optional GPU temperature. A fresh PnP frame opens a short admission
//! window. Only the isolated T3 leaf owns LowLevel.v1 and touches NVML.
use super::*;
use astral_gpu::Source as GpuSource;
use astral_sentinel::admission::Budget;

const PROVIDER: &str = "graphics.nvml-power";
const FIELDS: [&str; astral_gpu::power::FIELD_COUNT] = [
    "nvmlDeviceGetPowerUsage",
    "nvmlDeviceGetPciInfo_v3.busId",
    "nvmlDeviceGetPciInfo_v3.pciDeviceId",
    "nvmlSystemGetDriverVersion",
    "power.observed_utc_us",
    "nvmlDeviceGetTemperature[0]",
    "temperature.observed_utc_us",
];
const UNITS: [&str; FIELDS.len()] = ["mW", "enum", "id", "enum", "us", "C", "us"];
const PERIOD: u64 = 5 * SECOND;
const STALE: u64 = 3 * PERIOD;
const TIMEOUT: u64 = 450_000;
const FRAME_BYTES: usize = 64 << 10;

// A failed setup consumes an attempt too. Extend the same process-wide
// deadline through cleanup so even a very slow call cannot cause a burst.
static NEXT_ATTEMPT: Mutex<Option<Instant>> = Mutex::new(None);
fn claim(slot: &mut Option<Instant>, now: Instant) -> bool {
    if slot.is_some_and(|deadline| now < deadline) {
        return false;
    }
    *slot = Some(now + Duration::from_micros(PERIOD));
    true
}

#[derive(Default)]
pub(super) struct Power {
    last: Option<Stamp>,
    next: u64,
    fault: Option<Fault>,
    health: Option<Health>,
    pub(super) epoch: Cancellation,
}

fn scoped(profile: Profile, c: &mut Conditions, clear: Result<(), Fault>) -> Result<Budget, Fault> {
    if profile != Profile::Graphics || !c.ac || !reserve_ok(c) {
        return Err(Fault::Denied);
    }
    clear?;
    let budget = GpuSource::NvmlPower.budget(PERIOD, PERIOD, FIELDS.len() as u32)?;
    if budget.activities
        != std::collections::BTreeSet::from([Activity::Background, Activity::LowLevel])
        || budget.exclusive != ["sensor.low-level", "phase1.nvml", "nvidia.driver"]
    {
        return Err(Fault::Incompatible);
    }
    c.approved.insert(Activity::LowLevel);
    c.external_sensor_clear = true;
    Ok(budget)
}

fn ac() -> bool {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    // SAFETY: Windows fills a local fixed-size status structure.
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut status) != 0 && status.ACLineStatus == 1 }
}

fn clear() -> Result<(), Fault> {
    if !ac() || !reserve_ok(&conditions()) {
        return Err(Fault::Denied);
    }
    astral_gpu::power::external_clear()
}

fn bus(key: &str) -> Result<String, Fault> {
    let [b, s, f] = astral_gpu::power::address(key)?;
    Ok(format!("00000000:{b:02X}:{s:02X}.{f:X}"))
}

fn schema(cat: &Catalog, key: &str, boot: &str) -> Result<(), Fault> {
    cat.validate()?;
    if cat.provider != PROVIDER
        || cat.devices.len() != 1
        || cat.metrics.len() != FIELDS.len()
        || !cat.modes.contains(&Mode::OnDemand)
        || cat.conflicts != ["sensor.low-level", "phase1.nvml", "nvidia.driver"]
        || serde_json::to_vec(cat).map_err(|_| Fault::Invalid)?.len() > FRAME_BYTES / 2
    {
        return Err(Fault::Incompatible);
    }
    let d = &cat.devices[0];
    if d.local_id != key
        || d.kind != DeviceKind::Gpu
        || d.state != Capability::Available
        || !matches!(&d.anchor, Anchor::Boot { boot: b, key: k } if b == boot && k == key)
    {
        return Err(Fault::Incompatible);
    }
    for (i, field) in FIELDS.iter().enumerate() {
        let m = cat
            .metrics
            .iter()
            .find(|m| m.original_id == *field)
            .ok_or(Fault::Invalid)?;
        if m.id != format!("{key}/{field}")
            || m.device != key
            || m.source != "nvml-power"
            || m.state != Capability::Available
            || m.cadence.stale_us != STALE
            || !m.cadence.supports(PERIOD)
            || m.kind
                != (if i == 1 || i == 3 {
                    Kind::Enumeration
                } else {
                    Kind::Gauge
                })
            || m.unit != UNITS[i]
            || m.original_unit != m.unit
            || m.class
                != (if matches!(i, 4 | 6) {
                    Class::OperatingSystem
                } else {
                    Class::DriverReport
                })
        {
            return Err(Fault::Incompatible);
        }
    }
    Ok(())
}

fn readings(b: &Batch, key: &str, now: u64) -> Result<(), Fault> {
    if b.provider != PROVIDER
        || b.samples.len() != FIELDS.len()
        || serde_json::to_vec(b).map_err(|_| Fault::Invalid)?.len() > FRAME_BYTES / 2
    {
        return Err(Fault::Incompatible);
    }
    let sample = |i: usize| {
        let id = format!("{key}/{}", FIELDS[i]);
        b.samples
            .iter()
            .find(|s| s.id == id && s.age_us == 0 && s.interval_us == 0 && s.uncertainty.is_none())
            .ok_or(Fault::Unavailable)
    };
    let value = |i: usize| {
        let s = sample(i)?;
        if s.quality != Quality::Good {
            return Err(Fault::Unavailable);
        }
        s.value.as_ref().ok_or(Fault::Unavailable)
    };
    let expected = bus(key)?;
    let integer = |v: &Value| match v {
        Value::Gauge(n) if n.fract() == 0. && (0.0..=u32::MAX as f64).contains(n) => Ok(*n as u32),
        _ => Err(Fault::Invalid),
    };
    if matches!(integer(value(0)?)?, 0 | u32::MAX) {
        return Err(Fault::Unavailable);
    }
    let packed = integer(value(2)?)?;
    if !matches!(value(1)?, Value::Enumeration(text) if *text == expected)
        || packed & 0xffff != 0x10de
        || !(1..0xffff).contains(&(packed >> 16))
        || !matches!(value(3)?, Value::Enumeration(text) if !text.trim().is_empty())
    {
        return Err(Fault::Incompatible);
    }
    let receipt = |i| match value(i)? {
        Value::Gauge(n)
            if n.fract() == 0.
                && *n >= b.stamp.utc_us as f64
                && *n <= now.saturating_add(999) as f64
                && *n - (b.stamp.utc_us as f64) < gpu::PERIOD as f64 =>
        {
            Ok(*n)
        }
        _ => Err(Fault::Incompatible),
    };
    let watts_at = receipt(4)?;
    let (temp, at) = (sample(5)?, sample(6)?);
    if temp.quality != at.quality {
        return Err(Fault::Incompatible);
    }
    match temp.quality {
        Quality::Good if (1..=150).contains(&integer(value(5)?)?) && receipt(6)? >= watts_at => {
            Ok(())
        }
        Quality::Unsupported | Quality::Denied | Quality::Invalid
            if temp.value.is_none() && at.value.is_none() =>
        {
            Ok(())
        }
        _ => Err(Fault::Incompatible),
    }
}

// T0 admits the budget before Initialize. Close the leaf before returning
// a batch to T0. A failing shutdown or late conflict cannot become evidence.
struct Checked<P> {
    inner: P,
    key: String,
    stamp: Stamp,
    deadline: u64,
    closed: bool,
    lifetime: Cancellation,
    health: Arc<std::sync::OnceLock<Health>>,
    check: fn() -> Result<(), Fault>,
}
impl<P: Provider> Checked<P> {
    fn close(&mut self) -> Response {
        if self.closed {
            return Ok(Reply::Stopped);
        }
        self.closed = true;
        match self
            .inner
            .handle(Request::Shutdown, &Cancellation::default())?
        {
            Reply::Stopped => Ok(Reply::Stopped),
            _ => Err(Fault::Failed),
        }
    }
    fn verify(&self, cancel: &Cancellation, slack: u64) -> Result<(), Fault> {
        (self.check)()?;
        cancel.check()?;
        self.lifetime.check()?;
        if metrics::ticks() * 1000 + slack >= self.deadline {
            return Err(Fault::Timeout);
        }
        Ok(())
    }
}
impl<P: Provider> Provider for Checked<P> {
    fn handle(&mut self, r: Request, cancel: &Cancellation) -> Response {
        if r == Request::Shutdown {
            return self.close();
        }
        if self.closed {
            return Err(Fault::Disconnected);
        }
        match &r {
            Request::Initialize | Request::Discover => {}
            Request::Sample { ids, stamp } if stamp == &self.stamp && ids == &fields(&self.key) => {
            }
            _ => return Err(Fault::Denied),
        }
        self.verify(cancel, 2 * TIMEOUT)?;
        let reply = self.inner.handle(r, cancel)?;
        match &reply {
            Reply::Ready => {}
            Reply::Catalog(c) => schema(c, &self.key, &self.stamp.boot)?,
            Reply::Batch(b) => {
                if b.stamp != self.stamp {
                    return Err(Fault::Incompatible);
                }
                readings(b, &self.key, metrics::now() * 1000)?;
                let health = match self.inner.handle(Request::Health, cancel)? {
                    Reply::Health(h)
                        if h.state == Capability::Available
                            && h.last_fault.is_none()
                            && h.diagnostics.get("rediscover") == Some(&0) =>
                    {
                        h
                    }
                    _ => return Err(Fault::Unavailable),
                };
                self.close()?;
                self.verify(cancel, 0)?;
                self.health.set(health).map_err(|_| Fault::Conflict)?;
            }
            _ => return Err(Fault::Invalid),
        }
        Ok(reply)
    }
}
fn fields(key: &str) -> Vec<String> {
    FIELDS.iter().map(|name| format!("{key}/{name}")).collect()
}

impl Fusion {
    pub(crate) fn bind_power_epoch(&mut self, stop: Cancellation) {
        self.watts.epoch = stop;
    }

    pub(super) fn clear_watts(&mut self, fault: Option<Fault>) {
        if self.watts.last.take().is_some() {
            self.projection.forget(PROVIDER);
        }
        self.watts.health = None;
        self.watts.fault = fault;
    }

    fn power_room(&self) -> Result<(), Fault> {
        let mut series = FIELDS.len();
        let mut bytes = FRAME_BYTES;
        for p in [
            CORE,
            Source::Pnp.id(),
            Source::Engines.id(),
            gpu::SUMMARY,
            "graphics.dxgi",
        ] {
            match self.host.hub().discover(p) {
                Ok(cat) => {
                    series += cat.metrics.len();
                    bytes +=
                        serde_json::to_vec(cat).map_err(|_| Fault::Invalid)?.len() + (256 << 10);
                }
                Err(_) if p == CORE || p == Source::Pnp.id() => return Err(Fault::Unavailable),
                Err(_) => {}
            }
        }
        if series > self.policy.series.min(MAX_SERIES) || bytes > 12 << 20 {
            return Err(Fault::Exhausted);
        }
        Ok(())
    }

    fn power_attempt(&mut self, deadline: u64) -> Result<Record, Fault> {
        let key = self.power_target()?;
        self.power_room()?;
        let mut c = self.current_conditions();
        c.ac = ac();
        let budget = scoped(
            self.selection.profile,
            &mut c,
            astral_gpu::power::external_clear(),
        )?;
        let now = self.clock.stamp(metrics::now(), metrics::ticks());
        if now.discontinuity(&self.stamp) || now.mono_us + 2 * TIMEOUT >= deadline {
            return Err(Fault::Timeout);
        }
        self.stamp = now;
        self.leases(&c)?;
        if self.power_target()? != key
            || self.windows_held(&c, false)
            || self
                .active
                .get(&Source::Pnp)
                .is_none_or(|a| a.expires <= deadline)
        {
            return Err(Fault::Denied);
        }
        let src = GpuSource::NvmlPower;
        self.cancel.check()?;
        self.watts.epoch.check()?;
        let worker = Worker::start_with_args(
            &self.install.join(Source::Pnp.binary()),
            &[src.name(), &self.stamp.boot, &key],
            Duration::from_micros(TIMEOUT),
        )?;
        // The Hub marks a disconnected slot offline. Retain only the
        // actual sample-time health of this completed, checked visit.
        let health = Arc::new(std::sync::OnceLock::new());
        let provider = Checked {
            health: health.clone(),
            inner: self.graphics.bind_worker(src, worker),
            key: key.clone(),
            stamp: self.stamp.clone(),
            deadline,
            closed: false,
            lifetime: self.cancel.clone(),
            check: clear,
        };
        // The scoped LowLevel budget never enters the next ordinary advance.
        // No worker, vendor handle or active lease survives this attempt.
        self.host
            .connect(PROVIDER, provider, budget, &c, &self.watts.epoch)?;
        let cursor = self
            .host
            .sample_once(PROVIDER, fields(&key), &self.watts.epoch);
        let closed = self.host.disconnect(PROVIDER);
        closed?;
        self.watts.health = health.get().cloned();
        let (catalog, batch) = self
            .host
            .hub()
            .evidence(cursor?)
            .ok_or(Fault::Unavailable)?;
        Ok(Record {
            catalog: Arc::new(catalog.clone()),
            batch: batch.clone(),
        })
    }

    pub(super) fn power_step(
        &mut self,
        c: &Conditions,
        pressure: bool,
        tick: u64,
    ) -> Option<Record> {
        if !self.selection.driver_power()
            || self.windows_held(c, pressure)
            || self.watts.epoch.check().is_err()
            || self.cancel.check().is_err()
            || self.trace.is_some()
            || !self.active.contains_key(&Source::Pnp)
            || !self.gpu.fresh(&self.stamp)
        {
            self.clear_watts(None);
            return None;
        }
        if let Some(last) = &self.watts.last {
            if self.stamp.discontinuity(last) || tick.saturating_sub(last.mono_us) >= STALE {
                self.clear_watts(Some(Fault::Unavailable));
            } else if let Err(f) = clear() {
                self.clear_watts(Some(f));
                return None;
            }
        }
        // Only dispatch on the just-committed PnP tick, never on an engine
        // snapshot, a discovery tick, a replay, or a UI subscription.
        let Ok(deadline) = self.power_deadline() else {
            return None;
        };
        if deadline != tick + gpu::PERIOD || tick == self.last_attempt || tick < self.watts.next {
            return None;
        }
        let claimed = NEXT_ATTEMPT
            .lock()
            .is_ok_and(|mut slot| claim(&mut slot, Instant::now()));
        if !claimed {
            return None;
        }
        let result = self.power_attempt(deadline);
        let retry = if result.is_ok() { PERIOD } else { 30 * SECOND };
        if let Ok(mut slot) = NEXT_ATTEMPT.lock() {
            // Keep the failure delay across profile changes and pauses.
            *slot = Some(Instant::now() + Duration::from_micros(retry));
        }
        self.watts.next = metrics::ticks() * 1000 + retry;
        match result {
            Ok(record) => {
                self.watts.last = Some(record.batch.stamp.clone());
                self.watts.fault = None;
                // If presentation fails, do not lose the one committed Echo offer.
                if let Err(f) = self.projection.update(&record.catalog, &record.batch) {
                    self.clear_watts(Some(f));
                }
                Some(record)
            }
            Err(f) => {
                self.clear_watts(Some(f));
                None
            }
        }
    }

    pub(super) fn power_state(&self) -> ProviderState {
        let mut r = row(
            PROVIDER,
            "NVIDIA NVML driver power",
            "Waiting for fresh display D0",
        );
        let now = metrics::ticks() * 1000;
        r.policy_us = Some(PERIOD);
        if let Some(f) = self.watts.fault {
            r.status = format!("Held · {f:?}");
            r.retry_ms = Some(self.watts.next.saturating_sub(now) / 1000);
        } else if let Some(s) = &self.watts.last {
            let current = self.clock.stamp(metrics::now(), now / 1000);
            if self.gpu.fresh(&current)
                && !current.discontinuity(s)
                && now.saturating_sub(s.mono_us) < STALE
                && self.watts.epoch.check().is_ok()
            {
                r.health = self.watts.health.clone();
                r.status = "Active".into();
                r.metrics = FIELDS.len();
            } else {
                r.status = "Stale".into();
            }
        }
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use astral_sentinel::admission::{Governor, RESERVE};
    use std::sync::atomic::AtomicUsize;

    const KEY: &str = "pci.4318.0.10.21.0";

    fn conditions_fixture() -> Conditions {
        Conditions {
            ac: true,
            free: Some([RESERVE + (128 << 20); 2]),
            ..Default::default()
        }
    }

    #[test]
    fn foreground_opt_in_is_narrow_and_never_sufficient_for_admission() {
        let startup =
            |args: &[&str]| Selection::startup(args.iter().copied().map(std::ffi::OsString::from));
        for args in [
            &[][..],
            &["--background"],
            &["--graphics", "--background"],
            &["--graphics", "--graphics"],
        ] {
            assert_eq!(startup(args), Selection::default());
        }
        let selected = startup(&["--graphics"]);
        assert!(selected.driver_power());
        assert!(!selected.sensors && selected.policy().unwrap().diagnostics.is_empty());
        let mut c = conditions_fixture();
        assert!(scoped(Profile::Standard, &mut c, Ok(())).is_err());
        assert!(scoped(Profile::Graphics, &mut c, Err(Fault::Conflict)).is_err());
        assert!(!c.external_sensor_clear && !c.approved.contains(&Activity::LowLevel));
        c.ac = false;
        assert!(scoped(Profile::Graphics, &mut c, Ok(())).is_err());
        c.ac = true;
        let mut g = Governor::default();
        let b = scoped(Profile::Graphics, &mut c, Ok(())).unwrap();
        assert_eq!((b.series, b.period_us), (FIELDS.len() as u32, PERIOD));
        assert_eq!(
            g.admit(0, b.clone(), &conditions_fixture()),
            Err(Fault::Denied)
        );
        let id = g.admit(0, b.clone(), &c).unwrap();
        assert_eq!(g.admit(1, b, &c), Err(Fault::Conflict));
        c.external_sensor_clear = false;
        assert_eq!(g.revoked(2, &c), vec![id]);
        assert!(g.release(id));
        let mut slot = None;
        let t = Instant::now();
        assert!(claim(&mut slot, t));
        assert!(!claim(&mut slot, t + Duration::from_micros(PERIOD - 1)));
        assert!(claim(&mut slot, t + Duration::from_micros(PERIOD)));
        slot = Some(t + Duration::from_secs(30));
        assert!(!claim(&mut slot, t + Duration::from_secs(29)));
        assert!(claim(&mut slot, t + Duration::from_secs(30)));
    }

    fn fixture() -> (Catalog, Batch) {
        let mut c = crate::directory::fixture::catalog(0, FIELDS.len(), 1);
        c.provider = PROVIDER.into();
        c.modes = vec![Mode::OnDemand];
        c.conflicts = GpuSource::NvmlPower
            .budget(PERIOD, PERIOD, FIELDS.len() as u32)
            .unwrap()
            .exclusive;
        let device = &mut c.devices[0];
        device.local_id = KEY.into();
        device.kind = DeviceKind::Gpu;
        device.anchor = Anchor::Boot {
            boot: "fixture".into(),
            key: KEY.into(),
        };
        let stamp = Stamp {
            boot: "fixture".into(),
            run: "synthetic".into(),
            utc_us: 1000,
            mono_us: 1000,
        };
        let mut b = Batch {
            provider: c.provider.clone(),
            provider_version: c.provider_version.clone(),
            generation: 1,
            sequence: 1,
            stamp,
            gap: true,
            samples: vec![],
        };
        let values = [
            ("mW", Value::Gauge(25000.0)),
            ("enum", Value::Enumeration("00000000:0A:15.0".into())),
            ("id", Value::Gauge(0x123410de_u32 as f64)),
            ("enum", Value::Enumeration("fixture".into())),
            ("us", Value::Gauge(1000.0)),
            ("C", Value::Gauge(64.0)),
            ("us", Value::Gauge(1100.0)),
        ];
        for ((m, (unit, value)), field) in c.metrics.iter_mut().zip(values).zip(FIELDS) {
            m.id = format!("{KEY}/{field}");
            m.original_id = field.into();
            m.source = "nvml-power".into();
            m.device = KEY.into();
            m.class = if unit == "us" {
                Class::OperatingSystem
            } else {
                Class::DriverReport
            };
            m.unit = unit.into();
            m.original_unit = unit.into();
            m.kind = if unit == "enum" {
                Kind::Enumeration
            } else {
                Kind::Gauge
            };
            m.cadence = Cadence {
                min_us: PERIOD,
                default_us: PERIOD,
                max_us: TTL,
                stale_us: STALE,
            };
            b.samples.push(Sample {
                id: m.id.clone(),
                value: Some(value),
                age_us: 0,
                interval_us: 0,
                quality: Quality::Good,
                uncertainty: None,
            });
        }
        (c, b)
    }

    #[test]
    fn snapshot_binds_all_fields_to_one_boot_and_pci_address() {
        let (mut c, b) = fixture();
        schema(&c, KEY, "fixture").unwrap();
        readings(&b, KEY, 1000).unwrap();
        assert!(schema(&c, KEY, "other").is_err());
        c.metrics[0].unit = "W".into();
        assert!(schema(&c, KEY, "fixture").is_err());
        for (i, wrong) in [
            (0, Value::Gauge(0.0)),
            (1, Value::Enumeration("00000000:0B:15.0".into())),
            (2, Value::Gauge(0x12341002_u32 as f64)),
            (3, Value::Enumeration("".into())),
            (4, Value::Gauge(999.0)),
            (5, Value::Gauge(0.0)),
            (5, Value::Gauge(64.5)),
            (5, Value::Gauge(151.0)),
            (6, Value::Gauge(999.0)),
            (6, Value::Gauge(2000.0)),
        ] {
            let mut altered = b.clone();
            altered.samples[i].value = Some(wrong);
            assert!(readings(&altered, KEY, 1000).is_err());
        }
        for i in 0..FIELDS.len() {
            let mut bad = b.clone();
            bad.samples[i].expire(Quality::Missing);
            assert!(readings(&bad, KEY, 1000).is_err());
        }
    }

    #[test]
    fn temperature_requires_own_receipt_or_a_matched_null_pair() {
        let (mut c, mut b) = fixture();
        c.metrics[5].unit = "deciC".into();
        assert!(schema(&c, KEY, "fixture").is_err());
        b.samples[4].value = Some(Value::Gauge(1101.0));
        assert!(readings(&b, KEY, 1000).is_err());
        b.samples[4].value = Some(Value::Gauge(1100.0));
        readings(&b, KEY, 1000).unwrap();
        for q in [Quality::Unsupported, Quality::Denied, Quality::Invalid] {
            let mut nullable = b.clone();
            nullable.samples[5].expire(q);
            assert!(readings(&nullable, KEY, 1000).is_err());
            nullable.samples[6].expire(q);
            readings(&nullable, KEY, 1000).unwrap();
            nullable.samples[5].value = Some(Value::Gauge(64.0));
            assert!(readings(&nullable, KEY, 1000).is_err());
        }
        for q in [
            Quality::Missing,
            Quality::Stale,
            Quality::Gone,
            Quality::Failed,
        ] {
            b.samples[5].expire(q);
            b.samples[6].expire(q);
            assert!(readings(&b, KEY, 1000).is_err());
        }
        b.samples[5].expire(Quality::Denied);
        b.samples[6].expire(Quality::Unsupported);
        assert!(readings(&b, KEY, 1000).is_err());
        b.samples[6].expire(Quality::Denied);
        b.samples[6].age_us = 1;
        assert!(readings(&b, KEY, 1000).is_err());
    }

    struct Fake {
        closed: Arc<AtomicUsize>,
        unhealthy: bool,
        fail_close: bool,
    }
    impl Provider for Fake {
        fn handle(&mut self, r: Request, _: &Cancellation) -> Response {
            match r {
                Request::Initialize => Ok(Reply::Ready),
                Request::Discover => Ok(Reply::Catalog(fixture().0)),
                Request::Sample { .. } => Ok(Reply::Batch(fixture().1)),
                Request::Health => Ok(Reply::Health(Health {
                    state: Capability::Available,
                    last_fault: None,
                    diagnostics: [("rediscover".into(), u32::from(self.unhealthy))].into(),
                })),
                Request::Shutdown => {
                    self.closed.fetch_add(1, Ordering::SeqCst);
                    if self.fail_close {
                        Err(Fault::Failed)
                    } else {
                        Ok(Reply::Stopped)
                    }
                }
                _ => Err(Fault::Denied),
            }
        }
    }

    #[test]
    fn no_commit_on_late_conflict_epoch_change_bad_health_timeout_or_cleanup_failure() {
        static PROBES: AtomicUsize = AtomicUsize::new(0);
        for case in 0..6 {
            let mut c = conditions_fixture();
            let budget = scoped(Profile::Graphics, &mut c, Ok(())).unwrap();
            let stamp = fixture().1.stamp;
            let mut rt = Runtime::new(
                Hub::new(96, 12 << 20).unwrap(),
                Scheduler::new(8).unwrap(),
                stamp.clone(),
            )
            .unwrap();
            let epoch = Cancellation::default();
            let calls = Arc::new(AtomicUsize::new(0));
            let health = Arc::new(std::sync::OnceLock::new());
            let checked = Checked {
                health: health.clone(),
                inner: Fake {
                    closed: calls.clone(),
                    unhealthy: case == 3,
                    fail_close: case == 4,
                },
                stamp: stamp.clone(),
                key: KEY.into(),
                closed: false,
                lifetime: Cancellation::default(),
                deadline: if case == 5 { 0 } else { u64::MAX },
                check: if case == 1 {
                    || {
                        if PROBES.fetch_add(1, Ordering::SeqCst) == 3 {
                            Err(Fault::Conflict)
                        } else {
                            Ok(())
                        }
                    }
                } else {
                    || Ok(())
                },
            };
            let result = rt.connect(PROVIDER, checked, budget.clone(), &c, &epoch);
            if case == 5 {
                assert_eq!(result, Err(Fault::Timeout));
            } else {
                result.unwrap();
                if case == 2 {
                    epoch.cancel();
                }
                let read = rt.sample_once(PROVIDER, fields(KEY), &epoch);
                assert_eq!(read.is_ok(), case == 0);
                if case == 1 {
                    assert_eq!(read, Err(Fault::Conflict));
                }
                rt.disconnect(PROVIDER).unwrap();
            }
            assert_eq!(rt.hub().evidence(1).is_some(), case == 0);
            assert_eq!(
                health.get().map(|h| h.state),
                (case == 0).then_some(Capability::Available)
            );
            assert_eq!(calls.load(Ordering::SeqCst), 1);
            let restored = rt.reserve_host(budget, &c).unwrap();
            assert!(rt.release_host(restored));
        }
    }
}
