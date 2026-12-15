use super::*;
use crate::track::{TimingModel, Track};
use rusqlite::OpenFlags;

/// A separate query-only SQLite connection to this Echo database. No migration,
/// second writer, implicit file creation or copy of the history.
pub struct HistoryReader(Store);

#[derive(Debug, Serialize)]
pub struct Layout {
    pub journal_mode: String,
    pub synchronous: u32,
    pub cache_size: i64,
    pub database_bytes: u64,
    pub reusable_bytes: u64,
    pub streams: u64,
    pub catalog_bytes: u64,
    pub frames: u64,
    pub frame_bytes: u64,
    pub summaries: u64,
    pub summary_records: u64,
    pub summary_bytes: u64,
}
impl Store {
    /// Retain DELETE for standalone use. The first concurrent reader needs
    /// a writer-authorized transition so its snapshot survives slow fsyncs.
    /// Call on the storage lane, on a private local filesystem.
    pub fn reader(&self) -> Result<HistoryReader> {
        let path = self
            .conn
            .path()
            .filter(|s| !s.is_empty())
            .ok_or(Fault::Unsupported)?;
        (self.admit)(self.policy.reservation())?;
        if self.wal.get().is_none() {
            // No dirty page spill during a transaction: at most one WAL frame
            // per database page on commit. Readers keep a separate cache.
            self.conn
                .execute_batch(
                    "PRAGMA synchronous=FULL; PRAGMA cache_spill=OFF;
                     PRAGMA journal_size_limit=1048576; PRAGMA wal_autocheckpoint=256;",
                )
                .map_err(db)?;
            let mode: String = self
                .conn
                .query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))
                .map_err(db)?;
            if mode != "wal" {
                return Err(Fault::Unsupported);
            }
            self.wal
                .set(std::path::PathBuf::from(format!("{path}-wal")))
                .map_err(|_| Fault::Conflict)?;
            // Initialize the shared memory index with the writer before
            // handing a read-only connection to another thread.
            self.conn
                .query_row("SELECT count(*) FROM sqlite_schema", [], |_| Ok(()))
                .map_err(db)?;
        }
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(db)?;
        conn.busy_timeout(Duration::from_millis(250)).map_err(db)?;
        conn.set_limit(Limit::SQLITE_LIMIT_LENGTH, (MAX_FRAME * 2) as i32)
            .map_err(db)?;
        conn.execute_batch(
            "PRAGMA query_only=ON; PRAGMA trusted_schema=OFF;
          PRAGMA cache_size=-2048; PRAGMA temp_store=MEMORY;",
        )
        .map_err(db)?;
        if conn
            .pragma_query_value(None, "application_id", |r| r.get::<_, i32>(0))
            .map_err(db)?
            != APP
            || conn
                .pragma_query_value(None, "user_version", |r| r.get::<_, i32>(0))
                .map_err(db)?
                != SCHEMA
        {
            return Err(Fault::Incompatible);
        }
        Ok(HistoryReader(Store {
            conn,
            policy: self.policy,
            admit: Box::new(|_| Err(Fault::Denied)),
            costs: Costs::default(),
            epochs: Default::default(),
            wal: Default::default(),
        }))
    }
    /// A passive checkpoint can be pinned by a snapshot. Bound the next
    /// append even then. The threshold is a pre-write watermark, not a
    /// post-commit file limit. Never unlink sidecars or expire live history.
    pub(super) fn prepare_write(&self) -> Result<()> {
        (self.admit)(self.policy.reservation())?;
        let Some(path) = self.wal.get() else {
            return Ok(());
        };
        let bytes = match path.metadata() {
            Ok(info) => info.len(),
            Err(e) if e.kind() == io::ErrorKind::NotFound => 0,
            Err(_) => return Err(Fault::Unavailable),
        };
        if bytes > (self.policy.mib * MIB / 2).min(4 * MIB) {
            let busy: i32 = self
                .conn
                .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get(0))
                .map_err(db)?;
            if busy != 0 {
                return Err(Fault::Exhausted);
            }
            (self.admit)(self.policy.reservation())?;
        }
        Ok(())
    }

    /// Accounting scan intended for qualification or idle use, never the sampling path.
    pub fn layout(&self) -> Result<Layout> {
        let counts = |sql| {
            self.conn
                .query_row(sql, [], |r| Ok((r.get::<_, u64>(0)?, r.get::<_, u64>(1)?)))
                .map_err(db)
        };
        let (database_bytes, reusable_bytes) = counts(
            "SELECT page_count*page_size,freelist_count*page_size
            FROM pragma_page_count,pragma_page_size,pragma_freelist_count",
        )?;
        let (streams, catalog_bytes) =
            counts("SELECT count(*),coalesce(sum(length(catalog)),0) FROM streams")?;
        let (frames, frame_bytes) =
            counts("SELECT count(*),coalesce(sum(length(payload)),0) FROM frames")?;
        let (legacy, legacy_bytes) =
            counts("SELECT count(*),coalesce(sum(length(data)),0) FROM summaries")?;
        let (members, block_bytes) = counts(
            "SELECT coalesce(sum(members),0),coalesce(sum(length(data)),0) FROM summary_blocks",
        )?;
        let blocks: u64 = self
            .conn
            .query_row("SELECT count(*) FROM summary_blocks", [], |r| r.get(0))
            .map_err(db)?;
        Ok(Layout {
            journal_mode: self
                .conn
                .pragma_query_value(None, "journal_mode", |r| r.get(0))
                .map_err(db)?,
            synchronous: self
                .conn
                .pragma_query_value(None, "synchronous", |r| r.get(0))
                .map_err(db)?,
            cache_size: self
                .conn
                .pragma_query_value(None, "cache_size", |r| r.get(0))
                .map_err(db)?,
            database_bytes,
            reusable_bytes,
            streams,
            catalog_bytes,
            frames,
            frame_bytes,
            summaries: legacy + members,
            summary_records: legacy + blocks,
            summary_bytes: legacy_bytes + block_bytes,
        })
    }
}
impl HistoryReader {
    pub fn streams(&self, after: i64, limit: u16) -> Result<Vec<Stream>> {
        self.0.streams(after, limit)
    }
    pub fn catalog(&self, id: i64) -> Result<Catalog> {
        self.0.catalog(id)
    }
    pub fn costs(&self) -> Result<Costs> {
        self.0.costs()
    }
    pub fn history(&mut self, id: i64, w: &Window, cancel: &Cancellation) -> Result<Page> {
        self.0.history(id, w, cancel)
    }
    /// Project one dashboard lane from committed raw frames. The active
    /// frames statement pins the same SQLite snapshot for its catalog lookups.
    pub fn series_utc(
        &mut self,
        provider: &str,
        metric: &str,
        start: u64,
        end: u64,
        cancel: &Cancellation,
    ) -> Result<SeriesPage> {
        self.0.series_utc(provider, metric, start, end, cancel)
    }
    pub fn summaries(
        &mut self,
        id: i64,
        metric: &str,
        width: u64,
        from: u64,
        through: u64,
        limit: u16,
    ) -> Result<Vec<(u64, Summary)>> {
        self.0.summaries(id, metric, width, from, through, limit)
    }
    /// Consistent snapshot across pages. Bound the window because a long
    /// snapshot can delay WAL checkpoints.
    pub fn track(
        &mut self,
        id: i64,
        metric: &str,
        w: &Window,
        timing: TimingModel,
        cancel: &Cancellation,
    ) -> Result<Track> {
        cancel.check()?;
        self.0.conn.execute_batch("BEGIN DEFERRED").map_err(db)?;
        let result = self.0.track(id, metric, w, timing, cancel);
        self.0.conn.execute_batch("ROLLBACK").map_err(db)?;
        result
    }
}
