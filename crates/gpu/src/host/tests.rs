use super::*;
use astral_sentinel::admission::Governor;
const STEP: u64 = 1_000_000;
fn passive(s: Source, boot: &str, _: &Cancellation) -> Result<Frame, Fault> {
    let mut f = Frame::default();
    for key in [
        "pci.4318.0.1.0.0",
        "pci.4098.0.2.0.0",
        "npu.pci.4130.0.3.0.0",
    ] {
        f.insert(
            s,
            boot,
            Reading {
                key,
                label: "Fixture",
                original: POWER,
                unit: "enum",
                note: "Test",
                quality: Quality::Good,
                number: 0.,
                text: if key.starts_with("npu.") { "D3" } else { "D0" },
                pid: 0,
                birth: 0,
                interval: 0,
            },
        )?;
    }
    Ok(f)
}
fn now(n: u64) -> Stamp {
    Stamp {
        boot: "boot".into(),
        run: "test".into(),
        mono_us: n * STEP,
        utc_us: n * STEP,
    }
}
fn start() -> (Controller, Bound<Graphics>, Catalog) {
    let ctl = Controller::new(Profile::Engineering, "boot").unwrap();
    let mut worker = Graphics::new(Source::Power, LEAF.into());
    worker.reader = passive;
    let mut p = ctl.bind(Source::Power, worker, LEAF.into());
    let token = Cancellation::default();
    p.handle(Request::Initialize, &token).unwrap();
    let Reply::Catalog(c) = p.handle(Request::Discover, &token).unwrap() else {
        panic!()
    };
    (ctl, p, c)
}
fn read(p: &mut Bound<Graphics>, c: &Catalog, n: u64) -> Batch {
    let Reply::Batch(b) = p
        .handle(
            Request::Sample {
                ids: c.metrics.iter().map(|m| m.id.clone()).collect(),
                stamp: now(n),
            },
            &Cancellation::default(),
        )
        .unwrap()
    else {
        panic!()
    };
    b
}
#[test]
fn power_evidence_expires_and_does_not_authorize_sleeping_npu() {
    let (ctl, mut p, c) = start();
    let allowed = |s, n| {
        ctl.state
            .lock()
            .unwrap()
            .allow(ctl.profile, s, Some(&now(n)))
    };
    read(&mut p, &c, 1);
    assert_eq!(allowed(Source::Engines, 1), Err(Fault::Unavailable));
    read(&mut p, &c, 2);
    assert_eq!(allowed(Source::Engines, 2), Ok(()));
    assert_eq!(allowed(Source::Compute, 2), Err(Fault::Unavailable));
    assert_eq!(allowed(Source::Clients, 2), Err(Fault::Unavailable));
    assert_eq!(allowed(Source::Igcl, 2), Err(Fault::Unsupported));
    assert_eq!(allowed(Source::Nvml, 4), Err(Fault::Unavailable));
    assert_eq!(allowed(Source::Adl, 1), Err(Fault::Unavailable));
    assert_eq!(
        ctl.state
            .lock()
            .unwrap()
            .allow(Profile::Passive, Source::Graphics, None),
        Err(Fault::Denied)
    );
    read(&mut p, &c, 5);
    assert_eq!(allowed(Source::Nvml, 5), Err(Fault::Unavailable));
    read(&mut p, &c, 6);
    assert_eq!(allowed(Source::Nvml, 6), Ok(()));
    let mut partial = c.clone();
    partial
        .metrics
        .retain(|m| !m.device.starts_with("pci.4318."));
    read(&mut p, &partial, 7);
    assert_eq!(allowed(Source::Adl, 7), Err(Fault::Unavailable));
    read(&mut p, &c, 8);
    assert_eq!(allowed(Source::Adl, 8), Err(Fault::Unavailable));
    read(&mut p, &c, 9);
    let cancel = Cancellation::default();
    cancel.cancel();
    assert_eq!(p.handle(Request::Discover, &cancel), Err(Fault::Cancelled));
    assert_eq!(allowed(Source::Adl, 9), Err(Fault::Unavailable));
}
#[test]
fn transition_ring_stays_bounded_and_sleep_immediately_closes_gate() {
    let (ctl, mut p, c) = start();
    let mut b = read(&mut p, &c, 1);
    let mut t = ctl.state.lock().unwrap();
    for n in 2..=141 {
        b.gap = false;
        b.sequence = n;
        b.stamp = now(n);
        let s = b
            .samples
            .iter_mut()
            .find(|s| s.id.starts_with("pci.4318."))
            .unwrap();
        s.value = Some(Value::Enumeration(
            if n % 2 == 0 { "D3" } else { "D0" }.into(),
        ));
        t.ingest(&c, &b, STEP, Instant::now()).unwrap();
        assert_eq!(
            t.allow(ctl.profile, Source::Nvml, None),
            Err(Fault::Unavailable)
        );
    }
    drop(t);
    let (events, lost) = ctl.changes().unwrap();
    assert_eq!((events.len(), lost), (128, 12));
    assert_eq!((events[0].from, events[0].to), (Power::D0, Power::D3));
    assert_eq!(ctl.changes(), Ok((vec![], 0)));
}
#[test]
fn t2_background_ownership_conflicts_in_both_directions() {
    let mut conditions = Conditions {
        external_sensor_clear: true,
        ..Default::default()
    };
    conditions.approved.insert(Activity::LowLevel);
    let budget = |s: Source| s.budget(STEP, 10 * STEP, 10).unwrap();
    let mut t2 = budget(Source::Power);
    t2.exclusive = vec!["sensor.low-level".into()];
    for source in [Source::Nvml, Source::Adl, Source::Igcl, Source::Nvapi] {
        for (a, b) in [(t2.clone(), budget(source)), (budget(source), t2.clone())] {
            let mut gov = Governor::default();
            gov.admit(1, a, &conditions).unwrap();
            gov.admit(1, budget(Source::Power), &conditions).unwrap();
            assert_eq!(gov.admit(1, b, &conditions), Err(Fault::Conflict));
        }
    }
    for profile in [
        Profile::Passive,
        Profile::Standard,
        Profile::Gaming,
        Profile::Engineering,
    ] {
        for source in SOURCES {
            if let Some(us) = profile.period(source) {
                source.budget(us, 300 * STEP, MAX_SERIES as u32).unwrap();
                assert!(us < source.cadence().stale_us);
            }
        }
    }
}
#[test]
fn source_period_applies_across_subsets_and_rediscovery() {
    let (ctl, mut p, c) = start();
    read(&mut p, &c, 1);
    assert_eq!(
        p.handle(Request::Discover, &Cancellation::default()),
        Err(Fault::Exhausted)
    );
    let mut stamp = now(1);
    stamp.mono_us += 1;
    assert_eq!(
        p.handle(
            Request::Sample {
                ids: vec![c.metrics[0].id.clone()],
                stamp
            },
            &Cancellation::default()
        ),
        Err(Fault::Exhausted)
    );
    assert_eq!(p.worker.costs["sample.attempts"], 1);
    assert!(ctl.state.lock().unwrap().states.is_empty());
}
#[test]
fn timeout_requires_fresh_observations_and_backoff() {
    let (ctl, mut p, c) = start();
    read(&mut p, &c, 1);
    read(&mut p, &c, 2);
    let mut worker = Graphics::new(Source::Nvml, LEAF.into());
    worker.reader = |_, _, _| Err(Fault::Timeout);
    let mut vendor = ctl.bind(Source::Nvml, worker, LEAF.into());
    let token = Cancellation::default();
    vendor.handle(Request::Initialize, &token).unwrap();
    assert_eq!(
        vendor.handle(Request::Discover, &token),
        Err(Fault::Timeout)
    );
    assert!(ctl.state.lock().unwrap().states.is_empty());
    read(&mut p, &c, 3);
    read(&mut p, &c, 4);
    assert_eq!(
        vendor.handle(Request::Discover, &token),
        Err(Fault::Unavailable)
    );
    let Reply::Health(h) = vendor.handle(Request::Health, &token).unwrap() else {
        panic!()
    };
    assert_eq!(h.diagnostics["discover.attempts"], 1);
    assert_eq!(h.diagnostics["discover.faults"], 1);
    assert_eq!(
        h.diagnostics["discover.peak_us"],
        h.diagnostics["discover.last_us"]
    );
    assert_eq!(h.diagnostics["rediscover"], 1);
    assert_eq!(vendor.handle(Request::Shutdown, &token), Ok(Reply::Stopped));
}

// A synchronous fixture inserts an invalidation exactly between the native
// response and the guard's commit. No timing sleeps or hardware required.
struct Interrupt {
    worker: Graphics,
    state: Arc<Mutex<Tracker>>,
    interrupt: bool,
}
impl Provider for Interrupt {
    fn handle(&mut self, r: Request, cancel: &Cancellation) -> Response {
        let race = self.interrupt && matches!(r, Request::Sample { .. });
        let response = self.worker.handle(r, cancel);
        if race {
            let mut t = self.state.lock().unwrap();
            if self.worker.source == Source::Power {
                assert_eq!(
                    t.allow(Profile::Engineering, Source::Nvml, None),
                    Err(Fault::Unavailable)
                );
            }
            t.invalidate();
        }
        response
    }
}
fn request(c: &Catalog, step: u64) -> Request {
    Request::Sample {
        ids: c.metrics.iter().map(|m| m.id.clone()).collect(),
        stamp: now(step),
    }
}
#[test]
fn power_reply_cannot_repopulate_after_reset() {
    let (ctl, mut p, c) = start();
    read(&mut p, &c, 1);
    read(&mut p, &c, 2);
    let interrupt = Interrupt {
        worker: p.worker,
        state: ctl.state.clone(),
        interrupt: true,
    };
    let mut bound = ctl.bind(Source::Power, interrupt, LEAF.into());
    bound.catalog = Some(c.clone());
    let token = Cancellation::default();
    assert_eq!(
        bound.handle(request(&c, 3), &token),
        Err(Fault::Unavailable)
    );
    assert!(ctl.state.lock().unwrap().states.is_empty());
    bound.worker.interrupt = false;
    bound.handle(request(&c, 4), &token).unwrap();
    assert_eq!(
        ctl.state
            .lock()
            .unwrap()
            .allow(ctl.profile, Source::Nvml, None),
        Err(Fault::Unavailable)
    );
    bound.handle(request(&c, 5), &token).unwrap();
    assert_eq!(
        ctl.state
            .lock()
            .unwrap()
            .allow(ctl.profile, Source::Nvml, None),
        Ok(())
    );
}

#[test]
fn active_results_require_unbroken_power_and_recovery() {
    for in_flight in [true, false] {
        let (ctl, mut p, c) = start();
        read(&mut p, &c, 1);
        read(&mut p, &c, 2);
        let mut worker = Graphics::new(Source::Nvml, LEAF.into());
        worker.reader = passive;
        let interrupt = Interrupt {
            worker,
            state: ctl.state.clone(),
            interrupt: in_flight,
        };
        let mut vendor = ctl.bind(Source::Nvml, interrupt, LEAF.into());
        let token = Cancellation::default();
        vendor.handle(Request::Initialize, &token).unwrap();
        let Reply::Catalog(old) = vendor.handle(Request::Discover, &token).unwrap() else {
            panic!()
        };
        let first = vendor.handle(request(&old, 2), &token);
        if in_flight {
            assert_eq!(first, Err(Fault::Unavailable));
            vendor.worker.interrupt = false;
        } else {
            assert!(matches!(first, Ok(Reply::Batch(_))));
            p.worker.reader = |s, boot, cancel| {
                let mut f = passive(s, boot, cancel)?;
                for (d, row) in f.rows.values_mut() {
                    if d.device.starts_with("pci.4318.") {
                        row.value = Some(Value::Enumeration("D3".into()));
                    }
                }
                Ok(f)
            };
            read(&mut p, &c, 3);
            p.worker.reader = passive;
        }
        for n in 4..=7 {
            read(&mut p, &c, n);
        }
        assert_eq!(
            ctl.state
                .lock()
                .unwrap()
                .allow(ctl.profile, Source::Nvml, None),
            Ok(())
        );
        assert_eq!(
            vendor.handle(request(&old, 7), &token),
            Err(Fault::Unavailable)
        );
        assert_eq!(vendor.worker.worker.costs["sample.attempts"], 1);
        let Reply::Health(h) = vendor.handle(Request::Health, &token).unwrap() else {
            panic!()
        };
        assert_eq!(h.state, Capability::Unavailable);
        assert_eq!(h.diagnostics["rediscover"], 1);
        // Simulate passage of the separate rediscovery cooldown.
        ctl.state.lock().unwrap().discoveries.remove("nvml");
        assert_eq!(vendor.handle(Request::Recover, &token), Ok(Reply::Ready));
        let Reply::Catalog(new) = vendor.handle(Request::Discover, &token).unwrap() else {
            panic!()
        };
        assert!(new.generation > old.generation);
        let Reply::Batch(b) = vendor.handle(request(&new, 7), &token).unwrap() else {
            panic!()
        };
        assert!(b.gap);
    }
}

#[test]
fn power_snapshot_standard_requires_fresh_display_pair_and_unique_nvidia_target() {
    let profile = Profile::Standard;
    assert_eq!(profile.period(Source::NvmlPower), Some(5 * STEP));
    assert_eq!(profile.period(Source::Nvml), None);
    assert_eq!(Profile::Passive.period(Source::NvmlPower), None);
    let ctl = Controller::new(profile, "boot").unwrap();
    let mut worker = Graphics::new(Source::Power, LEAF.into());
    worker.reader = passive;
    let mut p = ctl.bind(Source::Power, worker, LEAF.into());
    let token = Cancellation::default();
    p.handle(Request::Initialize, &token).unwrap();
    let Reply::Catalog(c) = p.handle(Request::Discover, &token).unwrap() else {
        panic!()
    };
    read(&mut p, &c, 1);
    let allowed = |t| {
        ctl.state
            .lock()
            .unwrap()
            .allow(profile, Source::NvmlPower, Some(&now(t)))
    };
    assert_eq!(allowed(1), Err(Fault::Unavailable));
    read(&mut p, &c, 3);
    assert_eq!(allowed(4), Ok(()));
    assert_eq!(allowed(7), Err(Fault::Unavailable));
    {
        let mut state = ctl.state.lock().unwrap();
        state
            .states
            .insert("pci.4318.0.8.0.0".into(), (Power::D0, true));
    }
    assert_eq!(allowed(4), Err(Fault::Conflict));
    ctl.invalidate().unwrap();
    assert_eq!(allowed(4), Err(Fault::Unavailable));
}
