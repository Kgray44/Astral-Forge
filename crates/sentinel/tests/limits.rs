use astral_sentinel::{
    hub::Hub,
    schedule::Scheduler,
    sdk::{Session, Synthetic},
    topology::*,
    v1::*,
    worker::Worker,
};
use std::{path::Path, time::Duration};
fn time(t: u64) -> Stamp {
    Stamp {
        run: "r".into(),
        boot: "b".into(),
        mono_us: t,
        utc_us: t,
    }
}
#[test]
fn topology_invalidates_on_reenumeration() {
    let mut h = Hub::new(2, 1 << 20).unwrap();
    let mut c = Synthetic::new(1).unwrap().catalog;
    let mut sensor = c.devices[0].clone();
    sensor.kind = DeviceKind::Sensor;
    sensor.local_id = "probe".into();
    c.devices.push(sensor);
    h.register(c.clone()).unwrap();
    let ep = |id: &str| Endpoint {
        provider: c.provider.clone(),
        generation: 1,
        device: id.into(),
    };
    let link = Link {
        from: ep("probe"),
        to: ep("system"),
        relation: Relation::Observes,
        source: "fixture".into(),
        verification: Verification::Synthetic,
    };
    let request = Envelope::new(vec![link.clone()]);
    let graph = h.topology(request.clone()).unwrap().open().unwrap();
    assert_eq!(graph[0].evidence, link);
    assert_ne!(graph[0].from, graph[0].to);
    c.generation += 1;
    h.register(c).unwrap();
    assert_eq!(h.topology(request), Err(Fault::Incompatible))
}
#[test]
fn invalid_units_and_missing_dependency() {
    let mut c = Synthetic::new(1).unwrap().catalog;
    for unit in ["", " ", "?", "N/A", "unknown", " W "] {
        c.metrics[0].unit = unit.into();
        assert!(c.validate().is_err())
    }
    let path = std::env::current_exe().unwrap().join("does-not-exist");
    assert!(matches!(
        Worker::start(Path::new(&path), Duration::from_secs(1)),
        Err(Fault::Dependency)
    ));
}
#[test]
fn jitter_never_shortens_the_minimum_interval() {
    let mut h = Hub::new(1, 1 << 20).unwrap();
    h.register(Synthetic::new(1).unwrap().catalog).unwrap();
    let mut s = Scheduler::new(1).unwrap();
    s.configure(&h, "synthetic", "test.0", 100_000).unwrap();
    let t = Cancellation::default();
    for (stamp, expected) in [
        (0, true),
        (105_000, true),
        (200_000, false),
        (205_000, true),
    ] {
        s.tick(time(stamp), &t, None).unwrap();
        assert_eq!(s.pop().is_some(), expected)
    }
}
#[test]
fn partial_batches_keep_original_source_sequence_and_fail_atomically_on_budget() {
    let mut h = Hub::new(4, 1 << 20).unwrap();
    let source = Synthetic::new(2).unwrap();
    let mut tiny = Hub::new(1, 1).unwrap();
    tiny.register(source.catalog.clone()).unwrap();
    h.register(source.catalog.clone()).unwrap();
    let mut p = Session::new(source);
    let token = Cancellation::default();
    p.handle(Request::Initialize, &token).unwrap();
    for i in 0..2 {
        let Reply::Batch(b) = p
            .handle(
                Request::Sample {
                    ids: vec![format!("test.{i}")],
                    stamp: time(i),
                },
                &token,
            )
            .unwrap()
        else {
            panic!()
        };
        assert_eq!(tiny.ingest(b.clone()), Err(Fault::Exhausted));
        assert!(tiny.live("synthetic", &time(i)).is_err());
        h.ingest(b).unwrap();
    }
    let selected = h
        .select(("synthetic", "test.0"), &time(3), &[], 0., 10)
        .unwrap();
    assert_eq!(selected.preferred.sequence, 1);
    assert_eq!(selected.preferred.sample.age_us, 3);
}
