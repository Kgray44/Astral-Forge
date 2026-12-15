use astral_echo::{runtime::*, store::*, v1::*};
use astral_sentinel::{
    admission::{Budget, Conditions},
    hub::Hub,
    runtime::Runtime,
    schedule::{Adaptive, Scheduler},
    sdk::{Session, Synthetic, Tape},
};
use std::time::Duration;

#[test]
fn sampling_consumes_t0_commits_and_respects_lease() {
    let source = Synthetic::new(2).unwrap();
    let cat = source.catalog.clone();
    let at = |us| Stamp {
        boot: "test".into(),
        run: "run".into(),
        mono_us: us,
        utc_us: us,
    };
    let mut host = Runtime::new(
        Hub::new(32, MAX_FRAME).unwrap(),
        Scheduler::new(8).unwrap(),
        at(0),
    )
    .unwrap();
    let env = Conditions {
        free: Some([64 << 30; 2]),
        ..Default::default()
    };
    let budget = Budget::observation(&cat, 500_000, 2, 20 * SECOND);
    let token = Cancellation::default();
    host.connect(&cat.provider, Session::new(source), budget, &env, &token)
        .unwrap();
    let mut policy = Sampling::default();
    for d in &cat.metrics {
        host.configure(&cat.provider, &d.id, SECOND).unwrap();
        policy
            .configure(
                &cat,
                &d.id,
                SECOND,
                500_000,
                Duration::from_micros(10),
                d.id == "test.1",
            )
            .unwrap();
    }
    let period = |p: &Sampling| p.period("synthetic", "test.0", SECOND, 0);
    assert_eq!(period(&policy), 2 * SECOND);
    policy.context.active = true;
    assert_eq!(period(&policy), SECOND);
    assert_eq!(policy.period("synthetic", "test.1", SECOND, 0), 500_000);
    let mut db = Store::memory(Policy::default()).unwrap();
    let mut q = Inbox::new(4, MAX_FRAME).unwrap();
    for (us, expected) in [(0, 2), (500_000, 1), (SECOND, 2)] {
        let dispatch = db
            .time_provider(|| host.tick(at(us), &env, &token, Some(&policy)))
            .unwrap();
        assert_eq!(dispatch.len(), 1);
        let cursor = dispatch[0].1.unwrap();
        assert_eq!(
            host.hub().evidence(cursor).unwrap().1.samples.len(),
            expected
        );
        q.capture(host.hub(), cursor, Tier::Raw).unwrap();
    }
    q.close(&mut db, &token).unwrap();
    let page = db
        .history(
            1,
            &Window {
                run: "run".into(),
                from_us: 0,
                through_us: SECOND,
                provider: None,
                after: 0,
                limit: 5,
            },
            &token,
        )
        .unwrap();
    db.time_delivery(|| serde_json::to_vec(&page)).unwrap();
    let costs = db.costs().unwrap();
    assert_eq!(
        (
            costs.committed,
            costs.provider.calls,
            costs.frontend.calls,
            costs.queries.calls
        ),
        (5, 3, 1, 1)
    );
    policy.context.diagnostic = true;
    assert_eq!(period(&policy), 500_000);
    policy.context.thermal_pressure = true;
    assert_eq!(period(&policy), 4 * SECOND);
    policy.context = Context {
        resource_pressure: true,
        ..Default::default()
    };
    assert_eq!(period(&policy), 4 * SECOND);
    policy.context = Context {
        mode: OperatingMode::Saver,
        ..Default::default()
    };
    assert_eq!(period(&policy), 4 * SECOND);
    policy.context = Context {
        mode: OperatingMode::Detail,
        ..Default::default()
    };
    policy
        .configure(&cat, "test.0", SECOND, SECOND, Duration::ZERO, false)
        .unwrap();
    assert_eq!(period(&policy), SECOND);
    policy
        .configure(
            &cat,
            "test.0",
            SECOND,
            SECOND,
            Duration::from_millis(60),
            false,
        )
        .unwrap();
    assert_eq!(period(&policy), 3 * SECOND);
    token.cancel();
    assert_eq!(
        host.tick(at(2 * SECOND), &env, &token, None),
        Err(Fault::Cancelled)
    );
    assert!(host.shutdown().is_empty());
}

#[test]
fn real_sanitized_recording_uses_t0_replay_and_echo_storage() {
    let tape = Tape::decode(include_bytes!(
        "../../sentinel/tests/fixtures/psapi-process-count.json"
    ))
    .unwrap();
    let stop = Cancellation::default();
    let mut hub = Hub::new(32, MAX_FRAME).unwrap();
    let n = tape.replay(&mut hub, &stop).unwrap();
    let mut db = Store::memory(Policy::default()).unwrap();
    for cursor in 1..=n as u64 {
        let (c, b) = hub.evidence(cursor).unwrap();
        db.record("sanitized-process-count", c, b).unwrap();
    }
    db.finish("sanitized-process-count").unwrap();
    let w = Window {
        run: "fixture".into(),
        from_us: 0,
        through_us: MAX_SAFE_INTEGER,
        provider: None,
        after: 0,
        limit: 2,
    };
    let t = db
        .track(1, "ProcessCount", &w, Default::default(), &stop)
        .unwrap();
    assert_eq!(t.source().descriptor.verification, Verification::Recorded);
    assert_eq!(t.points().len(), n);
    for (i, p) in t.points().iter().enumerate() {
        assert_eq!(p.sample, hub.evidence(i as u64 + 1).unwrap().1.samples[0]);
    }
    // The dashboard must exclude the benchmark copy of the same tape.
    let (c, first) = hub.evidence(1).unwrap();
    let end = hub.evidence(n as u64).unwrap().1.stamp.utc_us;
    for cursor in 1..=n as u64 {
        let b = hub.evidence(cursor).unwrap().1;
        db.append(c, std::slice::from_ref(b), Tier::Raw, &stop)
            .unwrap();
    }
    let page = db
        .series_utc(&c.provider, "ProcessCount", first.stamp.utc_us, end, &stop)
        .unwrap();
    assert!(!page.truncated);
    assert_eq!(page.epochs.len(), 1);
    assert_eq!(page.epochs[0].batches.len(), n);
    for (i, b) in page.epochs[0].batches.iter().enumerate() {
        assert_eq!(b, hub.evidence(i as u64 + 1).unwrap().1);
    }
}

#[test]
fn provider_disappearance_is_not_a_zero_or_a_sample_outage() {
    use astral_echo::diagnostic::availability;
    let mut hub = Hub::new(8, MAX_FRAME).unwrap();
    let mut c = Synthetic::new(1).unwrap().catalog;
    let now = Stamp {
        boot: "boot".into(),
        run: "run".into(),
        mono_us: SECOND,
        utc_us: DAY,
    };
    hub.register(c.clone()).unwrap();
    let inspect = |h: &Hub, at: &Stamp| availability(h, "synthetic", "test.0", at).unwrap();
    assert_eq!(inspect(&hub, &now).quality, Some(Quality::Missing));
    let batch = |generation| Batch {
        provider: "synthetic".into(),
        provider_version: c.provider_version.clone(),
        generation,
        sequence: 1,
        stamp: now.clone(),
        gap: true,
        samples: vec![astral_sentinel::sdk::reading("test.0", Value::Gauge(20.))],
    };
    hub.ingest(batch(1)).unwrap();
    let later = Stamp {
        mono_us: 6 * SECOND,
        utc_us: DAY + 5 * SECOND,
        ..now.clone()
    };
    assert_eq!(inspect(&hub, &later).quality, Some(Quality::Stale));
    for (state, fault) in [
        (Capability::Gone, Fault::Disconnected),
        (Capability::Denied, Fault::Denied),
        (Capability::Failed, Fault::Failed),
    ] {
        hub.update_health(
            "synthetic",
            Health {
                state,
                last_fault: Some(fault),
                diagnostics: Default::default(),
            },
        )
        .unwrap();
        let observed = inspect(&hub, &now);
        assert_eq!(
            (observed.state, observed.fault, observed.quality),
            (state, Some(fault), None)
        );
    }
    c.generation += 1;
    hub.register(c.clone()).unwrap();
    assert_eq!(inspect(&hub, &now).quality, Some(Quality::Missing));
    hub.ingest(batch(2)).unwrap();
    assert_eq!(inspect(&hub, &now).quality, Some(Quality::Good));
}
