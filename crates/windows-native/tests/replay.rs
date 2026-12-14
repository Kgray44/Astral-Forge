//! Exercise the actual packaged worker and the T0 recorder without writing telemetry.
use astral_sentinel::{hub::Hub, sdk::Tape, v1::*};
use std::process::Command;

fn capture() -> (Catalog, Batch) {
    let result = Command::new(env!("CARGO_BIN_EXE_astral-windows"))
        .args(["capture", "memory"])
        .output()
        .unwrap();
    assert!(result.status.success(), "{:?}", result.stderr);
    let lines: Vec<_> = result
        .stdout
        .split(|v| *v == b'\n')
        .filter(|l| !l.is_empty())
        .map(|l| {
            assert!(l.len() <= MAX_FRAME);
            serde_json::from_slice::<Envelope<Reply>>(l)
                .unwrap()
                .open()
                .unwrap()
        })
        .collect();
    let [Reply::Catalog(c), Reply::Batch(b), Reply::Health(_)] = lines.as_slice() else {
        panic!("incomplete worker output")
    };
    c.validate().unwrap().check(c, b).unwrap();
    (c.clone(), b.clone())
}
#[test]
fn isolated_recording_replay_freshness_and_corruption() {
    let (c, b) = capture();
    let mut tape = Tape::new("snapshot", c.clone()).unwrap();
    tape.record("snapshot", &c, &b).unwrap();
    tape.finish("snapshot").unwrap();
    let bytes = tape.encode().unwrap();
    assert!(Tape::decode(&bytes[..bytes.len() / 2]).is_err());
    let mut hub = Hub::new(4, MAX_FRAME).unwrap();
    assert_eq!(
        Tape::decode(&bytes)
            .unwrap()
            .replay(&mut hub, &Cancellation::default()),
        Ok(1)
    );
    assert!(hub
        .discover(&c.provider)
        .unwrap()
        .metrics
        .iter()
        .all(|d| d.verification == Verification::Recorded));
    let mut later = b.stamp.clone();
    later.mono_us += c.metrics[0].cadence.stale_us + 1;
    later.utc_us += c.metrics[0].cadence.stale_us + 1;
    let live = hub.live(&c.provider, &later).unwrap();
    assert!(live.samples.iter().all(|s| s.value.is_none()));
    assert!(live.samples.iter().any(|s| s.quality == Quality::Stale));
}
#[test]
fn synthetic_denial_disappearance_and_recovery() {
    let (c, mut b) = capture();
    let idx = c.validate().unwrap();
    let mut hub = Hub::new(5, MAX_FRAME).unwrap();
    hub.register(c.clone()).unwrap();
    b.samples.truncate(1);
    for q in [
        Quality::Denied,
        Quality::Unsupported,
        Quality::Gone,
        Quality::Failed,
    ] {
        let mut bad = b.clone();
        bad.samples[0].quality = q;
        bad.samples[0].value = Some(Value::Gauge(0.));
        assert_eq!(idx.check(&c, &bad), Err(Fault::Invalid));
        bad.samples[0].expire(q);
        hub.ingest(bad).unwrap();
        b.sequence += 1;
        b.stamp.mono_us += 1_000_000;
        b.stamp.utc_us += 1_000_000;
    }
    hub.ingest(b.clone()).unwrap();
    assert_eq!(
        hub.live(&c.provider, &b.stamp).unwrap().samples[0].quality,
        Quality::Good
    );
    b.generation += 1;
    assert_eq!(idx.check(&c, &b), Err(Fault::Incompatible));
}
