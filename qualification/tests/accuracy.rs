use astral_qualification::{accuracy::compare, fixture, replay, stamp, summarize};
use astral_sentinel::{
    sdk::{reading, Tape},
    v1::*,
};

fn encode(provider: &str, modify: impl Fn(&mut Catalog, &mut Batch)) -> Vec<u8> {
    let mut c = fixture(provider, 1).unwrap().catalog;
    c.metrics[0].source = format!("fixture-{provider}");
    let mut b = Batch {
        provider: provider.into(),
        provider_version: c.provider_version.clone(),
        generation: 1,
        sequence: 1,
        stamp: stamp(1_000_000),
        gap: true,
        samples: vec![reading("test.0", Value::Gauge(1.0))],
    };
    b.samples[0].uncertainty = Some(0.25);
    modify(&mut c, &mut b);
    let mut tape = Tape::new("t8", c.clone()).unwrap();
    assert!(tape.encode().is_err());
    for i in 0..4 {
        b.gap = i == 0;
        tape.record("t8", &c, &b).unwrap();
        b.sequence += 1;
        b.stamp.mono_us += 1_000_000;
        b.stamp.utc_us += 1_000_000;
    }
    tape.finish("t8").unwrap();
    tape.encode().unwrap()
}

#[test]
fn provenance_and_error_bounds() {
    let x = replay(&encode("primary", |_, _| {})).unwrap();
    let y = replay(&encode("witness", |_, b| {
        b.samples[0].value = Some(Value::Gauge(2.));
        b.samples[0].age_us = 101;
    }))
    .unwrap();
    assert_eq!(summarize(&x).unwrap()["qualities"]["Good"], 4);
    assert_eq!(x.evidence(1).unwrap().0.metrics[0].original_id, "test.0");
    let run = |s, d| compare(&x, "test.0", &y, "test.0", s, d);
    assert_eq!(run(100, [1., 0.]), Err(Fault::Unavailable));
    let res = run(101, [1., 0.]).unwrap();
    assert_eq!(res["pairs"], 4);
    assert_eq!(res["outside_known_bounds"], 0);
    assert_eq!(res["left_minus_right_mean"], -1.0);
    assert_eq!(run(101, [0., 0.]).unwrap()["outside_known_bounds"], 4);
    assert_eq!(run(101, [f64::NAN, 0.]), Err(Fault::Invalid));
}

#[test]
fn no_false_equivalence_or_unknown_uncertainty_pass() {
    let x = replay(&encode("x", |_, _| {})).unwrap();
    assert_eq!(
        compare(&x, "test.0", &x, "test.0", 0, [0.; 2]),
        Err(Fault::Incompatible)
    );
    for k in 0..10 {
        let y = replay(&encode("y", |c, b| match k {
            0 => c.metrics[0].unit = "F".into(),
            1 => c.metrics[0].semantics = "different zone".into(),
            2 => c.metrics[0].source = "fixture-x".into(),
            3 => b.stamp.run = "other".into(),
            4 => c.devices[0].anchor = Anchor::Persistent("other".into()),
            5 => b.samples[0].interval_us = 100,
            6 => b.samples[0].expire(Quality::Denied),
            7 => c.metrics[0].class = Class::Modeled,
            8 => b.samples[0].uncertainty = None,
            _ => c.metrics[0].class = Class::Physical,
        }))
        .unwrap();
        let result = compare(&x, "test.0", &y, "test.0", 0, [0.; 2]);
        if k == 8 {
            assert_eq!(result.unwrap()["unknown_bounds"], 4)
        } else {
            assert!(result.is_err())
        }
    }
}

#[test]
fn reject_bad_tape_and_phase1_confusion() {
    let bytes = encode("fixture", |_, _| {});
    assert!(replay(&bytes[..bytes.len() - 1]).is_err());
    assert!(replay(br#"{"version":1,"utc_ms":123,"sequence":1}"#).is_err());
    let mut v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    v["version"] = 2.into();
    assert!(matches!(
        replay(&serde_json::to_vec(&v).unwrap()),
        Err(Fault::Incompatible)
    ));
    assert!(matches!(
        replay(&vec![0; MAX_FRAME + 1]),
        Err(Fault::Exhausted)
    ));
}
