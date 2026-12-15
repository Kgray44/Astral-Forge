//! SM2 packed, little endian. No user aliases, registry settings or SDK code.
use super::*;
pub(crate) const HEADER: usize = 44;
fn word(b: &[u8], i: usize) -> usize {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as usize
}
struct Layout {
    revision: usize,
    poll: u64,
    sensors: usize,
    ss: usize,
    ns: usize,
    readings: usize,
    rs: usize,
    nr: usize,
    end: usize,
}
fn layout(b: &[u8]) -> Result<Layout, Fault> {
    if b.len() < HEADER {
        return Err(Fault::Invalid);
    }
    match &b[..4] {
        b"HWiS" => (),
        b"DEAD" | b"DAED" => return Err(Fault::Disconnected),
        _ => return Err(Fault::Incompatible),
    }
    let (revision, sensors, ss, ns, readings, rs, nr) = (
        word(b, 8),
        word(b, 20),
        word(b, 24),
        word(b, 28),
        word(b, 32),
        word(b, 36),
        word(b, 40),
    );
    if word(b, 4) != 2 || !matches!((revision, ss, rs), (0 | 1, 264, 316) | (1, 392, 460)) {
        return Err(Fault::Incompatible);
    }
    if ns > MAX_SERIES || nr > MAX_SERIES / 4 || sensors > MAX_FRAME || readings > MAX_FRAME {
        return Err(Fault::Exhausted);
    }
    let end = readings + rs * nr;
    if sensors < HEADER || readings < sensors + ss * ns || end > MAX_FRAME {
        return Err(Fault::Invalid);
    }
    let poll = u64::from_le_bytes(b[12..20].try_into().unwrap())
        .checked_mul(1_000_000)
        .filter(|p| *p > 0 && *p <= MAX_SAFE_INTEGER)
        .ok_or(Fault::Invalid)?;
    Ok(Layout {
        revision,
        poll,
        sensors,
        ss,
        ns,
        readings,
        rs,
        nr,
        end,
    })
}
#[cfg(windows)]
pub(crate) fn size(b: &[u8]) -> Result<usize, Fault> {
    Ok(layout(b)?.end)
}

fn field(bytes: &[u8]) -> &[u8] {
    bytes.split(|b| *b == 0).next().unwrap_or_default()
}
fn label(bytes: &[u8]) -> String {
    let b = field(bytes);
    #[cfg(windows)]
    {
        super::windows::ansi(b)
    }
    #[cfg(not(windows))]
    {
        b.iter().map(|c| char::from(*c)).collect()
    }
}
pub(crate) fn decode(b: &[u8], boot: &str) -> Result<Snapshot, Fault> {
    let l = layout(b)?;
    if l.end > b.len() {
        return Err(Fault::Invalid);
    }
    let mut out = Snapshot::new(
        Source::Hwinfo,
        boot,
        &format!("SM2.{}", l.revision),
        "HWiNFO_SENS_SM2",
    );
    out.poll_us = Some(l.poll);
    // Retain the actual header second for cross-checking projected batch age.
    if let Ok(seconds) = u32::try_from(l.poll / 1_000_000) {
        out.diagnostics.insert("sm2_poll_utc_s".into(), seconds);
    }
    if l.revision == 1 && l.sensors >= 48 {
        out.diagnostics
            .insert("polling_period_raw".into(), word(b, 44) as u32);
    }
    for i in 0..l.ns {
        let p = l.sensors + i * l.ss;
        let sensor = &b[p..p + l.ss];
        let id = format!("{:08x}.{}", word(sensor, 0), word(sensor, 4));
        let name = label(&sensor[8..136]);
        out.device(
            &id,
            if name.is_empty() { &id } else { &name },
            DeviceKind::Sensor,
        )?;
    }
    for i in 0..l.nr {
        let p = l.readings + i * l.rs;
        let row = &b[p..p + l.rs];
        let ty = word(row, 0);
        let d = out
            .catalog
            .devices
            .get(word(row, 4))
            .ok_or(Fault::Invalid)?;
        let device = d.local_id.clone();
        let key = format!("{:08x}", word(row, 8));
        let name = label(&row[12..140]);
        let mut unit = label(&row[268..284]);
        if l.rs == 460 {
            if let Ok(u) = std::str::from_utf8(field(&row[444..460])) {
                if valid(u) {
                    unit = u.into()
                }
            }
        }
        let taxonomy = semantics::sm2(ty, &d.label, &name, &unit);
        let unit = if unit.is_empty() { "[no unit]" } else { &unit };
        for (j, stat) in ["current", "minimum", "maximum", "average"]
            .iter()
            .enumerate()
        {
            let offset = 284 + j * 8;
            let value = f64::from_le_bytes(row[offset..offset + 8].try_into().unwrap());
            let original = format!("{key}.{stat}");
            let desc = format!("HWiNFO SM2 type {ty}, {stat}, provider reset window for summaries");
            let q = if ty == 0 {
                Err(Quality::Unavailable)
            } else {
                Ok(Value::Gauge(value))
            };
            out.add(
                &device,
                &original,
                if name.is_empty() { &key } else { &name },
                unit,
                taxonomy,
                &desc,
                Class::Unspecified,
                Kind::Gauge,
                q,
            )?;
        }
    }
    Ok(out)
}
