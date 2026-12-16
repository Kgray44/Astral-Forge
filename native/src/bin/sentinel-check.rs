//! Opt-in, bounded local checks. No listener, UI or access to the application database.
use astral_forge::{
    metrics::{now, Batch},
    runtime::Engine,
    store::{self, Limits, Request, Store, CHUNK},
};
use std::{
    env,
    io::Read,
    path::Path,
    thread,
    time::{Duration, Instant},
};

fn compare(path: &Path, frames: &[Batch], compressed: bool) {
    assert!(!path.exists() && store::admitted(path));
    let limits = Limits { days: 1, mib: 16 };
    let mut db = Store::connect(path, limits).expect("scratch storage unavailable");
    let start = Instant::now();
    for group in frames.chunks(CHUNK) {
        db.append(group, compressed).unwrap()
    }
    let commit = start.elapsed().as_micros();
    drop(db);
    let start = Instant::now();
    let db = Store::connect(path, limits).unwrap();
    let reopen = start.elapsed().as_micros();
    let start = Instant::now();
    let points = db
        .history(&Request {
            id: "busy".into(),
            start: frames[0].utc,
            end: frames.last().unwrap().utc + 1,
        })
        .unwrap()
        .points;
    let query = start.elapsed().as_micros();
    assert_eq!(points.len(), frames.len());
    for (p, b) in points.iter().zip(frames) {
        assert_eq!(p.utc, b.utc);
        let v = p.metric.as_ref().unwrap().value;
        let expected = b.metrics["busy"].value;
        assert!(v == expected || v.zip(expected).is_some_and(|(a, b)| (a - b).abs() < 1e-9));
    }
    eprintln!(
        "{}",
        serde_json::json!({"zlib":compressed,"bytes":path.metadata().unwrap().len(),"write_us":commit,"reopen_us":reopen,"query_us":query,"samples":points.len()})
    );
    drop(db);
    store::erase(path).unwrap()
}
fn replay(input: impl Read) -> Result<Vec<Batch>, &'static str> {
    let mut data = Vec::new();
    const LIMIT: usize = 2 << 20;
    input
        .take((LIMIT + 1) as u64)
        .read_to_end(&mut data)
        .map_err(|_| "Cannot read recording")?;
    if data.len() > LIMIT {
        return Err("Recording too large");
    }
    let mut rows = Vec::new();
    for line in data.split(|b| *b == b'\n').filter(|l| !l.is_empty()) {
        let b: Batch = serde_json::from_slice(line).map_err(|_| "Invalid batch")?;
        if rows.len() >= 32
            || b.version != 1
            || !b.metrics.contains_key("busy")
            || b.utc <= now().saturating_sub(86_400_000)
            || b.utc > now()
            || rows.last().is_some_and(|prev: &Batch| prev.utc >= b.utc)
        {
            return Err("Expected up to 32 ordered native batches from the past day");
        }
        rows.push(b);
    }
    if rows.len() < CHUNK || rows.last().unwrap().utc - rows[0].utc >= 300_000 {
        return Err("Expected at least five samples within five minutes");
    }
    Ok(rows)
}

mod window;

fn main() {
    let mode = env::args().nth(1).unwrap_or_default();
    if mode == "collector-window" {
        return window::run();
    }
    assert!(matches!(mode.as_str(), "compare" | "collector" | "replay"));
    let input = if mode == "replay" {
        let path = env::args_os().nth(2).expect("Expected native.jsonl");
        let file = std::fs::File::open(path).expect("Cannot open recording");
        assert!(file.metadata().is_ok_and(|m| m.is_file()));
        Some(replay(file).expect("Cannot replay"))
    } else {
        None
    };
    let dir = env::temp_dir().join(format!("af-check-{}-{}", std::process::id(), now()));
    assert!(store::admitted(&dir));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("check.sqlite");
    if let Some(frames) = input {
        for compressed in [false, true, true, false, false, true] {
            compare(&path, &frames, compressed);
        }
        std::fs::remove_dir(dir).unwrap();
        return;
    }
    let engine = Engine::start(path.clone());
    let mut frames = Vec::new();
    for _ in 0..if mode == "collector" { 15 } else { 16 } {
        thread::sleep(Duration::from_secs(1));
        let s = engine.snapshot();
        assert_eq!(s.dropped, 0, "{}", s.storage);
        if mode == "compare" {
            if let Some(b) = s.latest {
                if frames.last().is_none_or(|p: &Batch| p.seq != b.seq) {
                    println!("{}", serde_json::to_string(&b).unwrap());
                    frames.push(b);
                }
            }
        }
    }
    engine.shutdown();
    assert!(engine.snapshot().saved > 0);
    store::erase(&path).unwrap();
    store::erase(&path.with_extension("echo.sqlite")).unwrap();
    if mode == "compare" {
        assert!(frames.len() >= 10);
        for mode in [false, true, true, false, false, true] {
            compare(&path, &frames, mode)
        }
    }
    std::fs::remove_dir(dir).unwrap()
}

#[test]
fn bounds_offline_input() {
    let mut b = Batch {
        version: 1,
        utc: now() - 10_000,
        ..Default::default()
    };
    b.put("busy", "Busy", "cpu", "%", "test", Ok(0.));
    let mut data = String::new();
    for _ in 0..5 {
        b.utc += 1_000;
        data.push_str(&serde_json::to_string(&b).unwrap());
        data.push('\n');
    }
    assert_eq!(replay(data.as_bytes()).unwrap().len(), 5);
    assert!(replay(data.repeat(2).as_bytes()).is_err());
    assert!(replay(&[0xff][..]).is_err());
}
