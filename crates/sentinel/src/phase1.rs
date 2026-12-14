//! One-way import of Phase 1 `metrics::Batch`. Never rewrites a native store.
use crate::{sdk::gauge, v1::*};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Native {
    version: u8,
    utc: u64,
    mono: u64,
    boot: u64,
    run: u64,
    seq: u64,
    interval: u64,
    gap: bool,
    metrics: BTreeMap<String, Metric>,
}
#[derive(Deserialize)]
struct Metric {
    name: String,
    device: String,
    unit: String,
    source: String,
    quality: String,
    value: Option<f64>,
}
fn us(ms: u64) -> Result<u64, Fault> {
    ms.checked_mul(1000)
        .filter(|n| *n <= MAX_SAFE_INTEGER)
        .ok_or(Fault::Invalid)
}
/// Pass the adapter revision and a host-assigned generation. Keep a generation only
/// while the returned catalog remains identical. Labels have no physical authority.
pub fn decode(raw: &[u8], revision: &str, generation: u64) -> Result<(Catalog, Batch), Fault> {
    if raw.len() > MAX_FRAME {
        return Err(Fault::Exhausted);
    }
    let legacy: Native = serde_json::from_slice(raw).map_err(|_| Fault::Invalid)?;
    if legacy.version != 1 {
        return Err(Fault::Incompatible);
    }
    let boot = format!("phase1.{}", legacy.boot);
    let run = format!("phase1.{}.{}", legacy.boot, legacy.run);
    let mut devices = BTreeMap::new();
    let mut metrics = Vec::new();
    let mut samples = Vec::new();
    for (id, m) in legacy.metrics {
        devices.entry(m.device.clone()).or_insert_with(|| Device {
            local_id: m.device.clone(),
            kind: DeviceKind::Sensor,
            anchor: Anchor::Boot {
                boot: boot.clone(),
                key: format!("{run}.{}", m.device),
            },
            label: m.device.clone(),
            state: Capability::Available,
        });
        let mut d = gauge(&id, &m.name, &m.source);
        d.verification = Verification::Recorded;
        d.device = m.device;
        d.semantics = format!("phase1.{id}");
        d.taxonomy = "phase1.signal".into();
        d.original_unit = m.unit.clone();
        d.unit = m.unit;
        d.cadence.min_us = 1_000_000;
        d.cadence.max_us = 1_000_000;
        let quality = match m.quality.as_str() {
            "Measured" => Quality::Good,
            "Derived" => {
                d.class = Class::Derived;
                Quality::Good
            }
            "Estimated" => {
                d.description.push_str(" (legacy estimate, method unknown)");
                Quality::Good
            }
            "Unsupported" => {
                d.state = Capability::Unsupported;
                Quality::Unsupported
            }
            "Denied" => {
                d.state = Capability::Denied;
                Quality::Denied
            }
            "Missing" => Quality::Missing,
            "Reset" => Quality::Reset,
            "Stale" => Quality::Stale,
            _ => return Err(Fault::Invalid),
        };
        if (quality == Quality::Good) != m.value.is_some() {
            return Err(Fault::Invalid);
        }
        if m.value.is_some_and(|v| {
            (d.unit == "%" && !(0.0..=100.0).contains(&v)) || (d.unit != "°C" && v < 0.0)
        }) {
            return Err(Fault::Invalid);
        }
        metrics.push(d);
        samples.push(Sample {
            id,
            value: m.value.map(Value::Gauge),
            quality,
            uncertainty: None,
            age_us: 0,
            interval_us: us(legacy.interval)?,
        });
    }
    let catalog = Catalog {
        provider: "phase1.sentinel".into(),
        provider_version: revision.into(),
        generation,
        modes: vec![Mode::Poll],
        dependencies: BTreeMap::new(),
        privileges: BTreeMap::new(),
        conflicts: Vec::new(),
        devices: devices.into_values().collect(),
        metrics,
    };
    let batch = Batch {
        provider: catalog.provider.clone(),
        provider_version: revision.into(),
        generation,
        sequence: legacy.seq,
        stamp: Stamp {
            boot,
            run,
            mono_us: us(legacy.mono)?,
            utc_us: us(legacy.utc)?,
        },
        gap: legacy.gap,
        samples,
    };
    catalog.validate()?.check(&catalog, &batch)?;
    Ok((catalog, batch))
}
