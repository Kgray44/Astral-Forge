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
    pub summary_bytes: u64,
}
impl Store {
    pub fn reader(&self) -> Result<HistoryReader> {
        let path = self
            .conn
            .path()
            .filter(|s| !s.is_empty())
            .ok_or(Fault::Unsupported)?;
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
                != 2
        {
            return Err(Fault::Incompatible);
        }
        Ok(HistoryReader(Store {
            conn,
            policy: self.policy,
            admit: Box::new(|_| Err(Fault::Denied)),
            costs: Costs::default(),
            epochs: Default::default(),
        }))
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
        let (summaries, summary_bytes) =
            counts("SELECT count(*),coalesce(sum(length(data)),0) FROM summaries")?;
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
            summaries,
            summary_bytes,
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
    /// Consistent snapshot across pages. Bound the window, as a long snapshot can
    /// delay the single rollback-journal writer.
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
