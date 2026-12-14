use super::*;

// The release's normal and --v2_metrics headers differ, even for the same unit.
// Keep their native spellings and quantities. Never infer absent columns.
const FIELDS: &[(&str, &str, &str)] = &[
    ("Application", "text", "Process module basename"),
    (
        "ProcessID",
        "id",
        "ETW process ID scoped to the pinned process lifetime",
    ),
    ("SwapChainAddress", "id", "Process-local swap chain address"),
    ("PresentRuntime", "text", "Present API runtime"),
    (
        "SyncInterval",
        "integer",
        "Requested sync interval before driver overrides",
    ),
    ("PresentFlags", "integer", "Present flags bit mask"),
    (
        "VidPnSourceId",
        "id",
        "Reported video present source, local to adapter",
    ),
    ("LayerIndex", "id", "Display layer within source"),
    (
        "PresentId",
        "id",
        "Present identifier within source and layer",
    ),
    ("AllowsTearing", "bool", "Partial display permitted"),
    ("PresentMode", "text", "PresentMon presentation path"),
    (
        "FrameType",
        "text",
        "Reported frame type, instrumentation dependent",
    ),
    ("HybridPresent", "bool", "Reported cross-adapter copy"),
    ("TimeInQPC", "ticks", "Present QPC timestamp"),
    ("CPUStartQPC", "ticks", "CPU start QPC timestamp"),
    (
        "MsBetweenSimulationStart",
        "ms",
        "Successive simulation starts",
    ),
    ("MsBetweenPresents", "ms", "Successive Present calls"),
    ("MsBetweenDisplayChange", "ms", "Previous display interval"),
    ("MsInPresentAPI", "ms", "Duration inside Present"),
    ("MsRenderPresentLatency", "ms", "Present to GPU completion"),
    (
        "MsUntilDisplayed",
        "ms",
        "Present to software display event",
    ),
    (
        "MsPCLatency",
        "ms",
        "Instrumented PC input to display submission",
    ),
    ("MsBetweenAppStart", "ms", "CPU start to next CPU start"),
    ("MsCPUBusy", "ms", "CPU start to presentation"),
    ("MsCPUWait", "ms", "CPU wait before next start"),
    ("MsGPULatency", "ms", "CPU start to GPU start"),
    ("MsGPUTime", "ms", "GPU busy plus wait"),
    (
        "MsGPUBusy",
        "ms",
        "At least one engine executing target work",
    ),
    ("MsGPUWait", "ms", "GPU idle within frame GPU time"),
    ("MsVideoBusy", "ms", "Video engine activity"),
    ("MsAnimationError", "ms", "Signed animation pacing error"),
    ("AnimationTime", "ms", "Animation start relative to trace"),
    ("MsFlipDelay", "ms", "Flip delay reported by PresentMon"),
    (
        "MsAllInputToPhotonLatency",
        "ms",
        "Attributed first input to software display event",
    ),
    (
        "MsClickToPhotonLatency",
        "ms",
        "Attributed first click to software display event",
    ),
    (
        "MsInstrumentedLatency",
        "ms",
        "Instrumented frame start to software display event",
    ),
    ("FrameTime", "ms", "v2 CPU frame duration"),
    ("CPUBusy", "ms", "v2 CPU start to presentation"),
    ("CPUWait", "ms", "v2 CPU wait before next start"),
    ("GPULatency", "ms", "v2 CPU start to GPU start"),
    ("GPUTime", "ms", "v2 GPU busy plus wait"),
    (
        "GPUBusy",
        "ms",
        "v2 at least one engine executing target work",
    ),
    ("GPUWait", "ms", "v2 GPU idle within frame GPU time"),
    ("VideoBusy", "ms", "v2 Video engine activity"),
    (
        "DisplayLatency",
        "ms",
        "v2 CPU start to software display event",
    ),
    (
        "DisplayedTime",
        "ms",
        "v2 duration on display, NA if undisplayed",
    ),
    ("AnimationError", "ms", "v2 signed animation pacing error"),
    (
        "AllInputToPhotonLatency",
        "ms",
        "v2 attributed first input to software display event",
    ),
    (
        "ClickToPhotonLatency",
        "ms",
        "v2 attributed first click to software display event",
    ),
    (
        "InstrumentedLatency",
        "ms",
        "v2 instrumented start to software display event",
    ),
];

pub fn parse_header(header: &str) -> Result<Vec<String>, Fault> {
    if header.len() > MAX_LINE {
        return Err(Fault::Exhausted);
    }
    let mut cols = Vec::new();
    for c in header.trim_start_matches('\u{feff}').trim_end().split(',') {
        if !FIELDS.iter().any(|f| f.0 == c) || cols.iter().any(|x| x == c) {
            return Err(Fault::Incompatible);
        }
        cols.push(c.to_owned());
    }
    let has = |s: &str| cols.iter().any(|x| x == s);
    if ![
        "Application",
        "ProcessID",
        "SwapChainAddress",
        "CPUStartQPC",
    ]
    .iter()
    .all(|c| has(c))
        || has("FrameTime") == has("MsBetweenPresents")
        || (has("MsBetweenPresents") && !has("TimeInQPC"))
    {
        return Err(Fault::Incompatible);
    }
    Ok(cols)
}

pub fn descriptors(cols: &[String], device: &str, ev: Verification) -> Vec<Descriptor> {
    FIELDS
        .iter()
        .map(|&(field, unit, meaning)| {
            let present = cols.iter().any(|c| c == field);
            Descriptor {
                id: field.into(),
                original_id: field.into(),
                device: device.into(),
                taxonomy: "graphics.frame".into(),
                semantics: format!("Per PresentMon row within task and swap chain. {meaning}"),
                name: field.into(),
                description: meaning.into(),
                source: "PresentMon 2.6.1 console / Windows ETW".into(),
                kind: match unit {
                    "ms" | "integer" => Kind::Gauge,
                    "bool" => Kind::Boolean,
                    _ => Kind::Enumeration,
                },
                unit: unit.into(),
                original_unit: unit.into(),
                class: if ev == Verification::Synthetic {
                    Class::Synthetic
                } else if unit == "ms" {
                    Class::Derived
                } else {
                    Class::OperatingSystem
                },
                verification: if present {
                    ev
                } else {
                    Verification::Unverified
                },
                state: if present {
                    Capability::Available
                } else {
                    Capability::Unsupported
                },
                cadence: Cadence {
                    // Host drain periods. ETW ingestion itself is event driven.
                    min_us: 1,
                    default_us: 1000,
                    max_us: 100_000,
                    stale_us: STALE_US,
                },
            }
        })
        .collect()
}

fn value(field: &str, v: &str) -> Result<Value, Fault> {
    if v.len() > 128 || v.is_empty() || v.chars().any(char::is_control) {
        return Err(Fault::Invalid);
    }
    match field {
        "Application" | "PresentMode" | "PresentRuntime" | "FrameType" => {
            if v.contains(['\\', '/']) || (field == "Application" && v.contains(':')) {
                return Err(Fault::Invalid);
            }
            Ok(Value::Enumeration(v.into()))
        }
        "SwapChainAddress" => {
            u64::from_str_radix(v.strip_prefix("0x").ok_or(Fault::Invalid)?, 16)
                .map_err(|_| Fault::Invalid)?;
            Ok(Value::Enumeration(v.into()))
        }
        "ProcessID" | "VidPnSourceId" | "LayerIndex" | "PresentId" | "CPUStartQPC"
        | "TimeInQPC" => {
            v.parse::<u64>().map_err(|_| Fault::Invalid)?;
            Ok(Value::Enumeration(v.into()))
        }
        "HybridPresent" | "AllowsTearing" => match v {
            "0" => Ok(Value::Boolean(false)),
            "1" => Ok(Value::Boolean(true)),
            _ => Err(Fault::Invalid),
        },
        "SyncInterval" | "PresentFlags" => v
            .parse::<i64>()
            .ok()
            .filter(|i| i.unsigned_abs() <= u32::MAX as u64)
            .map(|i| Value::Gauge(i as f64))
            .ok_or(Fault::Invalid),
        _ => v
            .parse::<f64>()
            .ok()
            .filter(|n| {
                n.is_finite()
                    && n.abs() <= MAX_SAFE_INTEGER as f64
                    && (*n >= 0. || field.contains("Animation"))
            })
            .map(Value::Gauge)
            .ok_or(Fault::Invalid),
    }
}

pub fn decode(
    cols: &[String],
    line: &str,
    pid: u32,
    selected: &HashSet<String>,
) -> Result<Vec<Sample>, Fault> {
    if line.len() > MAX_LINE {
        return Err(Fault::Exhausted);
    }
    let mut row = line.trim_end_matches(['\r', '\n']).split(',');
    let mut samples = Vec::with_capacity(selected.len());
    for field in cols {
        let v = row.next().ok_or(Fault::Invalid)?;
        if field == "ProcessID" && v.parse().ok() != Some(pid) {
            return Err(Fault::Conflict);
        }
        let (quality, value) = if v == "NA"
            && !matches!(
                field.as_str(),
                "Application" | "SwapChainAddress" | "TimeInQPC" | "CPUStartQPC"
            ) {
            (Quality::Missing, None)
        } else {
            (Quality::Good, Some(value(field, v)?))
        };
        if selected.contains(field) {
            samples.push(Sample {
                id: field.clone(),
                value,
                quality,
                age_us: 0,
                interval_us: 0,
                uncertainty: None,
            });
        }
    }
    if row.next().is_some() {
        return Err(Fault::Invalid);
    }
    Ok(samples)
}
