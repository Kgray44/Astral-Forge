use astral_sentinel::{
    hub::Hub,
    sdk::{reading, Synthetic},
    v1::*,
    validate::counter_delta,
};
use std::collections::{BTreeMap, BTreeSet};

fn clock(t: u64) -> Stamp {
    Stamp {
        boot: "b1".into(),
        run: "r1".into(),
        mono_us: t,
        utc_us: 1_000_000_000 + t,
    }
}
fn batch(c: &Catalog, seq: u64, time: u64, value: f64) -> Batch {
    Batch {
        provider: c.provider.clone(),
        provider_version: c.provider_version.clone(),
        generation: c.generation,
        sequence: seq,
        stamp: clock(time),
        gap: false,
        samples: vec![reading(&c.metrics[0].id, Value::Gauge(value))],
    }
}

#[test]
fn canonical_device_scopes_reenumeration_and_task_reuse() {
    use DeviceKind::*;
    let mut d = Synthetic::new(1).unwrap().catalog.devices.remove(0);
    let mut seen = BTreeSet::new();
    for kind in [
        System,
        CpuPackage,
        Core,
        LogicalProcessor,
        Gpu,
        Npu,
        Memory,
        Storage,
        Volume,
        Network,
        Display,
        Battery,
        Cooling,
        Sensor,
    ] {
        d.kind = kind;
        d.anchor = Anchor::Persistent("same-token".into());
        let key = d.canonical().unwrap();
        assert!(seen.insert(key.clone()));
        d.local_id.push('x');
        d.label.push('y');
        assert_eq!(d.canonical().unwrap(), key);
        for boot in ["a", "b"] {
            d.anchor = Anchor::Boot {
                boot: boot.into(),
                key: "port".into(),
            };
            assert!(seen.insert(d.canonical().unwrap()))
        }
    }
    for kind in [Process, Thread] {
        d.kind = kind;
        d.anchor = Anchor::Persistent("PID".into());
        assert!(d.canonical().is_err());
        for (boot, ticks) in [("a", "1"), ("a", "2"), ("b", "2")] {
            d.anchor = Anchor::Task {
                boot: boot.into(),
                id: 205,
                creation_ticks: ticks.into(),
            };
            assert!(seen.insert(d.canonical().unwrap()))
        }
    }
}
#[test]
fn counter_reset_wrap_and_gaps() {
    let k = Kind::Cumulative {
        bits: 8,
        wraps: true,
    };
    assert_eq!(
        counter_delta(&k, 255, 0, Quality::Good, false),
        Err(Quality::Reset)
    );
    assert_eq!(counter_delta(&k, 253, 5, Quality::Wrapped, false), Ok(8));
    assert_eq!(
        counter_delta(&k, 1, 2, Quality::Wrapped, false),
        Err(Quality::Invalid)
    );
    assert_eq!(
        counter_delta(&k, 3, 9, Quality::Good, true),
        Err(Quality::Reset)
    );
    for bits in 1..=64 {
        let k = Kind::Cumulative { bits, wraps: true };
        let max = u64::MAX >> (64 - bits);
        assert_eq!(counter_delta(&k, max, 0, Quality::Wrapped, false), Ok(1));
        assert_eq!(counter_delta(&k, 0, max, Quality::Good, false), Ok(max));
    }
}
#[test]
fn kinds_and_malformed_values() {
    let mut c = Synthetic::new(1).unwrap().catalog;
    let mut b = batch(&c, 1, 5, 0.);
    for (k, v, invalid) in [
        (Kind::Gauge, Value::Gauge(-7.), Value::Gauge(f64::INFINITY)),
        (Kind::Boolean, Value::Boolean(false), Value::Gauge(1.)),
        (
            Kind::Enumeration,
            Value::Enumeration("idle".into()),
            Value::Enumeration("".into()),
        ),
        (
            Kind::Delta,
            Value::Count("3".into()),
            Value::Count("-1".into()),
        ),
        (
            Kind::Cumulative {
                bits: 8,
                wraps: false,
            },
            Value::Count("255".into()),
            Value::Count("256".into()),
        ),
        (
            Kind::Histogram,
            Value::Histogram {
                bounds: vec![5.],
                counts: vec!["1".into(), "0".into()],
            },
            Value::Histogram {
                bounds: vec![5., 2.],
                counts: vec!["1".into(); 3],
            },
        ),
        (
            Kind::Event,
            Value::Event(BTreeMap::from([("code".into(), "reset".into())])),
            Value::Event(BTreeMap::new()),
        ),
    ] {
        c.metrics[0].kind = k;
        let index = c.validate().unwrap();
        b.samples[0].value = Some(v);
        b.samples[0].interval_us = 1;
        index.check(&c, &b).unwrap();
        let json = serde_json::to_vec(&Envelope::new(&b)).unwrap();
        assert_eq!(
            serde_json::from_slice::<Envelope<Batch>>(&json)
                .unwrap()
                .open(),
            Ok(b.clone())
        );
        b.samples[0].value = Some(invalid);
        assert_eq!(index.check(&c, &b), Err(Fault::Invalid));
    }
    for q in [
        Quality::Unsupported,
        Quality::Unavailable,
        Quality::Denied,
        Quality::Gone,
        Quality::Reset,
        Quality::Missing,
        Quality::Stale,
        Quality::Invalid,
        Quality::Failed,
    ] {
        let index = c.validate().unwrap();
        b.samples[0].expire(q);
        index.check(&c, &b).unwrap();
        b.samples[0].value = Some(Value::Gauge(0.));
        assert_eq!(index.check(&c, &b), Err(Fault::Invalid));
    }
}
#[test]
fn hotplug_generations_and_atomic_rejection() {
    let mut hub = Hub::new(8, 2 << 20).unwrap();
    let mut c = Synthetic::new(1).unwrap().catalog;
    let old = batch(&c, 1, 1, 33.);
    hub.register(c.clone()).unwrap();
    let mut invalid = old.clone();
    invalid.samples.push(old.samples[0].clone());
    assert_eq!(hub.ingest(invalid), Err(Fault::Invalid));
    assert_eq!(hub.ingest(old.clone()), Ok(1));
    c.devices[0].state = Capability::Gone;
    assert_eq!(hub.register(c.clone()), Err(Fault::Conflict));
    c.generation += 1;
    hub.register(c.clone()).unwrap();
    assert!(hub.live(&c.provider, &clock(2)).is_err());
    assert_eq!(hub.ingest(old.clone()), Err(Fault::Incompatible));
    let mut gone = batch(&c, 1, 2, 50.);
    assert_eq!(hub.ingest(gone.clone()), Err(Fault::Invalid));
    gone.samples[0].expire(Quality::Gone);
    hub.ingest(gone).unwrap();
    c.devices[0].state = Capability::Available;
    c.generation += 1;
    hub.register(c.clone()).unwrap();
    hub.ingest(batch(&c, 1, 3, 51.)).unwrap();
    assert_eq!(hub.catalog_for(&old).unwrap().generation, 1);
    assert_eq!(
        hub.evidence(2).unwrap().0.devices[0].state,
        Capability::Gone
    );
    assert!(hub.evidence(3).unwrap().1.gap);
}
#[test]
fn deterministic_preferences_fallback_and_non_equivalent_sensors() {
    let mut h = Hub::new(20, 2 << 20).unwrap();
    for (p, value) in [
        ("a", 5.),
        ("b", 7.),
        ("other", 2.),
        ("different", 4.),
        ("driver", 2.),
    ] {
        let mut c = Synthetic::new(1).unwrap().catalog;
        c.provider = p.into();
        c.metrics[0].id = p.into();
        c.metrics[0].class = Class::Physical;
        if p == "other" {
            c.devices[0].anchor = Anchor::Persistent("other".into());
        }
        if p == "different" {
            c.metrics[0].semantics = "another-location".into();
        }
        if p == "driver" {
            c.metrics[0].class = Class::DriverReport;
        }
        h.register(c.clone()).unwrap();
        h.ingest(batch(&c, 1, 20, value)).unwrap();
    }
    assert_eq!(h.devices().len(), 2);
    let picked = h
        .select(("a", "a"), &clock(20), &["other", "b"], 0.5, 5)
        .unwrap();
    assert!(picked.conflict);
    assert_eq!(picked.preferred.provider, "b");
    assert_eq!(picked.alternatives.len(), 1);
    assert_eq!(picked.alternatives[0].provider, "a");
    let mut missing = batch(h.discover("b").unwrap(), 2, 21, 8.);
    missing.samples[0].expire(Quality::Denied);
    h.ingest(missing).unwrap();
    let fallback = h.select(("b", "b"), &clock(21), &["b"], 0.5, 5).unwrap();
    assert_eq!(fallback.preferred.provider, "a");
    assert!(!fallback.conflict);
    assert!(fallback.fallback);
    assert!(fallback.switched_from(&picked));
    assert_eq!(picked.reason, astral_sentinel::arbitration::Reason::Policy);
    assert!(h.select(("a", "a"), &clock(4_000_000), &[], 0., 1).is_err())
}
#[test]
fn age_partial_updates_order_clock_steps_and_history_loss() {
    let mut h = Hub::new(2, 1 << 20).unwrap();
    let c = Synthetic::new(2).unwrap().catalog;
    h.register(c.clone()).unwrap();
    h.ingest(batch(&c, 1, 0, 42.)).unwrap();
    let mut second = batch(&c, 2, 2_000_000, 1.);
    second.samples[0].id = "test.1".into();
    h.ingest(second.clone()).unwrap();
    let live = h.live(&c.provider, &clock(3_100_000)).unwrap();
    assert_eq!(live.samples.len(), 2);
    assert_eq!(live.samples[0].quality, Quality::Stale);
    assert_eq!(live.samples[0].value, None);
    assert_eq!(live.samples[1].age_us, 1_100_000);
    assert_eq!(h.ingest(second), Err(Fault::Conflict));
    assert_eq!(h.ingest(batch(&c, 3, 1, 4.)), Err(Fault::Invalid));
    let mut jumped = batch(&c, 3, 3_100_001, 28.);
    jumped.stamp.utc_us -= 1_000_000;
    h.ingest(jumped).unwrap();
    let page = h.subscribe(0, 1).unwrap();
    assert_eq!((page.lost, page.cursor), (1, 2));
    assert!(h.subscribe(page.cursor, 1).unwrap().batches[0].gap);
    assert_eq!(h.retained().0, 2);
    assert!(h.retained().1 <= 1 << 20);
    let mut reboot = batch(&c, 4, 5_000_000, 2.);
    reboot.stamp.boot = "reboot".into();
    assert_eq!(h.ingest(reboot), Err(Fault::Incompatible));
}
#[test]
fn event_correlation_respects_run_time_and_age() {
    let mut h = Hub::new(8, 1 << 20).unwrap();
    let mut c = Synthetic::new(1).unwrap().catalog;
    c.metrics[0].kind = Kind::Event;
    for (p, t) in [("late", 12), ("early", 9)] {
        c.provider = p.into();
        h.register(c.clone()).unwrap();
        let mut b = batch(&c, 1, t, 1.);
        b.samples[0].age_us = 2;
        b.samples[0].value = Some(Value::Event(BTreeMap::from([(
            "code".into(),
            "resume".into(),
        )])));
        h.ingest(b).unwrap();
    }
    let mut w = Window {
        run: "r1".into(),
        from_us: 7,
        through_us: 10,
        after: 0,
        limit: 10,
        provider: None,
    };
    let events = h.correlate(&w).unwrap();
    assert_eq!(events.batches.len(), 2);
    assert_eq!(events.batches[0].provider, "early");
    assert_eq!(h.history(&w).unwrap().batches.len(), 1);
    w.run = "r2".into();
    assert!(h.correlate(&w).unwrap().batches.is_empty());
}
