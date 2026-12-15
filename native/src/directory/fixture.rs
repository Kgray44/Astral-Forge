//! Synthetic populations for the hosted smoke binary only.
use super::*;
use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

pub fn catalog(base: usize, size: usize, generation: u64) -> Catalog {
    let mut c = Catalog {
        provider: format!("fixture.{base:06}"),
        provider_version: "1".into(),
        generation,
        dependencies: Default::default(),
        privileges: Default::default(),
        conflicts: vec![],
        modes: vec![Mode::Poll],
        devices: vec![],
        metrics: vec![],
    };
    for id in base..base + size {
        let task = id / 8;
        if id % 8 == 0 {
            c.devices.push(Device {
                local_id: task.to_string(),
                kind: if task % 2 == 0 {
                    DeviceKind::Process
                } else {
                    DeviceKind::Thread
                },
                anchor: Anchor::Task {
                    boot: "fixture".into(),
                    id: task as u32,
                    creation_ticks: (10_000_000_000_000_000 + generation).to_string(),
                },
                label: format!("Synthetic task {task}"),
                state: Capability::Available,
            });
        }
        let unit = if id % 2 == 0 { "%" } else { "ms" };
        c.metrics.push(Descriptor {
            id: format!("metric-{id:06}"),
            original_id: format!("counter/{id}"),
            device: task.to_string(),
            taxonomy: if unit == "%" { "Load" } else { "Duration" }.into(),
            name: format!("Synthetic signal {id}"),
            description: "Hosted fixture".into(),
            semantics: "Per task, instantaneous".into(),
            kind: Kind::Gauge,
            unit: unit.into(),
            original_unit: unit.into(),
            source: "Explorer CI".into(),
            class: Class::Synthetic,
            state: if id % 16 == 7 {
                Capability::Unsupported
            } else {
                Capability::Available
            },
            cadence: Cadence {
                min_us: 250_000,
                default_us: 250_000,
                max_us: 1_000_000,
                stale_us: 2_000_000,
            },
            verification: Verification::Synthetic,
        });
    }
    c
}

pub fn populate(dir: &Directory, total: usize) -> Result<(), Fault> {
    if !matches!(total, 20000 | 32768 | 65536 | 100000) {
        return Err(Fault::Invalid);
    }
    for entry in dir.manifest()? {
        dir.remove(&entry.provider)?;
    }
    for base in (0..total).step_by(MAX_SERIES) {
        let c = catalog(base, (total - base).min(MAX_SERIES), 1);
        let provider = c.provider.clone();
        let seq = AtomicU64::new(0);
        let start = Instant::now();
        dir.register(c, move |id| {
            let sequence = seq.fetch_add(1, Ordering::Relaxed) + 1;
            Ok(Some(Batch {
                provider: provider.clone(),
                provider_version: "1".into(),
                generation: 1,
                sequence,
                gap: sequence % 11 == 0,
                stamp: Stamp {
                    boot: "fixture".into(),
                    run: "scale".into(),
                    utc_us: SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_micros() as u64,
                    mono_us: start.elapsed().as_micros() as u64,
                },
                samples: vec![Sample {
                    id: id.to_owned(),
                    quality: Quality::Good,
                    value: Some(Value::Gauge((sequence * 17 % 100) as f64)),
                    uncertainty: None,
                    age_us: 0,
                    interval_us: 0,
                }],
            }))
        })?;
    }
    Ok(())
}
