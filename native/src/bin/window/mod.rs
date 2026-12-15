//! Fixed supervised Core measurement. No sampler queries during the timed window.
use astral_forge::{
    metrics::{now, ticks},
    observation::{Selection, CORE},
    require_controller,
    runtime::{Engine, Snapshot},
    store,
};
use astral_sentinel::v1::Quality;
use rusqlite::{Connection, OpenFlags};
use std::{
    env, fs,
    io::{self, Write},
    path::Path,
    thread,
    time::{Duration, Instant},
};

fn healthy(s: &Snapshot) -> bool {
    s.observation == Selection::default()
        && !s.paused
        && s.faults == 0
        && s.dropped == 0
        && s.saved == s.echo_batches
        && s.days == 7
        && s.mib == 128
}

fn complete(points: &[(u64, u64, bool)], ready: u64) -> bool {
    let Some(first) = points.first() else {
        return false;
    };
    first.1 <= ready
        && ready - first.1 < 2_100_000
        && points.last().unwrap().1 >= ready + 32_000_000
        && points.windows(2).all(|w| {
            let ((a, t, _), (b, u, gap)) = (w[0], w[1]);
            let step = u.saturating_sub(t);
            !gap && a.checked_add(1) == Some(b) && (500_000..=2_100_000).contains(&step)
        })
}

fn verify_file(path: &Path, saved: u64) -> u64 {
    for suffix in ["-journal", "-wal", "-shm"] {
        let mut file = path.as_os_str().to_owned();
        file.push(suffix);
        assert!(!Path::new(&file).try_exists().unwrap());
    }
    let bytes = fs::metadata(path).unwrap().len();
    assert!((1..=(128 << 20)).contains(&bytes));
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let number = |sql: &str| db.query_row(sql, [], |r| r.get::<_, u64>(0)).unwrap();
    assert_eq!(number("PRAGMA application_id"), 1162037327);
    assert_eq!(number("SELECT COUNT(*) FROM frames WHERE tier=0"), saved);
    let integrity: String = db
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(integrity, "ok");
    bytes
}

pub fn run() {
    assert_eq!(env::args_os().count(), 2);
    let _gate = require_controller().expect("Requires the supervising native job");
    let exe = env::current_exe().unwrap();
    assert!(!exe.with_file_name("astral-gpu.exe").try_exists().unwrap());
    for key in ["AF_SMOKE_MEMORY", "ASTRAL_DAYS", "ASTRAL_MIB"] {
        assert!(env::var_os(key).is_none());
    }
    let pid = std::process::id();
    let dir = env::temp_dir().join(format!("af-window-{pid}-{}", now()));
    assert!(store::admitted(&dir));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("check.sqlite");
    let deadline = Instant::now() + Duration::from_secs(10);
    let engine = Engine::start(path.clone());
    let first = loop {
        let snap = engine.snapshot();
        assert!(Instant::now() < deadline && healthy(&snap));
        if snap.saved > 0 && snap.age < 2000 {
            break snap.latest.unwrap();
        }
        thread::sleep(Duration::from_millis(100));
    };
    let ready = ticks();
    println!("ready {pid} {ready}");
    io::stdout().flush().unwrap();
    // The controller must finish its final check by ready + 32 s. Allow a
    // further seven seconds for the next sample and the Standard writer.
    thread::sleep(Duration::from_secs(39));
    let from = first.utc * 1000 - 1;
    let series = engine
        .series(CORE.into(), "free".into(), from, now() * 1000)
        .unwrap();
    assert!(!series.truncated);
    let run = format!("phase1.{}.{}", first.boot, first.run);
    let mut points = Vec::new();
    for epoch in series.epochs {
        for b in epoch.batches {
            assert_eq!(b.stamp.run, run);
            assert_eq!(b.samples.len(), 1);
            assert_eq!(b.samples[0].quality, Quality::Good);
            points.push((b.sequence, b.stamp.mono_us, b.gap));
        }
    }
    let origin = points.first().expect("Missing initial sample");
    assert_eq!((origin.0, origin.1), (first.seq, first.mono * 1000));
    engine.shutdown();
    let end = engine.snapshot();
    assert!(healthy(&end) && complete(&points, ready * 1000));
    assert_eq!(end.latest.unwrap().seq, end.saved);
    drop(engine);
    let db = path.with_extension("echo.sqlite");
    let bytes = verify_file(&db, end.saved);
    store::erase(&db).unwrap();
    fs::remove_dir(dir).unwrap();
    println!("closed {pid} {ready} {} {bytes}", end.saved);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coverage_includes_both_boundaries_and_every_sequence() {
        let rows: Vec<_> = (0..=32).map(|n| (n + 1, n * 1_000_000, n == 0)).collect();
        assert!(complete(&rows, 0));
        assert!(!complete(&rows, 1));
        assert!(!complete(&rows[1..], 0));
        assert!(!complete(&[], 0));
        for bad in [(4, 4_000_000, false), (5, 4_000_000, true), (5, 3, false)] {
            let mut invalid = rows.clone();
            invalid[4] = bad;
            assert!(!complete(&invalid, 0));
        }
    }

    #[test]
    fn damaged_or_paused_collector_is_excluded() {
        let mut s = Snapshot::default();
        s.days = 7;
        s.mib = 128;
        assert!(healthy(&s));
        s.paused = true;
        assert!(!healthy(&s));
        s.paused = false;
        s.dropped = 1;
        assert!(!healthy(&s));
        s.dropped = 0;
        s.faults = 1;
        assert!(!healthy(&s));
    }
}
