use astral_sentinel::{
    hub::Hub,
    phase1,
    sdk::{Session, Synthetic, Tape},
    v1::*,
    worker::Worker,
};
use std::{path::Path, time::Duration};
fn stamp(n: u64) -> Stamp {
    Stamp {
        run: "r".into(),
        boot: "b".into(),
        mono_us: n,
        utc_us: 100_000_000 + n,
    }
}
#[test]
fn real_reference_worker_discovery_and_recorded_roundtrip() {
    let mut w = Worker::start(
        Path::new(env!("CARGO_BIN_EXE_sentinel-reference")),
        Duration::from_secs(5),
    )
    .unwrap();
    let t = Cancellation::default();
    assert_eq!(w.handle(Request::Initialize, &t), Ok(Reply::Ready));
    let Reply::Catalog(c) = w.handle(Request::Discover, &t).unwrap() else {
        panic!()
    };
    assert_eq!(c.metrics.len(), 3);
    let ids = c.metrics.iter().map(|m| m.id.clone()).collect();
    let result = w.handle(
        Request::Sample {
            ids,
            stamp: stamp(0),
        },
        &t,
    );
    if cfg!(windows) {
        let Reply::Batch(b) = result.unwrap() else {
            panic!()
        };
        assert!(b
            .samples
            .iter()
            .all(|s| matches!(s.value,Some(Value::Gauge(n)) if n>0.)));
        let mut recording = Tape::new("test", c.clone()).unwrap();
        recording.record("test", &c, &b).unwrap();
        recording.finish("test").unwrap();
        let mut replay = Hub::new(2, 1 << 20).unwrap();
        Tape::decode(&recording.encode().unwrap())
            .unwrap()
            .replay(&mut replay, &t)
            .unwrap();
        let (catalog, actual) = replay.evidence(1).unwrap();
        assert_eq!(actual, &b);
        assert!(catalog
            .metrics
            .iter()
            .all(|m| m.verification == Verification::Recorded));
    } else {
        assert!(c.metrics.iter().all(|m| m.state == Capability::Unsupported));
        assert_eq!(result, Err(Fault::Unsupported));
    }
    assert_eq!(w.handle(Request::Shutdown, &t), Ok(Reply::Stopped));
    assert!(!w.running())
}
#[test]
fn recording_rejects_reordering_corruption_and_unsupported_versions() {
    let t = Cancellation::default();
    let mut p = Session::new(Synthetic::new(1).unwrap());
    p.handle(Request::Initialize, &t).unwrap();
    let Reply::Catalog(c) = p.handle(Request::Discover, &t).unwrap() else {
        panic!()
    };
    let mut tape = Tape::new("fixture", c.clone()).unwrap();
    for i in 0..3 {
        let Reply::Batch(b) = p
            .handle(
                Request::Sample {
                    ids: vec!["test.0".into()],
                    stamp: stamp(i * 1_000_000),
                },
                &t,
            )
            .unwrap()
        else {
            panic!()
        };
        tape.record("fixture", &c, &b).unwrap();
        assert_eq!(tape.record("fixture", &c, &b), Err(Fault::Conflict));
    }
    assert!(tape.encode().is_err());
    tape.finish("fixture").unwrap();
    let raw = tape.encode().unwrap();
    assert_eq!(
        Tape::decode(&raw[..raw.len() - 1]).unwrap_err(),
        Fault::Invalid
    );
    let mut bad: serde_json::Value = serde_json::from_slice(&raw).unwrap();
    bad["version"] = serde_json::json!(4);
    assert_eq!(
        Tape::decode(&serde_json::to_vec(&bad).unwrap()).unwrap_err(),
        Fault::Incompatible
    );
    let mut h = Hub::new(3, 65536).unwrap();
    assert_eq!(Tape::decode(&raw).unwrap().replay(&mut h, &t).unwrap(), 3);
    t.cancel();
    assert_eq!(tape.replay(&mut h, &t), Err(Fault::Cancelled));
}
#[test]
fn phase_one_preserves_source_units_gaps_and_unknowns() {
    let raw = serde_json::json!({"version":1,"boot":10,"run":11,"seq":3,"mono":1010,"utc":2000,
    "interval":1000,"gap":true,"cpu":"omitted-private","gpu":"omitted-private","metrics":{
        "busy":{"name":"CPU","device":"cpu","unit":"%","source":"PDH","quality":"Measured","value":14.25},
        "die":{"name":"CPU die","device":"cpu","unit":"°C","source":"No verified adapter","quality":"Unsupported","value":null},
        "rx":{"name":"Receive","device":"network","unit":"MiB/s","source":"GetIfTable2","quality":"Derived","value":0.0},
        "zone":{"name":"Zone","device":"acpi","unit":"°C","source":"PDH","quality":"Denied","value":null}
    }});
    let import =
        |v: &serde_json::Value| phase1::decode(&serde_json::to_vec(v).unwrap(), "fixture", 1);
    let (c, b) = import(&raw).unwrap();
    assert_eq!(b.stamp.mono_us, 1_010_000);
    assert_eq!(b.stamp.utc_us, 2_000_000);
    assert!(b.gap);
    assert_eq!(c.metrics[0].source, "PDH");
    assert_eq!(c.metrics[1].state, Capability::Unsupported);
    assert_eq!(b.samples[1].value, None);
    assert_eq!(c.metrics[2].class, Class::Derived);
    assert_eq!(c.metrics[2].unit, "MiB/s");
    assert_eq!(b.samples[2].value, Some(Value::Gauge(0.0)));
    assert_eq!(b.samples[3].quality, Quality::Denied);
    assert!(!serde_json::to_string(&c)
        .unwrap()
        .contains("omitted-private"));
    let mut invalid = raw;
    invalid["metrics"]["die"]["value"] = serde_json::json!(0.0);
    assert_eq!(import(&invalid), Err(Fault::Invalid));
    invalid["version"] = serde_json::json!(2);
    assert_eq!(import(&invalid), Err(Fault::Incompatible));
}
#[test]
fn sanitized_psapi_recording_has_known_order_and_values() {
    let tape = Tape::decode(include_bytes!("fixtures/psapi-process-count.json")).unwrap();
    let mut h = Hub::new(5, 65536).unwrap();
    assert_eq!(tape.replay(&mut h, &Cancellation::default()), Ok(5));
    for (i, expected) in [457., 460., 475., 466., 465.].into_iter().enumerate() {
        let (c, b) = h.evidence(i as u64 + 1).unwrap();
        assert_eq!(c.metrics[0].source, "GetPerformanceInfo");
        assert_eq!(c.metrics[0].verification, Verification::Recorded);
        assert_eq!(b.samples[0].value, Some(Value::Gauge(expected)));
        assert_eq!(b.gap, i == 0);
    }
    assert_eq!(h.evidence(5).unwrap().1.stamp.mono_us, 4_005_881);
    assert_eq!(
        tape.replay(&mut h, &Cancellation::default()),
        Err(Fault::Conflict)
    );
}
