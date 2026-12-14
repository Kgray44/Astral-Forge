//! Opt-in, bounded local checks. No listener, UI or access to the application database.
use astral_forge::{
    metrics::{now, Batch},
    runtime::Engine,
    store::{self, Limits, Request, Store, CHUNK},
};
use std::{
    env,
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
fn main() {
    let mode = env::args().nth(1).unwrap_or_default();
    assert!(matches!(mode.as_str(), "compare" | "collector"));
    let dir = env::temp_dir().join(format!("af-check-{}-{}", std::process::id(), now()));
    assert!(store::admitted(&dir));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("check.sqlite");
    let engine = Engine::start(path.clone());
    let mut frames = Vec::new();
    for _ in 0..if mode == "collector" { 45 } else { 16 } {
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
    if mode == "compare" {
        assert!(frames.len() >= 10);
        for mode in [false, true, true, false, false, true] {
            compare(&path, &frames, mode)
        }
    }
    std::fs::remove_dir(dir).unwrap()
}
