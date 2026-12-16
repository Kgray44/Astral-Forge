//! Shared worker and desktop recording decoder. No hardware acquisition.
use crate::{analysis::Analysis, NAME, VERSION_ID};
use astral_sentinel::{sdk::Tape, v1::*};
use serde::de::DeserializeOwned;
use std::{
    fs::File,
    io::{self, BufRead, BufReader, Read},
};

pub const CAP: usize = 64 * 1024 * 1024;
pub const MAX_RECORD: usize = 65536;
pub fn io_fault(e: io::Error) -> Fault {
    match e.kind() {
        io::ErrorKind::PermissionDenied => Fault::Denied,
        io::ErrorKind::AlreadyExists => Fault::Conflict,
        io::ErrorKind::NotFound => Fault::Unavailable,
        io::ErrorKind::StorageFull => Fault::Exhausted,
        _ => Fault::Failed,
    }
}

pub fn line(r: &mut impl BufRead, max: usize) -> Result<Option<String>, Fault> {
    let mut bytes = Vec::new();
    let n = r
        .take(max as u64 + 1)
        .read_until(b'\n', &mut bytes)
        .map_err(io_fault)?;
    if n == 0 {
        return Ok(None);
    }
    if n > max {
        return Err(Fault::Exhausted);
    }
    if bytes.pop() != Some(b'\n') {
        return Err(Fault::Disconnected);
    }
    if bytes.last() == Some(&b'\r') {
        bytes.pop();
    }
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|_| Fault::Invalid)
}

fn open<T: DeserializeOwned>(s: &str) -> Result<T, Fault> {
    serde_json::from_str::<Envelope<T>>(s)
        .map_err(|_| Fault::Invalid)?
        .open()
}

pub fn replay(
    path: &str,
    stats: &mut Analysis,
    export: Option<&str>,
) -> Result<Option<Vec<u8>>, Fault> {
    let file = File::open(path).map_err(io_fault)?;
    if file.metadata().map_err(io_fault)?.len() > CAP as u64 {
        return Err(Fault::Exhausted);
    }
    decode(
        BufReader::new(file.take(CAP as u64 + 1)),
        stats,
        export,
        None,
        |_| Ok(()),
    )
}

// The sequence reader parses the same bytes it hashed, without reopening a path.
pub(crate) fn decode(
    mut r: impl BufRead,
    stats: &mut Analysis,
    export: Option<&str>,
    task: Option<&Anchor>,
    mut observe: impl FnMut(&Batch) -> Result<(), Fault>,
) -> Result<Option<Vec<u8>>, Fault> {
    let cat: Catalog = open(&line(&mut r, MAX_RECORD)?.ok_or(Fault::Invalid)?)?;
    let index = cat.validate()?;
    if cat.provider != NAME || cat.provider_version != VERSION_ID || cat.devices.len() != 1 {
        return Err(Fault::Incompatible);
    }
    let Anchor::Task { boot, id, .. } = &cat.devices[0].anchor else {
        return Err(Fault::Invalid);
    };
    if task.is_some_and(|t| t != &cat.devices[0].anchor) {
        return Err(Fault::Conflict);
    }
    let ids: std::collections::HashMap<_, _> = cat
        .metrics
        .iter()
        .filter(|m| m.state == Capability::Available)
        .map(|m| (&m.id, &m.kind))
        .collect();
    let mut tape = export.map(|id| Tape::new(id, cat.clone())).transpose()?;
    let mut seq = 0;
    while let Some(s) = line(&mut r, MAX_RECORD)? {
        let batch: Batch = open(&s)?;
        index.check(&cat, &batch)?;
        seq += 1;
        if (task.is_some() && batch.gap)
            || batch.generation != cat.generation
            || batch.sequence != seq
            || &batch.stamp.boot != boot
            || batch.samples.len() != ids.len()
        {
            return Err(Fault::Invalid);
        }
        for sample in &batch.samples {
            let kind = ids.get(&sample.id).ok_or(Fault::Invalid)?;
            match (&sample.quality, &sample.value, kind) {
                (Quality::Good, Some(Value::Enumeration(v)), Kind::Enumeration)
                    if v.len() <= 128 && (sample.id != "ProcessID" || v == &id.to_string()) => {}
                (Quality::Good, Some(Value::Gauge(n)), Kind::Gauge)
                    if n.is_finite() && n.abs() <= MAX_SAFE_INTEGER as f64 => {}
                (Quality::Good, Some(Value::Boolean(_)), Kind::Boolean) => (),
                (Quality::Missing | Quality::Stale, None, _) => (),
                _ => return Err(Fault::Invalid),
            }
        }
        stats.push(&batch)?;
        observe(&batch)?;
        if let (Some(t), Some(id)) = (&mut tape, export) {
            // Explorer's offline Book also caps the total observation count.
            if seq * batch.samples.len() as u64 > 65_536 {
                return Err(Fault::Exhausted);
            }
            if batch.stamp.run != id {
                return Err(Fault::Conflict);
            }
            t.record(id, &cat, &batch)?;
        }
    }
    if let (Some(mut t), Some(id)) = (tape, export) {
        t.finish(id)?;
        let bytes = t.encode()?;
        Tape::decode(&bytes)?;
        return Ok(Some(bytes));
    }
    Ok(None)
}

#[test]
fn incompatible_and_unbounded_records_fail_closed() {
    assert!(matches!(
        open::<Stamp>(r#"{"version":2,"body":{"boot":"one","run":"one","mono_us":1,"utc_us":1}}"#),
        Err(Fault::Incompatible)
    ));
    assert_eq!(line(&mut &b"overlong\n"[..], 5), Err(Fault::Exhausted));
}
