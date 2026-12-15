//! Offline parity check. Reads a bounded Phase 1 JSONL capture without polling hardware.
use astral_sentinel::{phase1, v1::*};
use serde_json::{json, Value as Json};
use std::{env, fs::File, io::Read, time::Instant};

fn verify(bytes: &[u8], revision: &str) -> Result<Json, &'static str> {
    let mut previous = None;
    let mut generation = 1;
    let (mut batches, mut samples, mut nulls, mut gaps, mut micros) = (0, 0, 0, 0, 0);
    for line in bytes.split(|v| *v == b'\n').filter(|l| !l.is_empty()) {
        if batches >= 32 {
            return Err("too many batches");
        }
        let old: Json = serde_json::from_slice(line).map_err(|_| "invalid input")?;
        let metrics = old["metrics"].as_object().ok_or("missing metrics")?;
        let start = Instant::now();
        let (mut catalog, mut batch) =
            phase1::decode(line, revision, generation).map_err(|_| "import failed")?;
        if previous.as_ref().is_some_and(|p| p != &catalog) {
            generation += 1;
            catalog.generation = generation;
            batch.generation = generation;
        }
        micros += start.elapsed().as_micros();
        if old["seq"] != batch.sequence
            || old["gap"] != batch.gap
            || old["mono"].as_u64().and_then(|t| t.checked_mul(1000)) != Some(batch.stamp.mono_us)
            || old["utc"].as_u64().and_then(|t| t.checked_mul(1000)) != Some(batch.stamp.utc_us)
            || batch.stamp.boot != format!("phase1.{}", old["boot"])
            || batch.stamp.run != format!("phase1.{}.{}", old["boot"], old["run"])
            || metrics.len() != catalog.metrics.len()
            || metrics.len() != batch.samples.len()
        {
            return Err("batch mismatch");
        }
        for (d, s) in catalog.metrics.iter().zip(&batch.samples) {
            let m = metrics.get(&s.id).ok_or("missing id")?;
            let quality = match m["quality"].as_str() {
                Some("Measured" | "Derived" | "Estimated") => Quality::Good,
                Some("Missing") => Quality::Missing,
                Some("Reset") => Quality::Reset,
                Some("Stale") => Quality::Stale,
                Some("Unsupported") => Quality::Unsupported,
                Some("Denied") => Quality::Denied,
                _ => return Err("quality"),
            };
            if s.id != d.id
                || m["unit"] != d.unit
                || m["device"] != d.device
                || m["name"] != d.name
                || m["source"] != d.source
                || s.quality != quality
                || s.value != m["value"].as_f64().map(Value::Gauge)
                || old["interval"].as_u64().and_then(|t| t.checked_mul(1000)) != Some(s.interval_us)
                || d.verification != Verification::Recorded
            {
                return Err("signal mismatch");
            }
            samples += 1;
            nulls += i32::from(s.value.is_none());
        }
        previous = Some(catalog);
        gaps += i32::from(batch.gap);
        batches += 1;
    }
    if batches == 0 {
        return Err("empty input");
    }
    Ok(
        json!({"batches":batches,"samples":samples,"nulls":nulls,"gaps":gaps,
        "generations":generation,"import_us":micros}),
    )
}

fn main() -> Result<(), &'static str> {
    let mut args = env::args().skip(1);
    let path = args.next().ok_or("expected native.jsonl")?;
    let revision = args.next().ok_or("expected source revision")?;
    let mut raw = Vec::new();
    let file = File::open(path).map_err(|_| "open failed")?;
    if !file.metadata().is_ok_and(|m| m.is_file()) {
        return Err("expected regular file");
    }
    file.take(MAX_FRAME as u64 + 1)
        .read_to_end(&mut raw)
        .map_err(|_| "read failed")?;
    if raw.len() > MAX_FRAME {
        return Err("file too large");
    }
    println!("{}", verify(&raw, &revision)?);
    Ok(())
}

#[test]
fn tracks_catalog_changes_without_claiming_live_data() {
    let mut b = json!({"version":1,"utc":200,"mono":100,"boot":100,"run":140,"seq":1,
        "interval":0,"gap":true,"metrics":{"busy":{"name":"Load","device":"cpu","unit":"%",
        "source":"test","quality":"Reset","value":null}}});
    let first = b.to_string();
    b["metrics"]["busy"]["quality"] = json!("Denied");
    b["gap"] = json!(false);
    b["interval"] = json!(1000);
    b["seq"] = json!(2);
    let v = verify(format!("{first}\n{b}\n").as_bytes(), "test").unwrap();
    assert_eq!(v["generations"], 2);
    assert_eq!(v["nulls"], 2);
    assert_eq!(v["gaps"], 1);
    b["metrics"]["busy"]["value"] = json!(0);
    assert!(verify(b.to_string().as_bytes(), "test").is_err());
}
