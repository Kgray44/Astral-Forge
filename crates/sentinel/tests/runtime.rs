use astral_sentinel::{admission::*, hub::Hub, runtime::Runtime, schedule::*, sdk::*, v1::*};
use std::collections::BTreeSet;
fn at(us: u64) -> Stamp {
    Stamp {
        run: "one".into(),
        boot: "a".into(),
        mono_us: us,
        utc_us: 10_000_000 + us,
    }
}
fn host() -> Runtime {
    Runtime::new(
        Hub::new(8, 4 << 20).unwrap(),
        Scheduler::new(4).unwrap(),
        at(0),
    )
    .unwrap()
}
fn budget() -> Budget {
    Budget {
        activities: BTreeSet::from([Activity::Background]),
        duration_us: 5_000_000,
        period_us: 100_000,
        series: 2,
        write_bytes: [0; 2],
        exclusive: vec![],
    }
}
#[test]
fn every_sensitive_activity_fails_closed() {
    use Activity::*;
    for kind in [Etw, LowLevel, HighFrequency, Storage, Profiling, Benchmark] {
        let mut g = Governor::default();
        let mut c = Conditions::default();
        let mut b = budget();
        b.activities.insert(kind);
        b.exclusive.push("bus".into());
        if kind == Storage {
            b.write_bytes = [1024, 1024];
        }
        assert_eq!(g.admit(0, b.clone(), &c), Err(Fault::Denied));
        c.approved.insert(kind);
        if matches!(kind, LowLevel | Benchmark | Profiling | Storage) {
            assert!(g.admit(0, b.clone(), &c).is_err());
        }
        c.fresh_safe_sensors = true;
        c.quiet = true;
        c.ac = true;
        c.visible_stop = true;
        c.watchdog = true;
        c.external_sensor_clear = true;
        c.free = Some([RESERVE + 4096; 2]);
        let lease = g.admit(0, b.clone(), &c).unwrap();
        assert_eq!(g.admit(0, b.clone(), &c), Err(Fault::Conflict));
        assert!(g.revoked(4, &c).is_empty());
        c.approved.clear();
        assert_eq!(g.revoked(5, &c), vec![lease]);
        assert!(g.release(lease));
    }
}
#[test]
fn capacity_and_both_drive_reservations() {
    let mut g = Governor::default();
    let mut b = budget();
    b.activities.insert(Activity::Storage);
    b.write_bytes = [50, 1];
    let mut c = Conditions {
        approved: BTreeSet::from([Activity::Storage]),
        ..Default::default()
    };
    for free in [[RESERVE + 50, RESERVE + 200], [RESERVE + 51, RESERVE + 1]] {
        c.free = Some(free);
        assert_eq!(g.admit(0, b.clone(), &c), Err(Fault::Exhausted));
    }
    c.free = Some([RESERVE + 100; 2]);
    let lease = g.admit(0, b.clone(), &c).unwrap();
    assert_eq!(g.admit(0, b, &c), Err(Fault::Exhausted));
    assert_eq!(g.revoked(5_000_000, &c), vec![lease]);
    c.free = None;
    assert_eq!(g.revoked(2, &c), vec![lease]);
    assert!(g.release(lease));
    let mut high = budget();
    high.period_us = 1;
    assert_eq!(g.admit(0, high.clone(), &c), Err(Fault::Denied));
    high.activities.insert(Activity::HighFrequency);
    c.approved.insert(Activity::HighFrequency);
    assert_eq!(g.admit(0, high, &c), Err(Fault::Exhausted));
}
#[test]
fn synthetic_thousands_bounded_and_cancellable() {
    let mut h = Hub::new(2, 12 << 20).unwrap();
    let mut p = Session::new(Synthetic::new(4096).unwrap());
    let token = Cancellation::default();
    p.handle(Request::Initialize, &token).unwrap();
    let Reply::Catalog(c) = p.handle(Request::Discover, &token).unwrap() else {
        panic!()
    };
    let ids: Vec<_> = c.metrics.iter().map(|m| m.id.clone()).collect();
    h.register(c.clone()).unwrap();
    for i in 0..3 {
        let Reply::Batch(b) = p
            .handle(
                Request::Sample {
                    ids: ids.clone(),
                    stamp: at(i * 1_000_000),
                },
                &token,
            )
            .unwrap()
        else {
            panic!()
        };
        assert_eq!(b.samples.len(), 4096);
        h.ingest(b).unwrap();
    }
    let page = h.subscribe(0, 10).unwrap();
    assert_eq!((page.lost, page.batches.len()), (1, 2));
    assert_eq!(
        h.live(&c.provider, &at(2_000_000)).unwrap().samples.len(),
        4096
    );
    assert!(h.retained().1 <= 12 << 20);
    token.cancel();
    assert_eq!(p.handle(Request::Discover, &token), Err(Fault::Cancelled));
    assert_eq!(p.handle(Request::Shutdown, &token), Ok(Reply::Stopped));
    assert!(p.source_mut().stopped);
}
struct Slower;
impl Adaptive for Slower {
    fn period(&self, _: &str, _: &str, _: u64, _: u64) -> u64 {
        500_000
    }
}
#[test]
fn bounded_queue_and_adaptive_clock() {
    let mut h = Hub::new(1, 65536).unwrap();
    let mut c = Synthetic::new(2).unwrap().catalog;
    h.register(c.clone()).unwrap();
    c.provider = "another".into();
    h.register(c).unwrap();
    let mut s = Scheduler::new(1).unwrap();
    let t = Cancellation::default();
    s.configure(&h, "synthetic", "test.0", 100_000).unwrap();
    assert_eq!(s.periods_us("synthetic"), Some([100_000; 2]));
    assert_eq!(s.periods_us("another"), None);
    s.tick(at(0), &t, Some(&Slower)).unwrap();
    assert_eq!(s.periods_us("synthetic"), Some([500_000; 2]));
    assert!(s.pop().is_some());
    s.tick(at(100_000), &t, None).unwrap();
    assert!(s.pop().is_none());
    s.tick(at(1_500_000), &t, None).unwrap();
    assert_eq!(s.skipped, 2);
    s.configure(&h, "another", "test.0", 500_000).unwrap();
    s.tick(at(2_000_000), &t, None).unwrap();
    assert!(s.dropped > 0);
    assert!(s.pop().unwrap().gap);
    assert!(s.pop().is_none());
    assert_eq!(s.tick(at(0), &t, None), Err(Fault::Invalid));
    t.cancel();
    assert_eq!(s.tick(at(3_000_000), &t, None), Err(Fault::Cancelled));
}
#[test]
fn independent_rates_and_expiry() {
    let mut rt = host();
    let mut clock = ManualClock(at(0));
    let t = Cancellation::default();
    let c = Conditions::default();
    let p = "synthetic";
    rt.connect(
        p,
        Session::new(Synthetic::new(2).unwrap()),
        budget(),
        &c,
        &t,
    )
    .unwrap();
    assert_eq!(rt.configure(p, "test.0", 50_000), Err(Fault::Denied));
    rt.configure(p, "test.0", 100_000).unwrap();
    rt.configure(p, "test.1", 300_000).unwrap();
    assert_eq!(rt.scheduler().periods_us(p), Some([100_000, 300_000]));
    for n in [2, 1, 1, 2] {
        let result = rt.tick(clock.now().unwrap(), &c, &t, None).unwrap();
        let cursor = result[0].1.unwrap();
        assert_eq!(rt.hub().evidence(cursor).unwrap().1.samples.len(), n);
        clock.advance(100_000).unwrap();
    }
    assert_eq!(rt.advance(at(5_000_000), &c).unwrap(), vec![p]);
    assert_eq!(
        rt.hub().health(p).unwrap().last_fault,
        Some(Fault::Disconnected)
    );
    assert!(rt.shutdown().is_empty());
}
#[test]
fn access_failure_is_local_and_recovery_invalidates_catalog() {
    let mut rt = host();
    let t = Cancellation::default();
    let c = Conditions::default();
    for p in ["broken", "healthy"] {
        let mut source = Synthetic::new(1).unwrap();
        source.catalog.provider = p.into();
        if p == "broken" {
            source.fail_next = Some(Fault::Denied)
        }
        rt.connect(p, Session::new(source), budget(), &c, &t)
            .unwrap();
        rt.configure(p, "test.0", 200_000).unwrap();
    }
    let outcomes = rt.tick(at(0), &c, &t, None).unwrap();
    assert_eq!(outcomes[0].1, Err(Fault::Denied));
    assert!(outcomes[1].1.is_ok());
    assert_eq!(rt.hub().health("broken").unwrap().state, Capability::Denied);
    rt.manage("broken", Request::Recover, &t).unwrap();
    assert_eq!(rt.hub().discover("broken").unwrap().generation, 2);
    rt.configure("broken", "test.0", 200_000).unwrap();
    assert!(rt
        .tick(at(200_000), &c, &t, None)
        .unwrap()
        .iter()
        .all(|(_, r)| r.is_ok()));
    rt.disconnect("broken").unwrap();
    let mut source = Synthetic::new(1).unwrap();
    source.catalog.provider = "broken".into();
    rt.connect("broken", Session::new(source), budget(), &c, &t)
        .unwrap();
    assert_eq!(rt.hub().discover("broken").unwrap().generation, 3);
    t.cancel();
    assert_eq!(rt.tick(at(300_000), &c, &t, None), Err(Fault::Cancelled));
    assert!(rt.shutdown().is_empty());
}
#[test]
fn event_and_stream_subscriptions_disappear_and_recover() {
    let mut p = Session::new(Synthetic::new(1).unwrap());
    let t = Cancellation::default();
    let ids = vec!["test.0".to_owned()];
    p.handle(Request::Initialize, &t).unwrap();
    for mode in [Mode::Event, Mode::Stream] {
        p.handle(
            Request::Subscribe {
                ids: ids.clone(),
                mode,
            },
            &t,
        )
        .unwrap();
        p.source_mut().idle = true;
        assert_eq!(
            p.handle(Request::Next { stamp: at(10) }, &t),
            Ok(Reply::Idle)
        );
        p.source_mut().idle = false;
        assert!(matches!(
            p.handle(Request::Next { stamp: at(20) }, &t),
            Ok(Reply::Batch(_))
        ));
        p.handle(Request::Unsubscribe, &t).unwrap();
        assert!(p.handle(Request::Next { stamp: at(21) }, &t).is_err());
    }
    for (state, q) in [
        (Capability::Unsupported, Quality::Unsupported),
        (Capability::Gone, Quality::Gone),
        (Capability::Available, Quality::Good),
    ] {
        p.source_mut().catalog.metrics[0].state = state;
        p.handle(Request::Discover, &t).unwrap();
        let Reply::Batch(b) = p
            .handle(
                Request::Sample {
                    ids: ids.clone(),
                    stamp: at(22),
                },
                &t,
            )
            .unwrap()
        else {
            panic!()
        };
        assert_eq!(b.samples[0].quality, q);
        assert_eq!(b.samples[0].value.is_some(), state == Capability::Available);
    }
}
