//! Group nearby descriptors in a single immutable catalog. One blob per
//! (stream, width, descriptor chunk, monotonic bucket), independent member UTCs.
use super::*;
use std::collections::btree_map::Entry;

const LANES: usize = 32;
type Cells = BTreeMap<usize, (u64, Summary)>;
type Encoder = ZlibEncoder<Vec<u8>>;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Key {
    stream: i64,
    width: u64,
    chunk: usize,
    bucket: u64,
}

fn load(blob: &[u8], mask: u64) -> Result<Cells> {
    let cells: Cells = decode(blob)?;
    if cells.is_empty() || cells.keys().any(|&slot| slot >= LANES) || membership(&cells) != mask {
        return Err(Fault::Invalid);
    }
    Ok(cells)
}

fn membership(cells: &Cells) -> u64 {
    cells.keys().fold(0, |mask, &slot| mask | (1 << slot))
}

fn save(tx: &Transaction<'_>, key: Key, cells: &Cells, encoder: &mut Encoder) -> Result<()> {
    let oldest = cells
        .values()
        .map(|(utc, _)| *utc)
        .min()
        .ok_or(Fault::Invalid)?;
    let blob = pack_with(encoded(cells)?, Codec::Zlib, Some(encoder))?;
    tx.prepare_cached(
        "INSERT INTO summary_blocks(stream,width,chunk,bucket,oldest,mask,members,data)
         VALUES(?,?,?,?,?,?,?,?) ON CONFLICT(stream,width,chunk,bucket) DO UPDATE SET
         oldest=excluded.oldest,mask=excluded.mask,members=excluded.members,data=excluded.data",
    )
    .map_err(db)?
    .execute(params![
        key.stream,
        key.width,
        key.chunk,
        key.bucket,
        oldest,
        membership(cells),
        cells.len(),
        blob
    ])
    .map_err(db)?;
    Ok(())
}

struct Update<'a> {
    slot: usize,
    sample: &'a Sample,
    at: u64,
    utc: u64,
    sequence: u64,
    gap: bool,
}

/// Stage references only. At most MAX_SERIES observations per width, in the
/// original order for each cell. Decode, compress and write each block once.
pub(super) fn fold(
    tx: &Transaction<'_>,
    epochs: &mut catalog::Epochs,
    frames: &[(i64, i64, Batch)],
    now: u64,
    policy: Policy,
    cancel: &Cancellation,
) -> Result<()> {
    if frames.is_empty() {
        return Ok(());
    }
    let mut groups: BTreeMap<Key, Vec<Update<'_>>> = BTreeMap::new();
    for (_, stream, batch) in frames {
        let epoch = epochs.get(tx, *stream)?;
        epoch.index.check(&epoch.catalog, batch)?;
        for s in &batch.samples {
            cancel.check()?;
            let ordinal = epoch.fields[&s.id].ordinal;
            let at = batch.stamp.mono_us - s.age_us;
            let utc = batch.stamp.utc_us - s.age_us;
            for (width, keep) in [(TEN, policy.ten_us), (MINUTE, policy.minute_us)] {
                if utc < now.saturating_sub(keep) {
                    continue;
                }
                let key = Key {
                    stream: *stream,
                    width,
                    chunk: ordinal / LANES,
                    bucket: at / width * width,
                };
                groups.entry(key).or_default().push(Update {
                    slot: ordinal % LANES,
                    sample: s,
                    at,
                    utc,
                    sequence: batch.sequence,
                    gap: batch.gap,
                });
            }
        }
    }
    let legacy: bool = tx
        .query_row("SELECT EXISTS(SELECT 1 FROM summaries)", [], |r| r.get(0))
        .map_err(db)?;
    let mut take = tx.prepare_cached(
        "DELETE FROM summaries WHERE stream=? AND metric=? AND width=? AND bucket=? RETURNING data,utc",
    ).map_err(db)?;
    let mut read = tx.prepare_cached(
        "SELECT data,mask FROM summary_blocks WHERE stream=? AND width=? AND chunk=? AND bucket=?",
    ).map_err(db)?;
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::new(3));
    for (key, updates) in groups {
        cancel.check()?;
        let previous: Option<(Vec<u8>, u64)> = read
            .query_row(params![key.stream, key.width, key.chunk, key.bucket], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()
            .map_err(db)?;
        let mut cells = match previous {
            Some((data, mask)) => load(&data, mask)?,
            None => Cells::new(),
        };
        for u in updates {
            if let Entry::Vacant(slot) = cells.entry(u.slot) {
                let old: Option<(Vec<u8>, u64)> = if legacy {
                    take.query_row(
                        params![key.stream, u.sample.id, key.width, key.bucket],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()
                    .map_err(db)?
                } else {
                    None
                };
                slot.insert(match old {
                    Some((data, utc)) => (utc, decode(&data)?),
                    None => (u.utc, Summary::default()),
                });
            }
            let (latest, summary) = cells.get_mut(&u.slot).ok_or(Fault::Invalid)?;
            summary.observe(u.sample, u.at, u.sequence, u.gap)?;
            *latest = (*latest).max(u.utc);
        }
        save(tx, key, &cells, &mut encoder)?;
    }
    Ok(())
}

/// The secondary index locates the earliest member expiry. Never expire a
/// neighbor with a later timestamp. Budget partial rewrites as well as deletes.
pub(super) fn expire(
    tx: &Transaction<'_>,
    width: u64,
    cutoff: u64,
    cancel: &Cancellation,
) -> Result<usize> {
    let mut expired = 0;
    let mut budget = MAX_FRAME;
    let mut encoder = None;
    let mut next = tx
        .prepare_cached(
            "SELECT stream,chunk,bucket,data,mask FROM summary_blocks
         WHERE width=? AND oldest<? ORDER BY oldest LIMIT 1",
        )
        .map_err(db)?;
    for _ in 0..64 {
        cancel.check()?;
        let Some((key, data, mask)) = next
            .query_row(params![width, cutoff], |r| {
                let key = Key {
                    stream: r.get(0)?,
                    width,
                    chunk: r.get(1)?,
                    bucket: r.get(2)?,
                };
                Ok((key, r.get::<_, Vec<u8>>(3)?, r.get::<_, u64>(4)?))
            })
            .optional()
            .map_err(db)?
        else {
            break;
        };
        let bytes = raw_size(&data)?;
        if bytes > budget {
            break;
        }
        budget -= bytes;
        let mut cells = load(&data, mask)?;
        let before = cells.len();
        cells.retain(|_, (utc, _)| *utc >= cutoff);
        if before == cells.len() {
            return Err(Fault::Invalid);
        }
        expired += before - cells.len();
        if cells.is_empty() {
            tx.execute(
                "DELETE FROM summary_blocks WHERE stream=? AND width=? AND chunk=? AND bucket=?",
                params![key.stream, width, key.chunk, key.bucket],
            )
            .map_err(db)?;
        } else {
            let z =
                encoder.get_or_insert_with(|| ZlibEncoder::new(Vec::new(), Compression::new(3)));
            save(tx, key, &cells, z)?;
        }
    }
    Ok(expired)
}

pub(super) fn query(
    conn: &Connection,
    stream: i64,
    metric: &str,
    ordinal: usize,
    width: u64,
    bounds: (u64, u64),
    limit: u16,
) -> Result<Vec<(u64, Summary)>> {
    // A member is in exactly one representation, even during v2 conversion.
    // Apply membership before LIMIT so sparse lanes never lose later buckets.
    let mut stmt = conn
        .prepare_cached(
            "SELECT bucket,data,0 AS mask FROM summaries WHERE stream=?1 AND metric=?2 AND width=?3
         AND bucket BETWEEN ?4 AND ?5
         UNION ALL
         SELECT bucket,data,mask FROM summary_blocks WHERE stream=?1 AND chunk=?6 AND width=?3
         AND bucket BETWEEN ?4 AND ?5 AND (mask & ?7) != 0
         ORDER BY bucket LIMIT ?8",
        )
        .map_err(db)?;
    let slot = ordinal % LANES;
    let mut rows = stmt
        .query(params![
            stream,
            metric,
            width,
            bounds.0 / width * width,
            bounds.1,
            ordinal / LANES,
            1u64 << slot,
            limit
        ])
        .map_err(db)?;
    let mut size = 0;
    let mut results = Vec::new();
    while let Some(row) = rows.next().map_err(db)? {
        let data: Vec<u8> = row.get(1).map_err(db)?;
        size += raw_size(&data)?;
        if size > MAX_FRAME {
            break;
        }
        let mask: u64 = row.get(2).map_err(db)?;
        let summary = if mask == 0 {
            decode(&data)?
        } else {
            load(&data, mask)?.remove(&slot).ok_or(Fault::Invalid)?.1
        };
        results.push((row.get(0).map_err(db)?, summary));
    }
    Ok(results)
}
