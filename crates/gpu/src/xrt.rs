//! On-demand import of one XRT platform or AIE partition report.
//! No subprocess, polling, retention of context identity, or inference estimates.
use astral_sentinel::{
    sdk::{gauge, reading, Tape},
    v1::*,
};
use std::collections::BTreeMap;

pub const MAX_REPORT: usize = 256 * 1024;

fn number(raw: &str, suffix: &str) -> Result<f64, Fault> {
    let v = raw
        .trim()
        .strip_suffix(suffix)
        .ok_or(Fault::Unsupported)?
        .trim()
        .parse::<f64>()
        .map_err(|_| Fault::Invalid)?;
    if !(0.0..=MAX_SAFE_INTEGER as f64).contains(&v) {
        return Err(Fault::Invalid);
    }
    Ok(v)
}

/// Import a single explicitly selected device. The stamp is the capture time.
/// Do not combine snapshots with different device selections. Only numeric
/// allowlisted fields enter the returned standalone T0 recording.
pub fn import(report: &str, stamp: Stamp) -> Result<Tape, Fault> {
    if report.len() > MAX_REPORT {
        return Err(Fault::Exhausted);
    }
    stamp.validate()?;
    let mut headers = 0;
    let mut watts = None;
    let mut memory = None;
    let mut contexts = 0u32;
    let mut submissions = 0u64;
    let mut table = false;
    for line in report.lines().map(str::trim) {
        if line.starts_with('[') && line.contains("] : NPU ") {
            headers += 1;
        }
        if let Some(s) = line
            .strip_prefix("Estimated Power")
            .and_then(|s| s.trim().strip_prefix(':'))
        {
            if watts.replace(number(s, " Watts")?).is_some() {
                return Err(Fault::Conflict);
            }
        }
        if let Some(s) = line.strip_prefix("Total Memory Usage:") {
            if memory.replace(number(s, " MB")?).is_some() {
                return Err(Fault::Conflict);
            }
        }
        if line.starts_with('|') && line.ends_with('|') && line.len() >= 2 {
            let fields: Vec<_> = line[1..line.len() - 1].split('|').map(str::trim).collect();
            if fields.first() == Some(&"PID") {
                if fields
                    != [
                        "PID",
                        "Ctx ID",
                        "Submissions",
                        "Migrations",
                        "Err",
                        "Priority",
                    ]
                {
                    return Err(Fault::Unsupported);
                }
                table = true;
            } else if table && fields.first().is_some_and(|s| s.parse::<u32>().is_ok()) {
                if fields.len() != 6 || fields[1].parse::<u32>().is_err() {
                    return Err(Fault::Invalid);
                }
                let n = fields[2].parse::<u64>().map_err(|_| Fault::Invalid)?;
                submissions = submissions
                    .checked_add(n)
                    .filter(|v| *v <= MAX_SAFE_INTEGER)
                    .ok_or(Fault::Exhausted)?;
                contexts += 1;
            }
        }
    }
    if headers != 1 || (watts.is_some() && memory.is_some()) {
        return Err(Fault::Invalid);
    }
    let mut c = Catalog {
        provider: "graphics.xrt".into(),
        provider_version: env!("CARGO_PKG_VERSION").into(),
        generation: 1,
        modes: vec![Mode::OnDemand],
        dependencies: BTreeMap::new(),
        privileges: BTreeMap::new(),
        conflicts: vec![],
        devices: vec![Device {
            local_id: "npu".into(),
            kind: DeviceKind::Npu,
            anchor: Anchor::Boot {
                boot: stamp.boot.clone(),
                key: format!("xrt.{}.{}", stamp.run, stamp.mono_us),
            },
            label: "XRT NPU capture".into(),
            state: Capability::Available,
        }],
        metrics: vec![],
    };
    let mut b = Batch {
        provider: c.provider.clone(),
        provider_version: c.provider_version.clone(),
        generation: 1,
        sequence: 1,
        stamp,
        gap: true,
        samples: vec![],
    };
    let mut add =
        |id: &str, original: &str, unit: &str, class: Class, value: f64, semantics: &str| {
            let mut d = gauge(id, original, "AMD XRT xrt-smi examine");
            d.original_id = original.into();
            d.original_unit = unit.into();
            d.unit = unit.into();
            d.device = "npu".into();
            d.taxonomy = "npu".into();
            d.class = class;
            d.semantics = semantics.into();
            d.description = semantics.into();
            d.verification = Verification::Recorded;
            c.metrics.push(d);
            b.samples.push(reading(id, Value::Gauge(value)));
        };
    if let Some(v) = watts {
        add(
            "platform.power",
            "platform.Estimated Power",
            "Watts",
            Class::Modeled,
            v,
            "Vendor estimate. Estimator and averaging window unspecified.",
        );
    }
    if let Some(v) = memory {
        add(
            "aie.memory",
            "aie-partitions.Total Memory Usage",
            "MB",
            Class::DriverReport,
            v,
            "XRT reported memory, original MB convention.",
        );
    }
    if contexts > 0 && memory.is_some() {
        add(
            "aie.contexts",
            "aie-partitions.Ctx ID",
            "rows",
            Class::Derived,
            contexts.into(),
            "Count of numeric context rows in one report.",
        );
        add(
            "aie.submissions",
            "aie-partitions.Submissions",
            "submissions",
            Class::Derived,
            submissions as f64,
            "Sum over current context rows. May decrease with churn. No inference count or rate.",
        );
    }
    if c.metrics.is_empty() {
        return Err(Fault::Unsupported);
    }
    let mut t = Tape::new("xrt", c.clone())?;
    t.record("xrt", &c, &b)?;
    t.finish("xrt")?;
    Ok(t)
}

#[test]
fn private_columns_excluded_and_ambiguous_reports_rejected() {
    let stamp = Stamp {
        boot: "test".into(),
        run: "r".into(),
        mono_us: 10,
        utc_us: 12,
    };
    let text="[0000:01:00.0] : NPU Example\nTotal Memory Usage: 100 MB\n|PID|Ctx ID|Submissions|Migrations|Err|Priority|\n|24728|8|99|0|0|Normal|\n|private.exe|Running|55|0||N/A|\n";
    let bytes = import(text, stamp.clone()).unwrap().encode().unwrap();
    Tape::decode(&bytes).unwrap();
    let raw = String::from_utf8(bytes).unwrap();
    assert!(!raw.contains("private.exe") && !raw.contains("24728") && !raw.contains("0000:01"));
    assert!(raw.contains("aie.submissions") && raw.contains("99.0"));
    assert!(import(&text.repeat(2), stamp.clone()).is_err());
    assert!(import(
        "[0] : NPU Example\nEstimated Power : NaN Watts",
        stamp.clone()
    )
    .is_err());
    assert!(import(&"x".repeat(MAX_REPORT + 1), stamp).is_err());
}
