//! Single-writer Echo history. Keys never alias Phase 1's millisecond store.
use crate::{
    runtime::{memory, Costs},
    summary::Summary,
    v1::*,
    workload::Environment,
};
use flate2::{bufread::ZlibDecoder, write::ZlibEncoder, Compression};
use rusqlite::{limits::Limit, params, Connection, ErrorCode, OptionalExtension};
use serde::{de::DeserializeOwned, Serialize};
use std::{
    collections::BTreeMap,
    io::{self, Read, Write},
    path::Path,
    time::{Duration, Instant},
};

pub use budget::StorageBudget;
pub use reader::{HistoryReader, Layout};

mod budget;
mod catalog;
mod reader;
#[cfg(test)]
mod recovery;
mod retention;
mod series;
pub use retention::{Progress, MINUTE, TEN};
pub use series::{Epoch, SeriesPage};
pub const SECOND: u64 = 1_000_000;
pub const DAY: u64 = 86_400 * SECOND;
const MIB: u64 = 1 << 20;
const APP: i32 = 1162037327;
const SCHEMA: i32 = 3;
type Result<T> = std::result::Result<T, Fault>;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Raw,
    Critical,
}
#[derive(Clone, Copy, Debug, Serialize, serde::Deserialize)]
pub enum Codec {
    Plain,
    Zlib,
}
#[derive(Clone, Copy, Debug, Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Policy {
    pub mib: u64,
    pub raw_us: u64,
    pub ten_us: u64,
    pub minute_us: u64,
    pub benchmark_us: u64,
    pub critical_us: u64,
    pub event_us: u64,
    pub codec: Codec,
}
impl Default for Policy {
    fn default() -> Self {
        Self {
            mib: 128,
            raw_us: 7 * DAY,
            ten_us: 30 * DAY,
            minute_us: 365 * DAY,
            benchmark_us: 365 * DAY,
            critical_us: MAX_SAFE_INTEGER,
            event_us: MAX_SAFE_INTEGER,
            codec: Codec::Zlib,
        }
    }
}
impl Policy {
    pub fn check(&self) -> Result<()> {
        if !(4..=4096).contains(&self.mib)
            || self.raw_us == 0
            || self.raw_us > self.ten_us
            || self.ten_us > self.minute_us
            || self.raw_us > self.event_us
            || self.benchmark_us == 0
            || self.critical_us == 0
            || [
                self.minute_us,
                self.event_us,
                self.benchmark_us,
                self.critical_us,
            ]
            .into_iter()
            .any(|us| us > MAX_SAFE_INTEGER)
        {
            return Err(Fault::Invalid);
        }
        Ok(())
    }
    /// Main file, journal or bounded WAL with checkpoint and header headroom.
    pub fn reservation(&self) -> u64 {
        (3 * self.mib.min(4096) + 8) * MIB
    }
}

fn db(e: rusqlite::Error) -> Fault {
    match e.sqlite_error_code() {
        Some(ErrorCode::DiskFull | ErrorCode::TooBig | ErrorCode::OutOfMemory) => Fault::Exhausted,
        Some(ErrorCode::PermissionDenied | ErrorCode::ReadOnly) => Fault::Denied,
        Some(ErrorCode::DatabaseLocked | ErrorCode::DatabaseBusy) => Fault::Timeout,
        Some(ErrorCode::ConstraintViolation) => Fault::Conflict,
        Some(ErrorCode::CannotOpen) => Fault::Unavailable,
        _ => Fault::Failed,
    }
}

struct Buffer(Vec<u8>);
impl Write for Buffer {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        if self.0.len() + b.len() > MAX_FRAME {
            return Err(io::ErrorKind::InvalidData.into());
        }
        self.0.extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
pub(crate) fn encoded(v: &impl Serialize) -> Result<Vec<u8>> {
    let mut buf = Buffer(Vec::new());
    serde_json::to_writer(&mut buf, v).map_err(|_| Fault::Exhausted)?;
    Ok(buf.0)
}
fn pack(raw: Vec<u8>, codec: Codec) -> Result<Vec<u8>> {
    pack_with(raw, codec, None)
}
fn pack_with(
    raw: Vec<u8>,
    codec: Codec,
    encoder: Option<&mut ZlibEncoder<Vec<u8>>>,
) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    data.push(VERSION as u8);
    data.extend_from_slice(&(raw.len() as u32).to_le_bytes());
    if matches!(codec, Codec::Zlib) && raw.len() >= 256 {
        data.push(0x81);
        data = if let Some(z) = encoder {
            // Each row remains a complete independent zlib stream. Reuse only
            // the compressor workspace across rows of one maintenance step.
            z.get_mut().extend_from_slice(&data);
            z.write_all(&raw).map_err(|_| Fault::Failed)?;
            z.reset(Vec::new()).map_err(|_| Fault::Failed)?
        } else {
            let mut z = ZlibEncoder::new(data, Compression::new(3));
            z.write_all(&raw).map_err(|_| Fault::Failed)?;
            z.finish().map_err(|_| Fault::Failed)?
        };
    } else {
        data.push(0x80);
        data.extend_from_slice(&raw);
    }
    let mut crc = flate2::Crc::new();
    crc.update(&data);
    data.extend_from_slice(&crc.sum().to_le_bytes());
    Ok(data)
}
fn raw_size(data: &[u8]) -> Result<usize> {
    if data.len() < 6 || data[0] != VERSION as u8 {
        return Err(Fault::Incompatible);
    }
    let n = u32::from_le_bytes(data[1..5].try_into().map_err(|_| Fault::Invalid)?) as usize;
    if n > MAX_FRAME {
        return Err(Fault::Exhausted);
    }
    Ok(n)
}
fn decode<T: DeserializeOwned>(data: &[u8]) -> Result<T> {
    let n = raw_size(data)?;
    // The high bit marks checksummed payloads. Retain support for the original codec tags.
    let data = if data[5] & 0x80 != 0 {
        if data.len() < 10 {
            return Err(Fault::Invalid);
        }
        let (body, trailer) = data.split_at(data.len() - 4);
        let mut crc = flate2::Crc::new();
        crc.update(body);
        if crc.sum().to_le_bytes() != trailer {
            return Err(Fault::Invalid);
        }
        body
    } else {
        data
    };
    let mut buf = Vec::new();
    let raw = match data[5] & 0x7f {
        0 => &data[6..],
        1 => {
            let mut z = ZlibDecoder::new(&data[6..]);
            (&mut z)
                .take(n as u64 + 1)
                .read_to_end(&mut buf)
                .map_err(|_| Fault::Invalid)?;
            if z.total_in() as usize != data.len() - 6 {
                return Err(Fault::Invalid);
            }
            &buf
        }
        _ => return Err(Fault::Incompatible),
    };
    if raw.len() != n {
        return Err(Fault::Invalid);
    }
    serde_json::from_slice(raw).map_err(|_| Fault::Invalid)
}

#[derive(Debug, Serialize)]
pub struct Stream {
    pub id: i64,
    pub boot: String,
    pub run: String,
    pub provider: String,
    pub generation: u64,
    pub recording: String,
}

pub struct Store {
    conn: Connection,
    policy: Policy,
    admit: Box<dyn Fn(u64) -> Result<()> + Send>,
    costs: Costs,
    epochs: catalog::Epochs,
    wal: std::cell::OnceCell<std::path::PathBuf>,
}

impl Store {
    pub fn memory(policy: Policy) -> Result<Self> {
        Self::init(
            Connection::open_in_memory().map_err(db)?,
            policy,
            Box::new(|_| Ok(())),
        )
    }
    /// Host checks its live storage lease on open and on each transaction.
    pub fn open(
        path: &Path,
        policy: Policy,
        lease: impl Fn(u64) -> Result<()> + Send + 'static,
    ) -> Result<Self> {
        StorageBudget {
            policy,
            ..Default::default()
        }
        .open(path, lease)
    }
    fn init(
        mut conn: Connection,
        policy: Policy,
        admit: Box<dyn Fn(u64) -> Result<()> + Send>,
    ) -> Result<Self> {
        policy.check()?;
        conn.busy_timeout(Duration::from_millis(250)).map_err(db)?;
        conn.set_limit(Limit::SQLITE_LIMIT_LENGTH, (MAX_FRAME * 2) as i32)
            .map_err(db)?;
        conn.execute_batch(
            "PRAGMA trusted_schema=OFF; PRAGMA foreign_keys=ON; PRAGMA cache_size=-2048;
            PRAGMA temp_store=MEMORY; PRAGMA secure_delete=ON;",
        )
        .map_err(db)?;
        let version: i32 = conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .map_err(db)?;
        let app: i32 = conn
            .pragma_query_value(None, "application_id", |r| r.get(0))
            .map_err(db)?;
        if version == 0 {
            if app != 0
                || conn
                    .query_row("SELECT EXISTS(SELECT 1 FROM sqlite_schema)", [], |r| {
                        r.get::<_, bool>(0)
                    })
                    .map_err(db)?
            {
                return Err(Fault::Incompatible);
            }
        } else if app != APP || !(1..=SCHEMA).contains(&version) {
            return Err(Fault::Incompatible);
        }
        let check: String = conn
            .query_row("PRAGMA quick_check(1)", [], |r| r.get(0))
            .map_err(db)?;
        if check != "ok" {
            return Err(Fault::Failed);
        }
        conn.execute_batch("PRAGMA journal_mode=DELETE; PRAGMA synchronous=FULL;")
            .map_err(db)?;
        let size: u64 = conn
            .pragma_query_value(None, "page_size", |r| r.get(0))
            .map_err(db)?;
        let pages = policy.mib * MIB / size;
        let actual: u64 = conn
            .query_row(&format!("PRAGMA max_page_count={pages}"), [], |r| r.get(0))
            .map_err(db)?;
        if actual > pages {
            return Err(Fault::Exhausted);
        }
        let tx = conn.transaction().map_err(db)?;
        if version == 0 {
            tx.execute_batch(include_str!("schema.sql")).map_err(db)?;
        }
        if version < 2 {
            tx.execute_batch(include_str!("rollup.sql")).map_err(db)?;
        }
        if version < 3 {
            tx.execute_batch(include_str!("blocks.sql")).map_err(db)?;
        }
        tx.commit().map_err(db)?;
        Ok(Self {
            conn,
            policy,
            admit,
            costs: Costs::default(),
            epochs: Default::default(),
            wal: Default::default(),
        })
    }

    pub fn costs(&self) -> Result<Costs> {
        let mut costs = self.costs.clone();
        costs.database_bytes = self
            .conn
            .query_row(
                "SELECT page_count*page_size FROM pragma_page_count,pragma_page_size",
                [],
                |r| r.get(0),
            )
            .map_err(db)?;
        (costs.resident_bytes, costs.peak_resident_bytes) = memory();
        Ok(costs)
    }
    pub fn time_provider<T>(&mut self, call: impl FnOnce() -> T) -> T {
        let t = Instant::now();
        let r = call();
        self.costs.provider.add(t.elapsed());
        r
    }
    pub fn time_delivery<T>(&mut self, call: impl FnOnce() -> T) -> T {
        let t = Instant::now();
        let r = call();
        self.costs.frontend.add(t.elapsed());
        r
    }
    pub fn append(
        &mut self,
        c: &Catalog,
        batches: &[Batch],
        tier: Tier,
        cancel: &Cancellation,
    ) -> Result<i64> {
        self.write(
            c,
            batches,
            match tier {
                Tier::Raw => 0,
                Tier::Critical => 1,
            },
            "",
            cancel,
        )
    }
    fn write(
        &mut self,
        c: &Catalog,
        batches: &[Batch],
        tier: i32,
        recording: &str,
        cancel: &Cancellation,
    ) -> Result<i64> {
        if batches.is_empty() || batches.len() > 64 {
            return Err(Fault::Invalid);
        }
        let start = Instant::now();
        let n = batches.iter().map(|b| b.samples.len() as u64).sum::<u64>();
        let result = self.insert(c, batches, tier, recording, cancel);
        self.costs.ingestion.add(start.elapsed());
        if result.is_ok() {
            self.costs.committed = self.costs.committed.saturating_add(n)
        } else {
            self.costs.rejected = self.costs.rejected.saturating_add(n)
        }
        result
    }
    fn insert(
        &mut self,
        c: &Catalog,
        batches: &[Batch],
        tier: i32,
        recording: &str,
        cancel: &Cancellation,
    ) -> Result<i64> {
        cancel.check()?;
        self.prepare_write()?;

        let first = &batches[0].stamp;
        let t = Instant::now();
        let tx = self.conn.transaction().map_err(db)?;
        if tier == 2 {
            tx.execute(
                "INSERT OR IGNORE INTO recordings(id) VALUES(?)",
                [recording],
            )
            .map_err(db)?;
            if tx
                .query_row(
                    "SELECT finished FROM recordings WHERE id=?",
                    [recording],
                    |r| r.get::<_, bool>(0),
                )
                .map_err(db)?
            {
                return Err(Fault::Conflict);
            }
        }
        let existing = tx
            .query_row(
                "SELECT id,last_seq,last_mono,last_utc FROM streams
             WHERE boot=? AND run=? AND provider=? AND generation=? AND recording=?",
                params![first.boot, first.run, c.provider, c.generation, recording],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, u64>(1)?,
                        r.get::<_, u64>(2)?,
                        r.get::<_, u64>(3)?,
                    ))
                },
            )
            .optional()
            .map_err(db)?;
        // Never cache an uncommitted stream ID. A rollback can reuse that ID.
        let pending;
        let (id, mut seq, mut mono, mut utc, epoch) = if let Some((id, seq, mono, utc)) = existing {
            let epoch = self.epochs.get(&tx, id)?;
            if &epoch.catalog != c {
                return Err(Fault::Conflict);
            }
            (id, seq, mono, utc, epoch)
        } else {
            let raw = encoded(c)?;
            pending = catalog::Epoch::new(c.clone(), raw.len())?;
            tx.execute("INSERT INTO streams(boot,run,provider,generation,recording,catalog) VALUES(?,?,?,?,?,?)",
                params![first.boot,first.run,c.provider,c.generation,recording,pack(raw,self.policy.codec)?]).map_err(db)?;
            (tx.last_insert_rowid(), 0, 0, 0, &pending)
        };
        let mut bytes = 0;
        for batch in batches {
            cancel.check()?;
            epoch.index.check(c, batch)?;
            if batch.stamp.boot != first.boot
                || batch.stamp.run != first.run
                || batch.sequence <= seq
                || batch.stamp.mono_us < mono
            {
                return Err(Fault::Conflict);
            }
            let mut b = batch.clone();
            b.gap |= seq == 0
                || b.sequence != seq + 1
                || (utc + b.stamp.mono_us - mono).abs_diff(b.stamp.utc_us) > 500_000;
            seq = b.sequence;
            mono = b.stamp.mono_us;
            utc = b.stamp.utc_us;
            let mut lo = mono;
            for s in &mut b.samples {
                lo = lo.min(mono - s.age_us);
                if s.value.is_some() && s.age_us >= epoch.fields[s.id.as_str()].stale_us {
                    s.expire(Quality::Stale)
                }
            }
            let raw = encoded(&b)?;
            bytes += raw.len();
            if bytes > MAX_FRAME {
                return Err(Fault::Exhausted);
            }
            let data = pack(raw, self.policy.codec)?;
            tx.execute(
                "INSERT INTO frames(stream,lo,hi,utc,tier,payload) VALUES(?,?,?,?,?,?)",
                params![id, lo, mono, utc, tier, data],
            )
            .map_err(db)?;
        }
        tx.execute(
            "UPDATE streams SET last_seq=?,last_mono=?,last_utc=? WHERE id=?",
            params![seq, mono, utc, id],
        )
        .map_err(db)?;
        if tier == 2 {
            tx.execute(
                "UPDATE recordings SET utc=max(utc,?) WHERE id=?",
                params![utc, recording],
            )
            .map_err(db)?;
        }
        cancel.check()?;
        tx.commit().map_err(db)?;
        self.costs.writes.add(t.elapsed());
        Ok(id)
    }

    pub fn streams(&self, after: i64, limit: u16) -> Result<Vec<Stream>> {
        if after < 0 || !(1..=256).contains(&limit) {
            return Err(Fault::Invalid);
        }
        let mut q=self.conn.prepare("SELECT id,boot,run,provider,generation,recording FROM streams WHERE id>? ORDER BY id LIMIT ?").map_err(db)?;
        let rows = q
            .query_map(params![after, limit], |r| {
                Ok(Stream {
                    id: r.get(0)?,
                    boot: r.get(1)?,
                    run: r.get(2)?,
                    provider: r.get(3)?,
                    generation: r.get(4)?,
                    recording: r.get(5)?,
                })
            })
            .map_err(db)?;
        rows.collect::<rusqlite::Result<_>>().map_err(db)
    }
    pub fn catalog(&self, id: i64) -> Result<Catalog> {
        let payload: Vec<u8> = self
            .conn
            .query_row("SELECT catalog FROM streams WHERE id=?", [id], |r| r.get(0))
            .optional()
            .map_err(db)?
            .ok_or(Fault::Unavailable)?;
        let c: Catalog = decode(&payload)?;
        c.validate()?;
        Ok(c)
    }
    // Internal projections still check stream existence and run on each page.
    pub(crate) fn cached_catalog(&mut self, id: i64) -> Result<&Catalog> {
        Ok(&self.epochs.get(&self.conn, id)?.catalog)
    }
    /// Sentinel history windows select batch stamps. Cursor is local to Echo.
    pub fn history(&mut self, id: i64, w: &Window, cancel: &Cancellation) -> Result<Page> {
        self.read_page(id, w, cancel, false)
    }
    pub(crate) fn read_page(
        &mut self,
        id: i64,
        w: &Window,
        cancel: &Cancellation,
        include_late: bool,
    ) -> Result<Page> {
        let t = Instant::now();
        let result = self.page(id, w, cancel, include_late);
        self.costs.queries.add(t.elapsed());
        result
    }
    fn page(
        &mut self,
        id: i64,
        w: &Window,
        cancel: &Cancellation,
        include_late: bool,
    ) -> Result<Page> {
        cancel.check()?;
        if !(1..=256).contains(&w.limit)
            || w.through_us < w.from_us
            || w.through_us > MAX_SAFE_INTEGER
            || w.after > MAX_SAFE_INTEGER
        {
            return Err(Fault::Invalid);
        }

        let (boot, run): (String, String) = self
            .conn
            .query_row("SELECT boot,run FROM streams WHERE id=?", [id], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()
            .map_err(db)?
            .ok_or(Fault::Unavailable)?;
        let epoch = self.epochs.get(&self.conn, id)?;
        let c = &epoch.catalog;
        if run != w.run || w.provider.as_ref().is_some_and(|p| p != &c.provider) {
            return Err(Fault::Incompatible);
        }
        let mut page = Page {
            cursor: w.after,
            lost: 0,
            batches: Vec::new(),
        };
        let mut bytes = 256;
        let mut q = self
            .conn
            .prepare(
                "SELECT cursor,payload FROM frames WHERE stream=?1
             AND hi>=max(?2,coalesce((SELECT hi FROM frames WHERE cursor=?4 AND stream=?1),0))
             AND hi<=?3 AND lo<=?6 AND cursor>?4 ORDER BY hi,cursor LIMIT ?5",
            )
            .map_err(db)?;
        let latest = if include_late {
            MAX_SAFE_INTEGER
        } else {
            w.through_us
        };
        let mut rows = q
            .query(params![
                id,
                w.from_us,
                latest,
                w.after,
                w.limit,
                w.through_us
            ])
            .map_err(db)?;
        while let Some(r) = rows.next().map_err(db)? {
            cancel.check()?;
            let data: Vec<u8> = r.get(1).map_err(db)?;
            bytes += raw_size(&data)? + 1;
            if bytes > MAX_FRAME {
                if page.batches.is_empty() {
                    return Err(Fault::Exhausted);
                }
                break;
            }
            let b: Batch = decode(&data)?;
            epoch.index.check(c, &b)?;
            if b.stamp.run != run || b.stamp.boot != boot {
                return Err(Fault::Invalid);
            }
            page.cursor = r.get(0).map_err(db)?;
            page.batches.push(b);
        }
        Ok(page)
    }
    pub fn begin(&mut self, id: &str, env: &Environment) -> Result<()> {
        recording_id(id)?;
        env.validate()?;
        self.prepare_write()?;
        let data = pack(encoded(env)?, self.policy.codec)?;
        self.conn
            .execute(
                "INSERT INTO recordings(id,metadata) VALUES(?,?)",
                params![id, data],
            )
            .map_err(db)?;
        Ok(())
    }
    pub fn recording(&self, id: &str) -> Result<(Option<Environment>, bool)> {
        recording_id(id)?;
        let (data, finished): (Option<Vec<u8>>, i32) = self
            .conn
            .query_row(
                "SELECT metadata,finished FROM recordings WHERE id=?",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(db)?
            .ok_or(Fault::Unavailable)?;
        if finished < 0 {
            return Err(Fault::Unavailable);
        }
        Ok((data.map(|d| decode(&d)).transpose()?, finished == 1))
    }
}
fn recording_id(id: &str) -> Result<()> {
    if id.is_empty()
        || id.len() > 128
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return Err(Fault::Invalid);
    }
    Ok(())
}
impl Recording for Store {
    fn record(&mut self, id: &str, c: &Catalog, b: &Batch) -> Result<()> {
        recording_id(id)?;
        self.write(c, std::slice::from_ref(b), 2, id, &Cancellation::default())?;
        Ok(())
    }
    fn finish(&mut self, id: &str) -> Result<()> {
        recording_id(id)?;
        self.prepare_write()?;
        let count=self.conn.execute("UPDATE recordings SET finished=1 WHERE id=? AND finished=0 AND EXISTS(SELECT 1 FROM streams WHERE recording=?)",params![id,id]).map_err(db)?;
        if count == 1 {
            Ok(())
        } else {
            Err(Fault::Conflict)
        }
    }
}
