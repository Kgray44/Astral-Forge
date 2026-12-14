//! Bounded offline replay of a private native Phase 1 JSONL file through T0 and T7.
//! No direct opening of a user's store, identifiers or values on stdout.
use astral_echo::store::{Policy, Store, Tier};
use astral_sentinel::{hub::Hub, phase1, v1::*};
use std::{fs::File, io::Read};

fn main() -> Result<(), Fault> {
    let path = std::env::args_os().nth(1).ok_or(Fault::Invalid)?;
    let file = File::open(path).map_err(|_| Fault::Unavailable)?;
    if !file
        .metadata()
        .is_ok_and(|m| m.is_file() && m.len() <= 1 << 20)
    {
        return Err(Fault::Invalid);
    }
    let mut raw = Vec::new();
    file.take((1 << 20) + 1)
        .read_to_end(&mut raw)
        .map_err(|_| Fault::Failed)?;
    if raw.len() > 1 << 20 {
        return Err(Fault::Exhausted);
    }
    let text = std::str::from_utf8(&raw).map_err(|_| Fault::Invalid)?;
    let mut hub = Hub::new(64, 16 << 20)?;
    let mut db = Store::memory(Policy {
        mib: 8,
        ..Default::default()
    })?;
    let t = Cancellation::default();
    let mut expected = std::collections::BTreeMap::<i64, Vec<Batch>>::new();
    let (mut generation, mut native_gaps, mut imported_gaps, mut samples) = (1, 0, 0, 0);
    let mut classes_changed = 0;
    for (i, line) in text.lines().enumerate() {
        if i >= 64 {
            return Err(Fault::Exhausted);
        }
        let (mut cat, mut b) = phase1::decode(line.as_bytes(), "native-v1", generation)?;
        native_gaps += usize::from(b.gap);
        if let Ok(old) = hub.discover(&b.provider) {
            if old != &cat {
                classes_changed += old
                    .metrics
                    .iter()
                    .zip(&cat.metrics)
                    .filter(|(a, b)| a.id == b.id && a.class != b.class)
                    .count();
                generation += 1;
                cat.generation = generation;
                b.generation = generation;
            }
        }
        hub.register(cat.clone())?;
        let cursor = hub.ingest(b.clone())?;
        let (_, stored) = hub.evidence(cursor).ok_or(Fault::Invalid)?;
        imported_gaps += usize::from(stored.gap);
        if stored.samples != b.samples || stored.stamp != b.stamp {
            return Err(Fault::Invalid);
        }
        let stream = db.append(&cat, std::slice::from_ref(stored), Tier::Raw, &t)?;
        samples += b.samples.len();
        expected.entry(stream).or_default().push(stored.clone());
    }
    if expected.is_empty() {
        return Err(Fault::Invalid);
    }
    for (id, batches) in &expected {
        let w = Window {
            run: batches[0].stamp.run.clone(),
            provider: Some(batches[0].provider.clone()),
            from_us: 0,
            through_us: MAX_SAFE_INTEGER,
            after: 0,
            limit: 64,
        };
        let result = db.history(*id, &w, &t)?;
        if result.lost != 0
            || result.batches != *batches
            || Some(&db.catalog(*id)?) != hub.catalog_for(&batches[0])
        {
            return Err(Fault::Failed);
        }
    }
    let costs = db.costs()?;
    println!("batches={} samples={samples} generations={generation} changed_classes={classes_changed} native_gaps={native_gaps} imported_gaps={imported_gaps} sqlite_bytes={} rejected={} dropped={}",
        hub.retained().0,costs.database_bytes,costs.rejected,costs.dropped);
    Ok(())
}
