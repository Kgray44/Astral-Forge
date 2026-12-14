use super::*;
use rusqlite::Transaction;

pub const TEN: u64 = 10 * SECOND;
pub const MINUTE: u64 = 60 * SECOND;

mod blocks;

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
            out.expired += blocks::expire(&tx, width, now.saturating_sub(keep), cancel)?;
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
        let mut frames = Vec::new();
        let mut samples = 0;
        {
            let mut stmt = tx.prepare_cached(
                "SELECT cursor,stream,payload FROM frames WHERE tier=0 AND utc<? ORDER BY utc,cursor LIMIT 32",
            ).map_err(db)?;
            let mut rows = stmt.query([now.saturating_sub(p.raw_us)]).map_err(db)?;
            while let Some(row) = rows.next().map_err(db)? {
                cancel.check()?;
                let data: Vec<u8> = row.get(2).map_err(db)?;
                let bytes = raw_size(&data)?;
                if bytes > budget {
                    break;
                }
                budget -= bytes;
                let batch: Batch = decode(&data)?;
                samples += batch.samples.len();
                if samples > MAX_SERIES {
                    break;
                }
                frames.push((row.get(0).map_err(db)?, row.get(1).map_err(db)?, batch));
            }
        }
        blocks::fold(&tx, &mut self.epochs, &frames, now, p, cancel)?;
        for (cursor, _, mut batch) in frames {
            cancel.check()?;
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
          (SELECT 1 FROM frames WHERE stream=s.id) AND NOT EXISTS(SELECT 1 FROM summaries WHERE stream=s.id)
          AND NOT EXISTS(SELECT 1 FROM summary_blocks WHERE stream=s.id) LIMIT 32)",[]).map_err(db)?;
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
        let epoch = match self.epochs.get(&self.conn, stream) {
            Ok(epoch) => epoch,
            Err(Fault::Unavailable) => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        let Some(field) = epoch.fields.get(metric) else {
            return Ok(Vec::new());
        };
        let results = blocks::query(
            &self.conn,
            stream,
            metric,
            field.ordinal,
            width,
            (from, through),
            limit,
        )?;
        self.costs.queries.add(start.elapsed());
        Ok(results)
    }
}
