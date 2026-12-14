use super::*;
use rusqlite::Transaction;

pub const TEN: u64 = 10 * SECOND;
pub const MINUTE: u64 = 60 * SECOND;

fn summarize(
    tx: &Transaction<'_>,
    stream: i64,
    b: &Batch,
    width: u64,
    cutoff: u64,
    cancel: &Cancellation,
    encoder: &mut ZlibEncoder<Vec<u8>>,
) -> Result<()> {
    let mut read = tx
        .prepare_cached(
            "SELECT data,utc FROM summaries WHERE stream=? AND metric=? AND width=? AND bucket=?",
        )
        .map_err(db)?;
    let mut write=tx.prepare_cached("INSERT OR REPLACE INTO summaries(stream,metric,width,bucket,utc,data) VALUES(?,?,?,?,?,?)").map_err(db)?;
    for sample in &b.samples {
        cancel.check()?;
        let at = b
            .stamp
            .mono_us
            .checked_sub(sample.age_us)
            .ok_or(Fault::Invalid)?;
        let utc = b
            .stamp
            .utc_us
            .checked_sub(sample.age_us)
            .ok_or(Fault::Invalid)?;
        if utc < cutoff {
            continue;
        }
        let bucket = at / width * width;
        let previous: Option<(Vec<u8>, u64)> = read
            .query_row(params![stream, sample.id, width, bucket], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()
            .map_err(db)?;
        let (mut summary, latest) = match previous {
            Some((data, last)) => (decode::<Summary>(&data)?, last.max(utc)),
            None => (Summary::default(), utc),
        };
        summary.observe(sample, at, b.sequence, b.gap)?;
        write
            .execute(params![
                stream,
                sample.id,
                width,
                bucket,
                latest,
                pack_with(encoded(&summary)?, Codec::Zlib, Some(encoder))?
            ])
            .map_err(db)?;
    }
    Ok(())
}

#[derive(Debug, Default, Serialize)]
pub struct Progress {
    pub compacted: usize,
    pub expired: usize,
    pub removed_streams: usize,
}
impl Store {
    /// One bounded maintenance step. The caller supplies the UTC watermark,
    /// never a timestamp inferred from a provider. Retry until idle.
    pub fn maintain(&mut self, now: u64, cancel: &Cancellation) -> Result<Progress> {
        let start = Instant::now();
        let result = self.step(now, cancel);
        self.costs.maintenance.add(start.elapsed());
        result
    }
    fn step(&mut self, now: u64, cancel: &Cancellation) -> Result<Progress> {
        cancel.check()?;
        if now > MAX_SAFE_INTEGER {
            return Err(Fault::Invalid);
        }
        let p = self.policy;
        (self.admit)(p.reservation())?;
        let tx = self.conn.transaction().map_err(db)?;
        let mut out = Progress::default();
        for (width, keep) in [(TEN, p.ten_us), (MINUTE, p.minute_us)] {
            out.expired+=tx.execute("DELETE FROM summaries WHERE (stream,metric,width,bucket) IN
                (SELECT stream,metric,width,bucket FROM summaries WHERE width=? AND utc<? ORDER BY utc LIMIT 2048)",
                params![width,now.saturating_sub(keep)]).map_err(db)?;
        }
        for (tier, keep) in [(1, p.critical_us), (3, p.event_us)] {
            out.expired+=tx.execute("DELETE FROM frames WHERE cursor IN (SELECT cursor FROM frames WHERE tier=? AND utc<? ORDER BY utc LIMIT 32)",
                params![tier,now.saturating_sub(keep)]).map_err(db)?;
        }
        // Expire an entire recording together. Never present a partly evicted run as finished.
        let old:Option<String>=tx.query_row("SELECT id FROM recordings WHERE finished=-1 OR (utc>0 AND utc<?) ORDER BY utc LIMIT 1",
            [now.saturating_sub(p.benchmark_us)],|r|r.get(0)).optional().map_err(db)?;
        if let Some(id) = old {
            tx.execute("UPDATE recordings SET finished=-1 WHERE id=?", [&id])
                .map_err(db)?;
            out.expired+=tx.execute("DELETE FROM frames WHERE cursor IN (SELECT cursor FROM streams JOIN frames ON frames.stream=streams.id WHERE recording=? LIMIT 32)",[&id]).map_err(db)?;
            out.expired+=tx.execute("DELETE FROM recordings WHERE id=? AND NOT EXISTS(SELECT 1 FROM streams JOIN frames ON frames.stream=streams.id WHERE recording=?)",params![id,id]).map_err(db)?;
        }
        let mut budget = MAX_FRAME;
        let mut encoder = None;
        let mut samples = 0;
        for _ in 0..32 {
            cancel.check()?;
            let next:Option<(i64,i64,Vec<u8>)>=tx.query_row("SELECT cursor,stream,payload FROM frames WHERE tier=0 AND utc<? ORDER BY utc LIMIT 1",
                [now.saturating_sub(p.raw_us)],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(db)?;
            let Some((cursor, stream, data)) = next else {
                break;
            };
            let bytes = raw_size(&data)?;
            if bytes > budget {
                break;
            }
            budget -= bytes;
            let mut batch: Batch = decode(&data)?;
            let epoch = self.epochs.get(&tx, stream)?;
            epoch.index.check(&epoch.catalog, &batch)?;
            samples += batch.samples.len();
            if samples > MAX_SERIES {
                break;
            }
            for (width, keep) in [(TEN, p.ten_us), (MINUTE, p.minute_us)] {
                let z = encoder
                    .get_or_insert_with(|| ZlibEncoder::new(Vec::new(), Compression::new(3)));
                summarize(
                    &tx,
                    stream,
                    &batch,
                    width,
                    now.saturating_sub(keep),
                    cancel,
                    z,
                )?;
            }
            batch.samples.retain(|s| {
                matches!(s.value, Some(Value::Event(_)))
                    && batch.stamp.utc_us - s.age_us >= now.saturating_sub(p.event_us)
            });
            if batch.samples.is_empty() {
                tx.execute("DELETE FROM frames WHERE cursor=?", [cursor])
                    .map_err(db)?;
            } else {
                batch.gap = true;
                tx.execute(
                    "UPDATE frames SET tier=3,payload=? WHERE cursor=?",
                    params![pack(encoded(&batch)?, p.codec)?, cursor],
                )
                .map_err(db)?;
            }
            out.compacted += 1;
        }
        out.removed_streams=tx.execute("DELETE FROM streams WHERE id IN (SELECT id FROM streams s WHERE NOT EXISTS
          (SELECT 1 FROM frames WHERE stream=s.id) AND NOT EXISTS(SELECT 1 FROM summaries WHERE stream=s.id) LIMIT 32)",[]).map_err(db)?;
        cancel.check()?;
        tx.commit().map_err(db)?;
        Ok(out)
    }

    /// Inclusive range of intersecting monotonic buckets, always whole buckets.
    pub fn summaries(
        &mut self,
        stream: i64,
        metric: &str,
        width: u64,
        from: u64,
        through: u64,
        limit: u16,
    ) -> Result<Vec<(u64, Summary)>> {
        if !matches!(width, TEN | MINUTE)
            || from > through
            || through > MAX_SAFE_INTEGER
            || !(1..=256).contains(&limit)
        {
            return Err(Fault::Invalid);
        }
        let start = Instant::now();
        let mut stmt=self.conn.prepare("SELECT bucket,data FROM summaries WHERE stream=? AND metric=? AND width=? AND bucket BETWEEN ? AND ? ORDER BY bucket LIMIT ?").map_err(db)?;
        let mut rows = stmt
            .query(params![
                stream,
                metric,
                width,
                from / width * width,
                through,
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
            results.push((row.get(0).map_err(db)?, decode(&data)?));
        }
        self.costs.queries.add(start.elapsed());
        Ok(results)
    }
}
