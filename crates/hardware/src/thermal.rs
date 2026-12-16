//! AERO SM2 publisher timing in shadow mode. No start decision or thermal clearance.
//! This neither reads hardware nor treats the global timestamp as a register clock.
use super::*;
use astral_sentinel::validate::Index;

pub const CPU: &str = "f0000501.0:01000000.current";
const GROUP: &str = "f0000501.0";
const PERIOD: u64 = 2_000_000;
const SECOND: u64 = 1_000_000;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Timing {
    Hold,
    /// Distinct consecutive advances since a seed. A gap is never an advance.
    Warming(u8),
    /// Publisher timing only. Even here the CPU safety input is unqualified.
    Tracking,
}

struct Binding {
    catalog: Catalog,
    index: Index,
    boot: String,
    arrival: u64,
    silence: u64,
}

impl Binding {
    fn new(c: Catalog) -> Result<Self, Fault> {
        let index = c.validate()?;
        let d = c
            .devices
            .iter()
            .find(|d| d.local_id == GROUP)
            .ok_or(Fault::Unsupported)?;
        let Anchor::Boot { boot, key } = &d.anchor else {
            return Err(Fault::Incompatible);
        };
        let m = c
            .metrics
            .iter()
            .find(|m| m.id == CPU)
            .ok_or(Fault::Unsupported)?;
        if c.provider != Source::Hwinfo.id()
            || c.provider_version != concat!(env!("CARGO_PKG_VERSION"), "/SM2.1")
            || c.dependencies.get("HWiNFO_SENS_SM2") != Some(&Capability::Available)
            || d.label != "CPU [#0]: AMD Ryzen AI 7 350: Enhanced"
            || d.kind != DeviceKind::Sensor
            || d.state != Capability::Available
            || *key != format!("{}/{}", c.provider, opaque(GROUP.as_bytes()))
            || m.device != GROUP
            || m.source != c.provider
            || m.original_id != "01000000.current"
            || m.name != "CPU (Tctl/Tdie)"
            || m.kind != Kind::Gauge
            || m.taxonomy != "cpu.temperature.tctl_tdie.report"
            || m.semantics != "cpu.temperature.tctl_tdie.report/01000000.current"
            || m.unit != "°C"
            || m.original_unit != "°C"
            || !m.description.starts_with("HWiNFO SM2 type 1, current,")
            || m.state != Capability::Available
            || m.cadence.default_us != PERIOD
            || !matches!(
                m.verification,
                Verification::Observed | Verification::Recorded
            )
        {
            return Err(Fault::Incompatible);
        }
        let ttl = m.cadence.stale_us;
        Ok(Self {
            boot: boot.clone(),
            index,
            catalog: c,
            arrival: ttl.min(PERIOD + SECOND),
            silence: ttl.min(2 * PERIOD + SECOND),
        })
    }
}

struct Tick {
    mono: u64,
    utc: u64,
    celsius: f64,
}

/// One trusted host boot and run. Keep this object across rediscovery.
pub struct Shadow {
    binding: Binding,
    run: String,
    previous: Option<(Stamp, u64)>,
    tick: Option<Tick>,
    state: Timing,
    now: u64,
    needs_catalog: bool,
}

impl Shadow {
    pub fn bind(c: Catalog, run: &str) -> Result<Self, Fault> {
        if !valid(run) {
            return Err(Fault::Invalid);
        }
        Ok(Self {
            binding: Binding::new(c)?,
            run: run.into(),
            previous: None,
            tick: None,
            state: Timing::Hold,
            now: 0,
            needs_catalog: false,
        })
    }

    /// Call on loss, cancellation, transport error or unhealthy provider.
    pub fn invalidate(&mut self) {
        self.state = Timing::Hold;
        self.needs_catalog = true;
    }

    pub fn rebind(&mut self, c: Catalog) -> Result<(), Fault> {
        self.invalidate();
        let next = Binding::new(c)?;
        if next.boot != self.binding.boot
            || next.catalog.generation <= self.binding.catalog.generation
        {
            return Err(Fault::Incompatible);
        }
        self.binding = next;
        self.previous = None;
        self.needs_catalog = false;
        Ok(())
    }

    /// Poll on an independent monotonic timer even if the reader is silent.
    pub fn inspect(&mut self, now_us: u64) -> Timing {
        if now_us < self.now || now_us > MAX_SAFE_INTEGER {
            self.invalidate();
        } else {
            self.now = now_us;
            if self
                .tick
                .as_ref()
                .is_some_and(|t| now_us - t.mono >= self.binding.silence)
            {
                self.state = Timing::Hold;
            }
        }
        self.state
    }

    /// Raw T0 batch plus host receipt time in the batch's monotonic domain.
    /// Do not pass the hub's already-aged live projection here.
    pub fn update(&mut self, b: &Batch, now_us: u64) -> Result<Timing, Fault> {
        self.inspect(now_us);
        match self.accept(b, now_us) {
            Ok(phase) => {
                self.state = phase;
                Ok(phase)
            }
            Err(e) => {
                self.invalidate();
                Err(e)
            }
        }
    }

    /// The single reader must request Health immediately after this batch,
    /// before another refresh. Never use reconstructed poll time alone live.
    pub fn delivered(&mut self, b: &Batch, h: &Health, now_us: u64) -> Result<Timing, Fault> {
        let poll = h
            .diagnostics
            .get("sm2_poll_utc_s")
            .map(|s| u64::from(*s) * SECOND);
        if h.state != Capability::Available
            || h.last_fault.is_some()
            || h.diagnostics.get("polling_period_raw") != Some(&2000)
            || poll.is_none_or(|p| p == 0 || p > b.stamp.utc_us)
        {
            self.invalidate();
            return Err(Fault::Unavailable);
        }
        let result = self.update(b, now_us)?;
        if self.tick.as_ref().map(|t| t.utc) != poll {
            self.invalidate();
            return Err(Fault::Incompatible);
        }
        Ok(result)
    }

    fn accept(&mut self, b: &Batch, now: u64) -> Result<Timing, Fault> {
        if self.needs_catalog {
            return Err(Fault::Unavailable);
        }
        self.binding.index.check(&self.binding.catalog, b)?;
        let stamp = &b.stamp;
        if stamp.run != self.run || stamp.mono_us > now {
            return Err(Fault::Incompatible);
        }
        let gap = if let Some((old, seq)) = &self.previous {
            if stamp.discontinuity(old)
                || stamp.mono_us <= old.mono_us
                || stamp.utc_us < old.utc_us
                || b.sequence <= *seq
            {
                return Err(Fault::Invalid);
            }
            b.gap || b.sequence != seq + 1
        } else {
            if !b.gap {
                return Err(Fault::Incompatible);
            }
            true
        };
        self.previous = Some((stamp.clone(), b.sequence));
        let s = b
            .samples
            .iter()
            .find(|s| s.id == CPU)
            .ok_or(Fault::Unavailable)?;
        let Some(Value::Gauge(celsius)) = s.value else {
            return Err(Fault::Unavailable);
        };
        if s.quality != Quality::Good || s.interval_us != 0 {
            return Err(Fault::Invalid);
        }
        let mono = stamp.mono_us - s.age_us;
        let utc = stamp.utc_us - s.age_us;
        let mut seed = gap || self.state == Timing::Hold;
        if let Some(t) = &self.tick {
            if mono == t.mono {
                // Repeated ticks may age the previous reading, never recover it.
                if gap || celsius != t.celsius || utc.abs_diff(t.utc) > SECOND / 2 {
                    return Ok(Timing::Hold);
                }
                return Ok(self.state);
            }
            if mono < t.mono || utc <= t.utc {
                return Ok(Timing::Hold);
            }
            seed |= utc - t.utc > PERIOD;
        }
        self.tick = Some(Tick { mono, utc, celsius });
        // This qualified layout reports integral Unix seconds. A sub-second
        // projection on a new tick cannot prove which poll supplied the value.
        if !utc.is_multiple_of(SECOND) || now - mono >= self.binding.arrival {
            return Ok(Timing::Hold);
        }
        if seed {
            return Ok(Timing::Warming(0));
        }
        Ok(match self.state {
            Timing::Warming(n) if n < 3 => Timing::Warming(n + 1),
            _ => Timing::Tracking,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn catalog() -> Catalog {
        let mut s = Snapshot::new(Source::Hwinfo, "boot", "SM2.1", "HWiNFO_SENS_SM2");
        s.device(
            GROUP,
            "CPU [#0]: AMD Ryzen AI 7 350: Enhanced",
            DeviceKind::Sensor,
        )
        .unwrap();
        s.add(
            GROUP,
            "01000000.current",
            "CPU (Tctl/Tdie)",
            "°C",
            "cpu.temperature.tctl_tdie.report",
            "HWiNFO SM2 type 1, current, provider reset window for summaries",
            Class::Unspecified,
            Kind::Gauge,
            Ok(Value::Gauge(75.)),
        )
        .unwrap();
        s.catalog
    }
    fn batch(n: u64, sec: u64, age: u64) -> Batch {
        let time = (100 + sec) * SECOND;
        Batch {
            provider: Source::Hwinfo.id().into(),
            provider_version: catalog().provider_version,
            generation: 1,
            sequence: n,
            stamp: Stamp {
                boot: "boot".into(),
                run: "run".into(),
                mono_us: time,
                utc_us: time + SECOND * 100,
            },
            gap: n == 1,
            samples: vec![Sample {
                id: CPU.into(),
                quality: Quality::Good,
                value: Some(Value::Gauge(75.)),
                age_us: age,
                uncertainty: None,
                interval_us: 0,
            }],
        }
    }
    fn apply(s: &mut Shadow, b: Batch) -> Timing {
        s.update(&b, b.stamp.mono_us).unwrap()
    }
    fn fresh() -> Shadow {
        Shadow::bind(catalog(), "run").unwrap()
    }
    fn tracking() -> Shadow {
        let mut s = fresh();
        for n in 1..=5 {
            let expected = if n == 5 {
                Timing::Tracking
            } else {
                Timing::Warming((n - 1) as u8)
            };
            assert_eq!(apply(&mut s, batch(n, n * 2, SECOND)), expected);
        }
        s
    }

    #[test]
    fn actual_header_clock_and_health_required_at_delivery() {
        let b = batch(1, 2, SECOND);
        let mut h = Health {
            state: Capability::Available,
            last_fault: None,
            diagnostics: BTreeMap::from([
                ("polling_period_raw".into(), 2000),
                ("sm2_poll_utc_s".into(), 201),
            ]),
        };
        assert_eq!(
            fresh().delivered(&b, &h, 102 * SECOND),
            Ok(Timing::Warming(0))
        );
        for (key, value) in [
            ("polling_period_raw", 3000),
            ("sm2_poll_utc_s", 200),
            ("sm2_poll_utc_s", 203),
        ] {
            let mut bad = h.clone();
            bad.diagnostics.insert(key.into(), value);
            assert!(fresh().delivered(&b, &bad, 102 * SECOND).is_err());
        }
        h.state = Capability::Gone;
        assert!(fresh().delivered(&b, &h, 102 * SECOND).is_err());
        assert_eq!(
            crate::hwinfo::decode(&crate::tests::fixture(true), "boot")
                .unwrap()
                .diagnostics["sm2_poll_utc_s"],
            100
        );
    }

    #[test]
    fn delivery_includes_queue_and_is_strict_even_on_fast_reads() {
        let b = batch(1, 2, 2 * SECOND);
        assert_eq!(fresh().update(&b, 103 * SECOND - 1), Ok(Timing::Warming(0)));
        assert_eq!(fresh().update(&b, 103 * SECOND), Ok(Timing::Hold));
        assert_eq!(apply(&mut fresh(), batch(1, 3, 3 * SECOND)), Timing::Hold);
        let mut c = catalog();
        c.metrics[0].cadence.stale_us = 2 * SECOND;
        assert_eq!(apply(&mut Shadow::bind(c, "run").unwrap(), b), Timing::Hold);
    }
    #[test]
    fn same_tick_never_advances_or_extends_silence() {
        let mut s = tracking();
        assert_eq!(apply(&mut s, batch(6, 12, 3 * SECOND)), Timing::Tracking);
        assert_eq!(s.inspect(114 * SECOND - 1), Timing::Tracking);
        assert_eq!(s.inspect(114 * SECOND), Timing::Hold);
        assert_eq!(apply(&mut s, batch(7, 14, 5 * SECOND)), Timing::Hold);
        assert_eq!(apply(&mut s, batch(8, 15, SECOND)), Timing::Warming(0));
        assert_eq!(s.inspect(114 * SECOND), Timing::Hold);
        let mut s = tracking();
        let mut changed = batch(6, 11, 2 * SECOND);
        changed.samples[0].value = Some(Value::Gauge(76.));
        assert_eq!(apply(&mut s, changed), Timing::Hold);
    }
    #[test]
    fn gap_or_missed_update_restarts_without_bridging() {
        let mut s = tracking();
        let mut b = batch(6, 12, SECOND);
        b.gap = true;
        assert_eq!(apply(&mut s, b), Timing::Warming(0));
        assert_eq!(
            apply(&mut tracking(), batch(7, 12, SECOND)),
            Timing::Warming(0)
        );
        assert_eq!(apply(&mut tracking(), batch(6, 13, 0)), Timing::Warming(0));
        let mut s = tracking();
        let mut b = batch(6, 12, SECOND);
        b.stamp.utc_us += 500_001;
        assert!(s.update(&b, b.stamp.mono_us).is_err());
        assert_eq!(s.inspect(b.stamp.mono_us), Timing::Hold);
    }
    #[test]
    fn loss_rebind_cannot_restore_retired_tick() {
        let mut s = tracking();
        let mut gone = batch(6, 11, 2 * SECOND);
        gone.samples[0].expire(Quality::Gone);
        assert!(s.update(&gone, 111 * SECOND).is_err());
        assert!(s.update(&batch(7, 12, SECOND), 112 * SECOND).is_err());
        assert!(s.rebind(catalog()).is_err());
        let mut c = catalog();
        c.generation = 2;
        s.rebind(c).unwrap();
        let mut old = batch(1, 13, 4 * SECOND);
        old.generation = 2;
        assert_eq!(apply(&mut s, old), Timing::Hold);
        let mut next = batch(2, 14, SECOND);
        next.generation = 2;
        assert_eq!(apply(&mut s, next), Timing::Warming(0));
    }
    #[test]
    fn reject_wrong_identity_units_clock_and_quality() {
        for i in 0..5 {
            let mut c = catalog();
            match i {
                0 => c.devices[0].label.push('x'),
                1 => c.metrics[0].original_unit = "°F".into(),
                2 => c.metrics[0].original_id = "01000000.maximum".into(),
                3 => c.metrics[0].cadence.default_us = SECOND,
                _ => c.metrics[0].taxonomy = "vendor.temperature".into(),
            }
            assert!(Shadow::bind(c, "run").is_err());
        }
        for i in 0..6 {
            let mut s = tracking();
            let mut b = batch(6, 12, SECOND);
            match i {
                0 => b.stamp.boot = "other".into(),
                1 => b.generation = 2,
                2 => b.stamp.run = "other".into(),
                3 => b.samples[0].value = Some(Value::Gauge(f64::NAN)),
                4 => b.sequence = 5,
                _ => b.samples.push(b.samples[0].clone()),
            }
            assert!(s.update(&b, 112 * SECOND).is_err());
            assert_eq!(s.inspect(112 * SECOND), Timing::Hold);
        }
    }
}
