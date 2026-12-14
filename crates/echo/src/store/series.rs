//! Bounded UTC projection for a selected dashboard lane. Preserve original
//! stamps, raw units and identity boundaries. No resampling or clock fitting.
use super::*;
#[derive(Serialize)]
pub struct Epoch {
    pub catalog: Catalog,
    pub batches: Vec<Batch>,
}
#[derive(Serialize, Default)]
pub struct SeriesPage {
    pub epochs: Vec<Epoch>,
    pub truncated: bool,
}
impl Store {
    /// UTC selects receipt windows (as in the legacy desktop). Event occurrence
    /// time remains the stamp minus age, including for a late event.
    pub fn series_utc(
        &mut self,
        provider: &str,
        metric: &str,
        start: u64,
        end: u64,
        cancel: &Cancellation,
    ) -> Result<SeriesPage> {
        if start >= end
            || end > MAX_SAFE_INTEGER
            || end - start > 300 * SECOND
            || [provider, metric]
                .iter()
                .any(|s| s.is_empty() || s.len() > 512 || s.chars().any(char::is_control))
        {
            return Err(Fault::Invalid);
        }
        cancel.check()?;
        let timer = Instant::now();
        let mut out = SeriesPage::default();
        let mut stmt=self.conn.prepare(
            "SELECT f.stream,f.payload,s.boot,s.run,f.utc FROM frames f JOIN streams s ON s.id=f.stream
             WHERE f.tier=0 AND f.utc BETWEEN ?1 AND ?2 AND s.provider=?3 AND s.recording=''
             ORDER BY f.utc DESC,f.cursor DESC LIMIT 513").map_err(db)?;
        let mut rows = stmt.query(params![start, end, provider]).map_err(db)?;
        let mut previous = None;
        let mut bytes = 0;
        let mut epoch = None;
        let mut count = 0;
        while let Some(r) = rows.next().map_err(db)? {
            cancel.check()?;
            let stream: i64 = r.get(0).map_err(db)?;
            let data: Vec<u8> = r.get(1).map_err(db)?;
            bytes += raw_size(&data)?;
            count += 1;
            if count > 512 || bytes > 16 * MIB as usize {
                out.truncated = true;
                break;
            }
            if previous != Some(stream) {
                if out.epochs.len() >= 64 {
                    out.truncated = true;
                    break;
                }
                let mut c = self.catalog(stream)?;
                if c.provider != provider {
                    return Err(Fault::Invalid);
                }
                c.metrics.retain(|m| m.id == metric);
                previous = Some(stream);
                epoch = if let Some(m) = c.metrics.first() {
                    c.devices.retain(|d| d.local_id == m.device);
                    let index = c.validate()?;
                    out.epochs.push(Epoch {
                        catalog: c,
                        batches: vec![],
                    });
                    Some(index)
                } else {
                    None
                };
            }
            if let (Some(index), Some(group)) = (&epoch, out.epochs.last_mut()) {
                let mut b: Batch = decode(&data)?;
                if b.stamp.boot != r.get::<_, String>(2).map_err(db)?
                    || b.stamp.run != r.get::<_, String>(3).map_err(db)?
                    || b.stamp.utc_us != r.get::<_, u64>(4).map_err(db)?
                {
                    return Err(Fault::Invalid);
                }
                b.samples.retain(|s| s.id == metric);
                if !b.samples.is_empty() {
                    index.check(&group.catalog, &b)?;
                    group.batches.push(b);
                }
            }
        }
        out.epochs.reverse();
        for group in &mut out.epochs {
            group.batches.reverse();
        }
        encoded(&out)?;
        self.costs.queries.add(timer.elapsed());
        Ok(out)
    }
}
