//! Bounded data-only readers. Never open an untrusted database or run a vendor executable.
use super::*;
use std::collections::BTreeMap;

pub const MAX_INPUT: usize = 256 * 1024;
const TRACE_HEADER: &str =
    "activity,start,end,deviceId,contextId,streamId,correlationId,globalPid,bytes,copyKind";

/// The source machine metadata must come from the same capture. Never infer from the replay host.
pub struct Export<'a> {
    pub version: &'a str,
    pub capture_id: u64,
    pub data: &'a [u8],
}

impl Export<'_> {
    fn lines(&self) -> Result<std::str::Lines<'_>, Fault> {
        if self.data.len() > MAX_INPUT {
            return Err(Fault::Exhausted);
        }
        if self.capture_id == 0
            || self.version.len() > 32
            || !self
                .version
                .split('.')
                .all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        {
            return Err(Fault::Invalid);
        }
        let data = std::str::from_utf8(self.data).map_err(|_| Fault::Invalid)?;
        if data
            .bytes()
            .any(|b| !(b.is_ascii_graphic() || matches!(b, b' ' | b'\n' | b'\r')))
        {
            return Err(Fault::Invalid);
        }
        Ok(data.lines())
    }

    fn capture(
        &self,
        provider: &str,
        kind: DeviceKind,
        key: String,
        metrics: Vec<Descriptor>,
    ) -> Capture {
        let run = format!("{provider}-{}", self.capture_id);
        Capture {
            catalog: Catalog {
                provider: provider.into(),
                provider_version: env!("CARGO_PKG_VERSION").into(),
                generation: 1,
                modes: vec![Mode::OnDemand],
                dependencies: BTreeMap::from([(
                    format!("export-{}", self.version),
                    Capability::Available,
                )]),
                privileges: BTreeMap::new(),
                conflicts: vec![],
                devices: vec![Device {
                    local_id: "source".into(),
                    kind,
                    // Deliberately narrower than a boot. No join with a live device by ordinal.
                    anchor: Anchor::Boot {
                        boot: format!("archive-{run}"),
                        key: key.clone(),
                    },
                    label: key,
                    state: Capability::Available,
                }],
                metrics,
            },
            batches: Vec::new(),
            outcome: Ok(()),
        }
    }
}

fn append(
    result: &mut Capture,
    utc_us: u64,
    mono_us: u64,
    samples: Vec<Sample>,
) -> Result<(), Fault> {
    if result.batches.len() >= MAX_ROWS || mono_us > MAX_DURATION_US {
        return Err(Fault::Exhausted);
    }
    if utc_us == 0 || utc_us > MAX_SAFE_INTEGER {
        return Err(Fault::Invalid);
    }
    let Anchor::Boot { boot, .. } = &result.catalog.devices[0].anchor else {
        return Err(Fault::Invalid);
    };
    let stamp = Stamp {
        boot: boot.clone(),
        run: boot.strip_prefix("archive-").ok_or(Fault::Invalid)?.into(),
        mono_us,
        utc_us,
    };
    result.batches.push(batch(
        &result.catalog,
        result.batches.len() as u64 + 1,
        stamp,
        samples,
    ));
    Ok(())
}

fn recorded(id: &str, original: &str, source: String, semantics: &str) -> Descriptor {
    Descriptor {
        id: id.into(),
        original_id: original.into(),
        device: "source".into(),
        taxonomy: format!("profiling.{id}"),
        semantics: semantics.into(),
        name: original.into(),
        description: "External recording. Capture completeness and hardware are unverified.".into(),
        kind: Kind::Event,
        unit: "event".into(),
        original_unit: "event".into(),
        source,
        class: Class::DriverReport,
        state: Capability::Available,
        cadence: Cadence {
            min_us: 1,
            default_us: 1_000_000,
            max_us: MAX_DURATION_US,
            stale_us: MAX_DURATION_US,
        },
        verification: Verification::Recorded,
    }
}

fn number<T: std::str::FromStr>(s: &str) -> Result<T, Fault> {
    if !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Fault::Invalid);
    }
    s.parse().map_err(|_| Fault::Invalid)
}

/// Nsight Systems SQLite numeric projection. The caller supplies UTC at exported timestamp zero.
/// Preserve raw nanoseconds even for overlapping or sub-microsecond activities.
pub fn nsight(
    export: Export<'_>,
    zero_utc_us: u64,
    sm: u16,
    cancel: &Cancellation,
) -> Result<Capture, Fault> {
    cancel.check()?;
    if !(10..=999).contains(&sm) || !(1..=MAX_SAFE_INTEGER).contains(&zero_utc_us) {
        return Err(Fault::Invalid);
    }
    let mut lines = export.lines()?;
    if lines.next() != Some(TRACE_HEADER) {
        return Err(Fault::Incompatible);
    }
    let mut result = None;
    let mut scope = None;
    let mut previous = 0;
    for line in lines {
        cancel.check()?;
        if line.len() > 256 {
            return Err(Fault::Invalid);
        }
        let fields: Vec<_> = line.split(',').collect();
        let [kind, start, end, device, context, stream, corr, pid, bytes, copy] = fields[..] else {
            return Err(Fault::Invalid);
        };
        let (start, end) = (number::<u64>(start)?, number::<u64>(end)?);
        if start < previous || end <= start || end > MAX_DURATION_US * 1000 {
            return Err(Fault::Invalid);
        }
        previous = start;
        let (device, context, pid) = (
            number::<u32>(device)?,
            number::<u32>(context)?,
            number::<u64>(pid)?,
        );
        if pid == 0
            || pid > i64::MAX as u64
            || scope.is_some_and(|old| old != (device, context, pid))
        {
            return Err(Fault::Incompatible);
        }
        scope = Some((device, context, pid));
        let mut event = BTreeMap::from([
            ("start_ns".into(), start.to_string()),
            ("end_ns".into(), end.to_string()),
            ("duration_ns".into(), (end - start).to_string()),
            ("deviceId".into(), device.to_string()),
            ("contextId".into(), context.to_string()),
            ("streamId".into(), number::<u32>(stream)?.to_string()),
            ("correlationId".into(), number::<u32>(corr)?.to_string()),
        ]);
        let (id, original) = match kind {
            "kernel" if bytes.is_empty() && copy.is_empty() => {
                ("cuda.kernel", "CUPTI_ACTIVITY_KIND_KERNEL")
            }
            "memcpy" => {
                let n = number::<u64>(bytes)?;
                if n > i64::MAX as u64 {
                    return Err(Fault::Invalid);
                }
                event.insert("bytes".into(), n.to_string());
                event.insert("copyKind".into(), number::<u32>(copy)?.to_string());
                ("cuda.memcpy", "CUPTI_ACTIVITY_KIND_MEMCPY")
            }
            _ => return Err(Fault::Invalid),
        };
        let capture = result.get_or_insert_with(|| {
            export.capture(
                "t6.nsys",
                DeviceKind::Gpu,
                format!("sm_{sm} device {device} context {context}"),
                vec![],
            )
        });
        if !capture.catalog.metrics.iter().any(|m| m.id == id) {
            capture.catalog.metrics.push(recorded(id, original,
                format!("Nsight Systems {} SQLite {original} sm_{sm}", export.version),
                "One activity at start (floor us). end-start in ns. Overlap allowed. bytes in B and copyKind as exported for memcpy. No utilization estimate."));
        }
        append(
            capture,
            zero_utc_us + start / 1000,
            start / 1000,
            vec![sample(id, Value::Event(event), 0)],
        )?;
    }
    result.ok_or(Fault::Unavailable)
}

// PCM Date,Time is local civil time with millisecond precision. Require one explicit UTC offset.
// Reject repeated or backwards times, including an unresolved DST fold.
fn pcm_time(date: &str, clock: &str, offset_minutes: i16) -> Result<u64, Fault> {
    if date.len() != 10
        || clock.len() != 12
        || !date.is_ascii()
        || !clock.is_ascii()
        || &date[4..5] != "-"
        || &date[7..8] != "-"
        || &clock[2..3] != ":"
        || &clock[5..6] != ":"
        || &clock[8..9] != "."
        || !(-840..=840).contains(&offset_minutes)
    {
        return Err(Fault::Invalid);
    }
    let y: i64 = number(&date[..4])?;
    let m: usize = number(&date[5..7])?;
    let d: i64 = number(&date[8..])?;
    let hour: i64 = number(&clock[..2])?;
    let min: i64 = number(&clock[3..5])?;
    let sec: i64 = number(&clock[6..8])?;
    let ms: i64 = number(&clock[9..])?;
    let leap = |year: i64| year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let months = [
        31,
        28 + i64::from(leap(y)),
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if !(1971..=2254).contains(&y)
        || !(1..=12).contains(&m)
        || !(1..=months[m - 1]).contains(&d)
        || hour > 23
        || min > 59
        || sec > 59
    {
        return Err(Fault::Invalid);
    }
    let days = (y - 1970) * 365
        + (1970..y).filter(|&yr| leap(yr)).count() as i64
        + months[..m - 1].iter().sum::<i64>()
        + d
        - 1;
    let minutes = days * 1440 + hour * 60 + min - i64::from(offset_minutes);
    Ok((((minutes * 60 + sec) * 1000 + ms) * 1000) as u64)
}

/// Consume the reported System IPC only. Never reconstruct counts from PCM's formatted floats.
pub fn pcm(
    export: Export<'_>,
    vendor: &str,
    signature: u32,
    offset_minutes: i16,
    cancel: &Cancellation,
) -> Result<Capture, Fault> {
    cancel.check()?;
    if vendor != "GenuineIntel" || (signature >> 8) & 15 != 6 {
        return Err(Fault::Unsupported);
    }
    let mut lines = export.lines()?;
    let groups = lines.next().ok_or(Fault::Invalid)?;
    let labels = lines.next().ok_or(Fault::Invalid)?;
    let width = labels.split(',').count();
    if width > 4096
        || groups.split(',').count() != width
        || !groups.starts_with("System,System,System,System,System,")
        || !labels.starts_with("Date,Time,EXEC,IPC,FREQ,")
        || groups
            .split(',')
            .zip(labels.split(','))
            .filter(|pair| *pair == ("System", "IPC"))
            .count()
            != 1
    {
        return Err(Fault::Incompatible);
    }
    let cpu = format!("GenuineIntel-{signature:08x}");
    let mut metric = recorded("pcm.system.ipc", "System/IPC",
        format!("Intel PCM {} CSV {cpu} offset {offset_minutes} min", export.version),
        "PCM System IPC, instructions per active CPU cycle for the vendor interval ending at row time. Rounded vendor ratio. No counter duty or exact interval available.");
    metric.class = Class::Derived;
    metric.kind = Kind::Gauge;
    metric.unit = "instructions/cycle".into();
    metric.original_unit = "IPC".into();
    let mut capture = export.capture("t6.pcm", DeviceKind::System, cpu, vec![metric]);
    let mut first = None;
    let mut prev = 0;
    for line in lines {
        cancel.check()?;
        let mut cols = line.split(',');
        if cols.clone().count() != width {
            return Err(Fault::Invalid);
        }
        let utc = pcm_time(
            cols.next().ok_or(Fault::Invalid)?,
            cols.next().ok_or(Fault::Invalid)?,
            offset_minutes,
        )?;
        if utc <= prev {
            return Err(Fault::Invalid);
        }
        prev = utc;
        let ipc = cols.nth(1).ok_or(Fault::Invalid)?;
        let ratio: f64 = ipc.parse().map_err(|_| Fault::Invalid)?;
        if !ratio.is_finite()
            || ratio.is_sign_negative()
            || !ipc.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        {
            return Err(Fault::Invalid);
        }
        append(
            &mut capture,
            utc,
            utc - *first.get_or_insert(utc),
            vec![sample("pcm.system.ipc", Value::Gauge(ratio), 0)],
        )?;
    }
    first.ok_or(Fault::Unavailable)?;
    Ok(capture)
}
