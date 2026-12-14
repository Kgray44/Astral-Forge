//! Private offline replay of existing First Light JSONL. No collection or file writes.
use astral_echo::{store::*, v1::*};
use astral_sentinel::sdk::{gauge, reading};
use serde::Deserialize;
use std::io::Read;

#[derive(Deserialize)]
struct Row {
    sample: Option<Legacy>,
}
#[derive(Deserialize)]
struct Legacy {
    t: f64,
    busy: Option<f64>,
    memory: Option<f64>,
    power: Option<f64>,
}

fn run(bytes: &[u8]) -> Result<usize, Fault> {
    if bytes.len() > MAX_FRAME {
        return Err(Fault::Exhausted);
    }
    let specs = [
        (
            "busy",
            "%",
            "PDH Processor Information total Processor Time",
            "percent",
        ),
        ("memory", "%", "psutil virtual_memory percent", "percent"),
        (
            "power",
            "W",
            "NVML device index 0 power, mW divided by 1000",
            "mW",
        ),
    ];
    let metrics = specs.map(|(id, unit, source, original)| {
        let mut d = gauge(id, id, source);
        d.unit = unit.into();
        d.original_unit = original.into();
        d.semantics = source.into();
        d.class = if id == "power" {
            Class::DriverReport
        } else {
            Class::OperatingSystem
        };
        d.verification = Verification::Recorded;
        d
    });
    let c = Catalog {
        provider: "first-light.recorded".into(),
        provider_version: "0d3b580".into(),
        generation: 1,
        modes: vec![Mode::OnDemand],
        dependencies: Default::default(),
        privileges: Default::default(),
        conflicts: vec![],
        devices: vec![Device {
            local_id: "system".into(),
            kind: DeviceKind::System,
            anchor: Anchor::Boot {
                boot: "unknown.recording".into(),
                key: "file-local".into(),
            },
            label: "First Light replay only".into(),
            state: Capability::Available,
        }],
        metrics: metrics.to_vec(),
    };
    let mut batches = Vec::new();
    let mut origin = None;
    for line in bytes.split(|b| *b == b'\n').filter(|l| !l.is_empty()) {
        let row: Row = serde_json::from_slice(line).map_err(|_| Fault::Invalid)?;
        let Some(s) = row.sample else { continue };
        if !s.t.is_finite() || s.t <= 0. {
            return Err(Fault::Invalid);
        }
        let utc_us = (s.t * SECOND as f64).round() as u64;
        let mono_us = utc_us
            .checked_sub(*origin.get_or_insert(utc_us))
            .ok_or(Fault::Invalid)?;
        let mut samples = Vec::new();
        for (d, v) in c.metrics.iter().zip([s.busy, s.memory, s.power]) {
            let sample = match v {
                Some(x) if x.is_finite() && x >= 0. && (d.unit != "%" || x <= 100.) => {
                    reading(&d.id, Value::Gauge(x))
                }
                None => Sample {
                    id: d.id.clone(),
                    quality: Quality::Missing,
                    value: None,
                    age_us: 0,
                    interval_us: 0,
                    uncertainty: None,
                },
                _ => return Err(Fault::Invalid),
            };
            samples.push(sample);
        }
        batches.push(Batch {
            provider: c.provider.clone(),
            provider_version: c.provider_version.clone(),
            generation: c.generation,
            sequence: batches.len() as u64 + 1,
            stamp: Stamp {
                boot: "unknown.recording".into(),
                run: "replay".into(),
                mono_us,
                utc_us,
            },
            gap: batches.is_empty(),
            samples,
        });
        if batches.len() >= 256 {
            break;
        }
    }
    if batches.len() < 2 {
        return Err(Fault::Unavailable);
    }
    let mut store = Store::memory(Policy::default())?;
    let cancel = Cancellation::default();
    let mut stream = 0;
    for group in batches.chunks(32) {
        stream = store.append(&c, group, Tier::Raw, &cancel)?;
    }
    let w = Window {
        run: "replay".into(),
        from_us: 0,
        through_us: MAX_SAFE_INTEGER,
        provider: None,
        after: 0,
        limit: 256,
    };
    let page = store.history(stream, &w, &cancel)?;
    if page.batches != batches || c != store.catalog(stream)? {
        return Err(Fault::Failed);
    }
    let mut good = Vec::new();
    for d in &c.metrics {
        let track = store.track(stream, &d.id, &w, Default::default(), &cancel)?;
        good.push(
            track
                .points()
                .iter()
                .filter(|p| p.sample.quality == Quality::Good)
                .count(),
        );
    }
    println!(
        "{}",
        serde_json::json!({"recorded_frames":batches.len(),"good_busy_memory_power":good,"clock":"relative UTC replay only","roundtrip":true})
    );
    Ok(batches.len())
}
fn main() -> Result<(), Fault> {
    let path = std::env::args_os().nth(1).ok_or(Fault::Invalid)?;
    let mut data = Vec::new();
    std::fs::File::open(path)
        .map_err(|_| Fault::Unavailable)?
        .take((MAX_FRAME + 1) as u64)
        .read_to_end(&mut data)
        .map_err(|_| Fault::Failed)?;
    run(&data).map(|_| ())
}
#[test]
fn bounded_offline_replay() {
    assert_eq!(
        run(br#"{"sample":{"t":1001,"busy":10,"memory":32,"power":null}}
{"sample":{"t":1002,"busy":20,"memory":30,"power":14}}"#),
        Ok(2)
    );
    assert_eq!(run(b"{}"), Err(Fault::Unavailable));
}
