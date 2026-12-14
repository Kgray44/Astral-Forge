use astral_qualification::{budget, exercise, fixture, host, stamp, MODES};
use astral_sentinel::{
    admission::{Activity::*, Conditions, Governor, RESERVE},
    hub::Hub,
    schedule::Scheduler,
    sdk::Session,
    v1::*,
    worker::Worker,
};
use std::{path::Path, time::Duration};

#[test]
fn deterministic_dual_provider_fanout() {
    let token = Cancellation::default();
    for (name, _, _) in MODES {
        let row = exercise(name, &token).unwrap();
        assert_eq!(row, exercise(name, &token).unwrap());
        assert_eq!(row["dropped_series"], 0);
        assert_eq!(row["missed_periods"], 0);
        assert_eq!(row["batches"], row["delivered"]);
        assert!(row["peak_retained_bytes"].as_u64().unwrap() <= 2 << 20);
    }
    token.cancel();
    assert_eq!(exercise("standard", &token), Err(Fault::Cancelled));
}

#[test]
fn high_cardinality_and_dynamic_task_generation() {
    let mut source = fixture("catalog", 1501).unwrap();
    let mut hub = Hub::new(2, 4 << 20).unwrap();
    let token = Cancellation::default();
    let mut anchors = std::collections::BTreeSet::new();
    for epoch in 1..=3 {
        let c = &mut source.catalog;
        c.generation = epoch;
        let mut task = c.devices[0].clone();
        task.kind = DeviceKind::Process;
        task.local_id = "task".into();
        task.anchor = Anchor::Task {
            boot: "fixture".into(),
            id: 42,
            creation_ticks: epoch.to_string(),
        };
        assert!(anchors.insert(task.canonical().unwrap()));
        c.devices.truncate(1);
        c.devices.push(task);
        c.metrics[1500].device = "task".into();
        hub.register(c.clone()).unwrap();
        assert_eq!(hub.live("catalog", &stamp(epoch)), Err(Fault::Unavailable));
        let mut provider = Session::new(fixture("catalog", 1501).unwrap());
        provider.handle(Request::Initialize, &token).unwrap();
        let ids = c.metrics.iter().map(|m| m.id.clone()).collect();
        let Reply::Batch(mut b) = provider
            .handle(
                Request::Sample {
                    ids,
                    stamp: stamp(epoch),
                },
                &token,
            )
            .unwrap()
        else {
            panic!()
        };
        if epoch > 1 {
            assert_eq!(hub.ingest(b.clone()), Err(Fault::Incompatible));
        }
        b.generation = epoch;
        hub.ingest(b).unwrap();
        assert_eq!(
            hub.live("catalog", &stamp(epoch)).unwrap().samples.len(),
            1501
        );
        assert_eq!(
            provider.handle(Request::Shutdown, &token),
            Ok(Reply::Stopped)
        );
    }
    assert_eq!(hub.subscribe(0, 2).unwrap().lost, 1);
    assert_eq!(hub.evidence(2).unwrap().0.generation, 2);
}

#[test]
fn missing_dependency_denial_and_recovery_do_not_poison_peer() {
    let t = Cancellation::default();
    let env = Conditions::default();
    for f in [
        Fault::Denied,
        Fault::Dependency,
        Fault::Disconnected,
        Fault::Unsupported,
        Fault::Failed,
    ] {
        let mut rt = host().unwrap();
        let mut s = fixture("a", 1).unwrap();
        s.fail_next = Some(f);
        for p in [s, fixture("b", 1).unwrap()] {
            let name = p.catalog.provider.clone();
            rt.connect(&name, Session::new(p), budget(Background), &env, &t)
                .unwrap();
            rt.configure(&name, "test.0", 1_000_000).unwrap();
        }
        let out = rt.tick(stamp(0), &env, &t, None).unwrap();
        assert_eq!(out[0].1, Err(f));
        assert_eq!(rt.hub().health("a").unwrap().last_fault, Some(f));
        assert!(rt.hub().live("b", &stamp(0)).is_ok());
        assert_eq!(rt.manage("a", Request::Recover, &t), Ok(Reply::Ready));
        rt.configure("a", "test.0", 1_000_000).unwrap();
        let rows = rt.tick(stamp(1_000_000), &env, &t, None).unwrap();
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|r| r.1.is_ok()));
        let b = rt.hub().live("a", &stamp(1_000_000)).unwrap();
        assert!(b.gap && b.generation > 1);
        assert!(rt.shutdown().is_empty());
    }
}

#[test]
fn malformed_samples_stale_and_clock_steps() {
    let t = Cancellation::default();
    let mut s = Session::new(fixture("test", 1).unwrap());
    s.handle(Request::Initialize, &t).unwrap();
    let Reply::Catalog(c) = s.handle(Request::Discover, &t).unwrap() else {
        panic!()
    };
    let mut hub = Hub::new(8, 1 << 20).unwrap();
    hub.register(c.clone()).unwrap();
    let Reply::Batch(mut b) = s
        .handle(
            Request::Sample {
                stamp: stamp(4_000_000),
                ids: vec!["test.0".into()],
            },
            &t,
        )
        .unwrap()
    else {
        panic!()
    };
    let saved = b.clone();
    for i in 0..6 {
        let mut corrupt = saved.clone();
        let x = &mut corrupt.samples[0];
        match i {
            0 => x.age_us = 4_000_001,
            1 => x.uncertainty = Some(-1.),
            2 => x.quality = Quality::Denied,
            3 => x.value = Some(Value::Gauge(f64::NAN)),
            4 => x.value = Some(Value::Boolean(true)),
            _ => corrupt.samples.push(saved.samples[0].clone()),
        }
        assert_eq!(hub.ingest(corrupt), Err(Fault::Invalid));
    }
    let mut tiny = Hub::new(1, 1).unwrap();
    tiny.register(c.clone()).unwrap();
    assert_eq!(tiny.ingest(saved.clone()), Err(Fault::Exhausted));
    assert_eq!(tiny.retained(), (0, 0));
    b.samples[0].age_us = c.metrics[0].cadence.stale_us;
    hub.ingest(b.clone()).unwrap();
    let s = &hub.evidence(1).unwrap().1.samples[0];
    assert_eq!((s.quality, &s.value), (Quality::Stale, &None));
    b = saved;
    b.sequence += 1;
    b.gap = false;
    b.stamp = stamp(5_000_000);
    b.stamp.utc_us -= 2_000_000;
    hub.ingest(b.clone()).unwrap();
    assert!(hub.evidence(2).unwrap().1.gap);
    b.stamp = stamp(4_000_000);
    b.sequence += 1;
    assert_eq!(hub.ingest(b), Err(Fault::Invalid));
    assert_eq!(hub.retained().0, 2);
}

#[test]
fn hot_unplug_replug_and_unknown_anchor() {
    let mut session = Session::new(fixture("sensor", 1).unwrap());
    let token = Cancellation::default();
    session.handle(Request::Initialize, &token).unwrap();
    let mut hub = Hub::new(4, 1 << 20).unwrap();
    for (i, (cap, q)) in [
        (Capability::Available, Quality::Good),
        (Capability::Gone, Quality::Gone),
        (Capability::Denied, Quality::Denied),
        (Capability::Unsupported, Quality::Unsupported),
        (Capability::Available, Quality::Good),
    ]
    .into_iter()
    .enumerate()
    {
        session.source_mut().catalog.metrics[0].state = cap;
        let Reply::Catalog(c) = session.handle(Request::Discover, &token).unwrap() else {
            panic!()
        };
        assert_eq!(c.generation, i as u64 + 1);
        hub.register(c.clone()).unwrap();
        let mut invalid = c;
        invalid.devices[0].anchor = Anchor::Persistent("".into());
        assert_eq!(hub.register(invalid), Err(Fault::Invalid));
        let Reply::Batch(b) = session
            .handle(
                Request::Sample {
                    ids: vec!["test.0".into()],
                    stamp: stamp(i as u64),
                },
                &token,
            )
            .unwrap()
        else {
            panic!()
        };
        let cursor = hub.ingest(b).unwrap();
        let batch = hub.evidence(cursor).unwrap().1;
        assert!(batch.gap);
        assert_eq!(batch.samples[0].quality, q);
        assert_eq!(batch.samples[0].value.is_some(), q == Quality::Good);
    }
}

#[test]
fn events_and_slow_consumer_account_for_loss() {
    let token = Cancellation::default();
    let mut src = fixture("events", 1).unwrap();
    src.catalog.metrics[0].kind = Kind::Event;
    let mut s = Session::new(src);
    s.handle(Request::Initialize, &token).unwrap();
    let Reply::Catalog(c) = s.handle(Request::Discover, &token).unwrap() else {
        panic!()
    };
    let mut hub = Hub::new(8, 1 << 20).unwrap();
    hub.register(c).unwrap();
    s.handle(
        Request::Subscribe {
            ids: vec!["test.0".into()],
            mode: Mode::Event,
        },
        &token,
    )
    .unwrap();
    for n in 1..=128 {
        let Reply::Batch(b) = s.handle(Request::Next { stamp: stamp(n) }, &token).unwrap() else {
            panic!()
        };
        hub.ingest(b).unwrap();
    }
    let events = hub
        .correlate(&Window {
            after: 0,
            limit: 8,
            provider: None,
            run: "t8".into(),
            from_us: 122,
            through_us: 126,
        })
        .unwrap();
    assert_eq!((events.lost, events.batches.len()), (120, 5));
    assert_eq!(s.handle(Request::Unsubscribe, &token), Ok(Reply::Ready));
    assert_eq!(s.handle(Request::Shutdown, &token), Ok(Reply::Stopped));
    assert!(s.source_mut().stopped);
}

#[test]
fn queue_saturation_cancellation_and_skipped_ticks() {
    let mut hub = Hub::new(2, 1 << 20).unwrap();
    let mut scheduler = Scheduler::new(1).unwrap();
    for name in ["a", "b"] {
        hub.register(fixture(name, 1).unwrap().catalog).unwrap();
        scheduler
            .configure(&hub, name, "test.0", 1_000_000)
            .unwrap();
    }
    let t = Cancellation::default();
    scheduler.tick(stamp(0), &t, None).unwrap();
    scheduler.tick(stamp(4_000_000), &t, None).unwrap();
    assert_eq!((scheduler.skipped, scheduler.dropped), (6, 3));
    assert!(scheduler.pop().unwrap().gap);
    scheduler.tick(stamp(5_000_000), &t, None).unwrap();
    t.cancel();
    assert_eq!(
        scheduler.tick(stamp(6_000_000), &t, None),
        Err(Fault::Cancelled)
    );
    assert!(scheduler.pop().is_none());
}

fn approved() -> Conditions {
    Conditions {
        approved: [Benchmark, LowLevel, Storage, Etw].into(),
        ac: true,
        fresh_safe_sensors: true,
        quiet: true,
        watchdog: true,
        visible_stop: true,
        external_sensor_clear: true,
        free: Some([RESERVE + 1024; 2]),
    }
}

#[test]
fn independent_safety_signals_and_exclusive_ownership() {
    let ok = approved();
    let mut g = Governor::default();
    let lease = g.admit(0, budget(Benchmark), &ok).unwrap();
    for i in 0..6 {
        let mut env = approved();
        match i {
            0 => env.fresh_safe_sensors = false,
            1 => env.ac = false,
            2 => env.quiet = false,
            3 => env.watchdog = false,
            4 => env.visible_stop = false,
            _ => env.approved.clear(),
        }
        assert_eq!(g.revoked(1, &env), vec![lease]);
        assert_eq!(
            Governor::default().admit(1, budget(Benchmark), &env),
            Err(Fault::Denied)
        );
    }
    assert_eq!(g.admit(1, budget(Background), &ok), Err(Fault::Conflict));
    assert_eq!(g.revoked(10_000_000, &ok), vec![lease]);
    assert!(g.release(lease));
    for activity in [LowLevel, Etw] {
        let mut b = budget(activity);
        b.exclusive.push("owner".into());
        let l = g.admit(2, b.clone(), &ok).unwrap();
        b.exclusive[0] = "other".into();
        assert_eq!(g.admit(2, b, &ok), Err(Fault::Conflict));
        if activity == LowLevel {
            assert_eq!(
                g.revoked(
                    2,
                    &Conditions {
                        external_sensor_clear: false,
                        ..approved()
                    }
                ),
                vec![l]
            );
        }
        assert!(g.release(l));
    }
}

#[test]
fn both_reserves_fail_closed_including_outstanding_allocations() {
    for drive in 0..2 {
        let mut g = Governor::default();
        let mut b = budget(Storage);
        b.write_bytes[drive] = 512;
        assert_eq!(
            g.admit(
                0,
                b.clone(),
                &Conditions {
                    free: None,
                    ..approved()
                }
            ),
            Err(Fault::Unavailable)
        );
        let l = g.admit(1, b.clone(), &approved()).unwrap();
        assert_eq!(g.admit(2, b, &approved()), Err(Fault::Exhausted));
        let mut free = [RESERVE + 1024; 2];
        free[drive] = RESERVE + 512;
        assert_eq!(
            g.revoked(
                3,
                &Conditions {
                    free: Some(free),
                    ..approved()
                }
            ),
            vec![l]
        );
    }
}

#[test]
fn supervisor_reaps_on_crash_timeout_and_cancel() {
    let exe = Path::new(env!("CARGO_BIN_EXE_fault_leaf"));
    for action in [
        Request::Discover,
        Request::Health,
        Request::Shutdown,
        Request::Initialize,
    ] {
        let mut w = Worker::start(exe, Duration::from_millis(1200)).unwrap();
        let t = Cancellation::default();
        assert_eq!(w.handle(Request::Initialize, &t), Ok(Reply::Ready));
        let expected = match action {
            Request::Discover => Err(Fault::Disconnected),
            Request::Health => Err(Fault::Timeout),
            Request::Shutdown => Ok(Reply::Stopped),
            _ => {
                t.cancel();
                Err(Fault::Cancelled)
            }
        };
        assert_eq!(w.handle(action, &t), expected);
        assert!(!w.running());
    }
    let mut rt = host().unwrap();
    let t = Cancellation::default();
    rt.connect(
        "peer",
        Session::new(fixture("peer", 1).unwrap()),
        budget(Background),
        &Conditions::default(),
        &t,
    )
    .unwrap();
    t.cancel();
    assert_eq!(
        rt.tick(stamp(0), &Conditions::default(), &t, None),
        Err(Fault::Cancelled)
    );
    assert_eq!(
        rt.hub().health("peer").unwrap().last_fault,
        Some(Fault::Disconnected)
    );
}
