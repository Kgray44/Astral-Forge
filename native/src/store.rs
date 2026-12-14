use crate::metrics::{now, Batch, Metric};
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use rusqlite::{params, Connection, Error, ErrorCode};
use serde::Serialize;
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    ptr::null_mut,
};
use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

type Result<T> = std::result::Result<T, String>;
const MIB: u64 = 1048576;
const FLOOR: u64 = 30 * 1024 * MIB;
const MAX_PAYLOAD: usize = 1024 * 1024;
const SCHEMA: i32 = 2;
pub const CHUNK: usize = 5;

#[derive(Clone, Copy)]
pub struct Limits {
    pub days: u64,
    pub mib: u64,
}
impl Limits {
    pub fn configured() -> Self {
        let read = |name, default, max| {
            std::env::var(name)
                .ok()
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(default)
                .clamp(1, max)
        };
        Self {
            days: read("ASTRAL_DAYS", 7, 365),
            mib: read("ASTRAL_MIB", 128, 4096).max(16),
        }
    }
}
fn room(free: u64, extra: u64) -> bool {
    free > FLOOR.saturating_add(extra)
}
pub fn volumes() -> Option<[u64; 2]> {
    let mut free = [0; 2];
    for (root, n) in [r"C:\", r"D:\"].iter().zip(&mut free) {
        let name: Vec<_> = root.encode_utf16().chain([0]).collect();
        if unsafe { GetDiskFreeSpaceExW(name.as_ptr(), n, null_mut(), null_mut()) } == 0 {
            return None;
        }
    }
    Some(free)
}
pub fn admitted(path: &Path) -> bool {
    let Some(volume) = path.to_str().and_then(|p| p.get(..3)) else {
        return false;
    };
    for root in [r"C:\", r"D:\", volume] {
        let name: Vec<u16> = root.encode_utf16().chain([0]).collect();
        let mut free = 0;
        if unsafe { GetDiskFreeSpaceExW(name.as_ptr(), &mut free, null_mut(), null_mut()) } == 0
            || !room(free, 64 * MIB)
        {
            return false;
        }
    }
    true
}
fn encode(batch: &[Batch], compressed: bool) -> Result<Vec<u8>> {
    let raw = serde_json::to_vec(batch).map_err(|_| "Serialization failed")?;
    if raw.len() > MAX_PAYLOAD {
        return Err("Batch too large".into());
    }
    if !compressed {
        return Ok(raw);
    }
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::new(3));
    encoder.write_all(&raw).map_err(|_| "Compression failed")?;
    encoder.finish().map_err(|_| "Compression failed".into())
}
fn decode(bytes: &[u8], codec: i32) -> Option<Vec<Batch>> {
    let mut buf = Vec::new();
    let raw = match codec {
        0 => bytes,
        1 => {
            ZlibDecoder::new(bytes)
                .take((MAX_PAYLOAD + 1) as u64)
                .read_to_end(&mut buf)
                .ok()?;
            &buf[..]
        }
        _ => return None,
    };
    if raw.len() > MAX_PAYLOAD {
        return None;
    }
    let frames: Vec<Batch> = serde_json::from_slice(raw).ok()?;
    (frames.len() <= CHUNK && frames.iter().all(|b| b.version == 1)).then_some(frames)
}
fn migrate(c: &mut Connection) -> rusqlite::Result<()> {
    let version: i32 = c.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if version > SCHEMA {
        return Err(Error::InvalidQuery);
    }
    let tx = c.transaction()?;
    if version == 0 {
        tx.execute_batch("CREATE TABLE chunks(id INTEGER PRIMARY KEY,lo INTEGER NOT NULL,hi INTEGER NOT NULL,payload BLOB NOT NULL);")?;
    }
    if version < 2 {
        tx.execute_batch(
            "ALTER TABLE chunks ADD COLUMN codec INTEGER NOT NULL DEFAULT 0;
            CREATE INDEX by_time ON chunks(hi,lo);
            PRAGMA user_version=2;",
        )?;
    }
    tx.commit()
}
fn open(path: &Path, limits: Limits) -> rusqlite::Result<Connection> {
    let mut c = Connection::open(path)?;
    c.busy_timeout(std::time::Duration::from_millis(350))?;
    let check: String = c.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
    if check != "ok" {
        return Err(Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CORRUPT),
            None,
        ));
    }
    c.execute_batch(
        "PRAGMA trusted_schema=OFF; PRAGMA journal_mode=DELETE; PRAGMA synchronous=FULL;
                     PRAGMA secure_delete=ON; PRAGMA cache_size=-2048; PRAGMA temp_store=MEMORY;",
    )?;
    let page: u64 = c.pragma_query_value(None, "page_size", |r| r.get(0))?;
    let pages = limits.mib * MIB / page;
    let actual: u64 = c.query_row(&format!("PRAGMA max_page_count={pages}"), [], |r| r.get(0))?;
    if actual > pages {
        return Err(Error::InvalidQuery);
    }
    migrate(&mut c)?;
    Ok(c)
}
pub struct Store {
    db: Connection,
    limits: Limits,
    pub isolated: bool,
}
impl Store {
    pub fn connect(path: &Path, limits: Limits) -> Result<Self> {
        if !admitted(path) {
            return Err("Storage reserve · history suspended".into());
        }
        Self::recover(path, limits)
    }
    /// Historical schema 1 used plain JSON. Open both formats without a DDL
    /// migration, journal mode change or recovery rename in the production host.
    pub fn legacy(path: &Path, limits: Limits) -> Result<Option<Self>> {
        if !path
            .try_exists()
            .map_err(|_| "Cannot inspect legacy history")?
        {
            return Ok(None);
        }
        let db = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|_| "Legacy history unavailable")?;
        db.execute_batch(
            "PRAGMA trusted_schema=OFF; PRAGMA query_only=ON; PRAGMA temp_store=MEMORY;",
        )
        .map_err(|_| "Legacy history unavailable")?;
        let version: i32 = db
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(|_| "Invalid history")?;
        if !(1..=SCHEMA).contains(&version) {
            return Err("Unsupported history version".into());
        }
        Ok(Some(Self {
            db,
            limits,
            isolated: false,
        }))
    }
    fn recover(path: &Path, limits: Limits) -> Result<Self> {
        std::fs::create_dir_all(path.parent().ok_or("Missing folder")?)
            .map_err(|_| "Folder unavailable")?;
        let mut isolated = false;
        let db = match open(path, limits) {
            Ok(c) => c,
            Err(Error::SqliteFailure(err, _))
                if matches!(
                    err.code,
                    ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase
                ) =>
            {
                // Never overwrite evidence or separate a database from a hot journal.
                if ["-journal", "-wal", "-shm"]
                    .iter()
                    .any(|suffix| sidecar(path, suffix).exists())
                {
                    return Err("Damaged journal · recovery required".into());
                }
                let quarantine = path.with_extension("quarantine");
                if quarantine.exists() {
                    return Err("Quarantine occupied · recovery required".into());
                }
                std::fs::rename(path, quarantine).map_err(|_| "Cannot isolate damaged history")?;
                isolated = true;
                open(path, limits).map_err(|_| "Recovery failed")?
            }
            Err(_) => return Err("Store unavailable · check version, access or cap".into()),
        };
        Ok(Self {
            db,
            limits,
            isolated,
        })
    }
    pub fn append(&mut self, frames: &[Batch], compressed: bool) -> Result<()> {
        if frames.is_empty() || frames.len() > CHUNK {
            return Err("Invalid chunk size".into());
        }
        let payload = encode(frames, compressed)?;
        let lo = frames.iter().map(|b| b.utc).min().unwrap();
        let hi = frames.iter().map(|b| b.utc).max().unwrap();
        let cutoff = now().saturating_sub(self.limits.days * 86400000);
        let tx = self.db.transaction().map_err(|_| "Store busy")?;
        let db_err = |_: Error| "Write failed · history gap";
        tx.execute("DELETE FROM chunks WHERE id IN (SELECT id FROM chunks WHERE hi<? ORDER BY hi LIMIT 32)",[cutoff]).map_err(db_err)?;
        // Reuse freed pages with headroom for index splits. Never grow past max_page_count.
        let used:u64=tx.query_row("SELECT (page_count-freelist_count)*page_size FROM pragma_page_count,pragma_freelist_count,pragma_page_size",[],|r|r.get(0)).map_err(db_err)?;
        if used + 2 * MIB > self.limits.mib * MIB {
            tx.execute(
                "DELETE FROM chunks WHERE id IN (SELECT id FROM chunks ORDER BY id LIMIT 16)",
                [],
            )
            .map_err(db_err)?;
        }
        tx.execute(
            "INSERT INTO chunks(lo,hi,payload,codec) VALUES (?,?,?,?)",
            params![lo, hi, payload, compressed],
        )
        .map_err(db_err)?;
        tx.commit()
            .map_err(|_| "Commit failed · history gap".into())
    }
    pub fn history(&self, request: &Request) -> Result<History> {
        request.validate()?;
        let start = request
            .start
            .max(now().saturating_sub(self.limits.days * 86400000));
        let v: i32 = self
            .db
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .map_err(|_| "Invalid history")?;
        let sql = if v == 1 {
            "SELECT 0,payload FROM chunks WHERE hi>=? AND lo<=? ORDER BY hi DESC,id DESC LIMIT 302"
        } else {
            "SELECT codec,payload FROM chunks WHERE hi>=? AND lo<=? ORDER BY hi DESC,id DESC LIMIT 302"
        };
        let mut stmt = self.db.prepare(sql).map_err(|_| "History unavailable")?;
        let mut rows = stmt
            .query(params![start, request.end])
            .map_err(|_| "Range unavailable")?;
        let mut history = History::default();
        let mut scanned = 0;
        while let Some(row) = rows.next().map_err(|_| "Range damaged")? {
            scanned += 1;
            if scanned > 301 {
                history.truncated = true;
                break;
            }
            let frames = row
                .get::<_, i32>(0)
                .ok()
                .and_then(|codec| decode(row.get_ref(1).ok()?.as_blob().ok()?, codec));
            let Some(frames) = frames else {
                history.damaged += 1;
                continue;
            };
            for mut b in frames {
                if (start..=request.end).contains(&b.utc) {
                    history.points.push(Point {
                        utc: b.utc,
                        run: b.run,
                        seq: b.seq,
                        gap: b.gap,
                        metric: b.metrics.remove(&request.id),
                    });
                }
            }
        }
        history.points.sort_by_key(|p| p.utc);
        Ok(history)
    }
}
fn sidecar(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(suffix);
    s.into()
}
pub fn erase(path: &Path) -> Result<()> {
    for name in [
        sidecar(path, "-journal"),
        sidecar(path, "-wal"),
        sidecar(path, "-shm"),
        path.with_extension("quarantine"),
        path.into(),
    ] {
        if name.exists() {
            std::fs::remove_file(name).map_err(|_| "Deletion incomplete")?;
        }
    }
    Ok(())
}
pub struct Request {
    pub id: String,
    pub start: u64,
    pub end: u64,
}
impl Request {
    pub fn validate(&self) -> Result<()> {
        if self.id.is_empty()
            || self.id.len() > 80
            || !self
                .id
                .bytes()
                .all(|v| v.is_ascii_alphanumeric() || b".,_".contains(&v))
            || self.start >= self.end
            || self.end - self.start > 300_000
            || self.end > i64::MAX as u64
        {
            return Err("Select a metric and up to five minutes".into());
        }
        Ok(())
    }
}
#[derive(Serialize, Default)]
pub struct History {
    pub points: Vec<Point>,
    pub damaged: usize,
    pub truncated: bool,
}
#[derive(Serialize)]
pub struct Point {
    pub utc: u64,
    pub run: u64,
    pub seq: u64,
    pub gap: bool,
    pub metric: Option<Metric>,
}

#[cfg(test)]
mod tests {
    use super::*;
    fn batch(utc: u64) -> Batch {
        let mut b = Batch {
            version: 1,
            utc,
            ..Default::default()
        };
        b.put("busy", "Load", "cpu", "%", "PDH", Ok(20.));
        b
    }
    fn req(t: u64) -> Request {
        Request {
            id: "busy".into(),
            start: t - 10000,
            end: t + 1,
        }
    }
    #[test]
    fn ipc_limits() {
        let mut r = req(1000000);
        assert!(r.validate().is_ok());
        r.start = 0;
        assert!(r.validate().is_err());
        r.start = 999999;
        r.id = "../path".into();
        assert!(r.validate().is_err())
    }
    #[test]
    fn reserve_boundary() {
        assert!(!room(FLOOR + 100, 100));
        assert!(room(FLOOR + 101, 100))
    }
    #[test]
    fn backwards_compatibility() {
        let mut c = Connection::open_in_memory().unwrap();
        c.execute_batch("CREATE TABLE chunks(id INTEGER PRIMARY KEY,lo INTEGER,hi INTEGER,payload BLOB); PRAGMA user_version=1;").unwrap();
        let t = now();
        c.execute(
            "INSERT INTO chunks(lo,hi,payload) VALUES (?,?,?)",
            params![t, t, encode(&[batch(t)], false).unwrap()],
        )
        .unwrap();
        migrate(&mut c).unwrap();
        migrate(&mut c).unwrap();
        let s = Store {
            db: c,
            limits: Limits::configured(),
            isolated: false,
        };
        assert_eq!(s.history(&req(t)).unwrap().points.len(), 1)
    }
    #[test]
    fn range_retention_and_corrupt_chunk() {
        let mut s = Store {
            db: open(Path::new(":memory:"), Limits { days: 1, mib: 16 }).unwrap(),
            limits: Limits { days: 1, mib: 16 },
            isolated: false,
        };
        let t = now();
        s.append(&[batch(t - 90000000)], true).unwrap();
        s.append(&[batch(t - 8000), batch(t)], true).unwrap();
        assert_eq!(
            s.db.query_row("SELECT count(*) FROM chunks", [], |r| r.get::<_, u64>(0))
                .unwrap(),
            1
        );
        s.append(&[batch(t - 2000)], false).unwrap();
        s.db.execute("UPDATE chunks SET payload=x'00' WHERE codec=0", [])
            .unwrap();
        let h = s.history(&req(t)).unwrap();
        assert_eq!((h.damaged, h.points.len()), (1, 2));
        assert_eq!(h.points[1].utc - h.points[0].utc, 8000);
    }
    #[test]
    fn restart_isolate_delete() {
        let p =
            std::env::temp_dir().join(format!("af-test-{}-{}.sqlite", std::process::id(), now()));
        assert!(!p.exists());
        let limits = Limits::configured();
        let t = now();
        Store::recover(&p, limits)
            .unwrap()
            .append(&[batch(t)], true)
            .unwrap();
        assert_eq!(
            Store::recover(&p, limits)
                .unwrap()
                .history(&req(t))
                .unwrap()
                .points
                .len(),
            1
        );
        std::fs::write(&p, b"damaged sqlite header").unwrap();
        assert!(Store::recover(&p, limits).unwrap().isolated);
        erase(&p).unwrap();
        assert!(!p.exists() && !p.with_extension("quarantine").exists())
    }
    #[test]
    fn crash_during_transaction() {
        // Child terminates before COMMIT without running SQLite destructors.
        let p = std::env::temp_dir().join(format!("af-crash-{}.sqlite", std::process::id()));
        if std::env::args().any(|v| v == "--exact") && std::env::var_os("AF_TEST_CHILD").is_some() {
            let parent = std::env::var("AF_TEST_CHILD")
                .unwrap()
                .parse::<u32>()
                .unwrap();
            let path = std::env::temp_dir().join(format!("af-crash-{parent}.sqlite"));
            let c = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)
                .unwrap();
            c.execute_batch("PRAGMA cache_size=2; BEGIN IMMEDIATE; DELETE FROM chunks; INSERT INTO chunks (lo,hi,payload) VALUES(1,1,zeroblob(131072));").unwrap();
            std::process::exit(23);
        }
        assert!(!p.exists());
        let limits = Limits::configured();
        let t = now();
        Store::recover(&p, limits)
            .unwrap()
            .append(&[batch(t)], true)
            .unwrap();
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "store::tests::crash_during_transaction"])
            .env("AF_TEST_CHILD", std::process::id().to_string())
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(23));
        assert_eq!(
            Store::recover(&p, limits)
                .unwrap()
                .history(&req(t))
                .unwrap()
                .points
                .len(),
            1
        );
        erase(&p).unwrap();
    }
    #[test]
    fn pressure_blocks_open_before_creation() {
        assert!(Store::connect(Path::new(""), Limits::configured()).is_err());
    }
}
