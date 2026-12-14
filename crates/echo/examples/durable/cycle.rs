//! Repeat the same workload through multiple complete retention lifetimes.
//! The short windows are for qualification only. No VACUUM or manual cleanup.
use super::*;

pub(super) fn run(path: &Path) -> Json {
    let config = StorageBudget {
        policy: Policy {
            mib: 32,
            raw_us: RAW,
            ten_us: 64 * SECOND,
            minute_us: 95 * SECOND,
            event_us: 60 * SECOND,
            ..Default::default()
        },
        queue_items: 192,
        ..Default::default()
    };
    let mut db = config.open(path, lease).unwrap();
    let mut inbox = config.inbox().unwrap();
    let stop = Cancellation::default();
    let shared = Arc::new(Shared::default());
    let mut readers = Vec::new();
    let mut history = Vec::new();
    let mut expired = 0;
    let mut removed = 0;
    let mut samples = 0;
    let start = Instant::now();
    let before = Meter::snapshot();
    let mut sources = sources(10000, 17);
    for sec in 1..=240 {
        for source in &mut sources {
            let frames = source.tick(sec);
            if frames.is_empty() {
                continue;
            }
            shared.phase.store(1, SeqCst);
            for batch in frames {
                samples += batch.samples.len() as u64;
                inbox
                    .offer(source.catalog.clone(), batch, Tier::Raw)
                    .unwrap();
            }
            inbox.flush(&mut db, &stop).unwrap();
            shared.phase.store(0, SeqCst);
        }
        shared.second.store(sec, SeqCst);
        if sec == 1 {
            let id = db.streams(0, 1).unwrap()[0].id;
            for analytics in [false, true] {
                let reader = db.reader().unwrap();
                let state = shared.clone();
                readers.push(thread::spawn(move || {
                    meter::reader(reader, id, state, analytics)
                }));
            }
        }
        shared.phase.store(2, SeqCst);
        let now = DAY + (sec + 1) * SECOND - 1;
        for step in 0..64 {
            let p = db.maintain(now, &stop).unwrap();
            expired += p.expired;
            removed += p.removed_streams;
            if p.compacted + p.expired + p.removed_streams == 0 {
                break;
            }
            assert!(step < 63, "expiry backlog");
        }
        shared.phase.store(0, SeqCst);
        if sec % 60 == 0 {
            let layout = db.layout().unwrap();
            assert_eq!(layout.database_bytes, meter::bytes(path, ""));
            assert!(layout.database_bytes <= 32 * MIB);
            history.push(layout);
        }
        assert!(db.costs().unwrap().peak_resident_bytes.unwrap() < 512 * MIB);
        assert!(Meter::snapshot().written - before.written < 2048 * MIB);
        assert!(start.elapsed() < Duration::from_secs(135));
    }
    inbox.close(&mut db, &stop).unwrap();
    shared.finished.store(true, SeqCst);
    let reads: Vec<_> = readers.into_iter().map(|r| r.join().unwrap()).collect();
    let costs = db.costs().unwrap();
    assert_eq!(costs.committed, samples);
    assert_eq!(costs.rejected + inbox.metrics().dropped, 0);
    assert!(expired > 0 && removed > 0);
    assert!(reads.iter().all(|q| q["timeouts"] == 0));
    let last = &history[3];
    let prev = &history[2];
    assert_eq!(last.streams, prev.streams);
    assert_eq!(last.frames, prev.frames);
    assert_eq!(last.summaries, prev.summaries);
    assert!(last.database_bytes <= prev.database_bytes + MIB);
    let writes = Meter::snapshot().written - before.written;
    drop(db);
    let reopened = config.open(path, lease).unwrap().layout().unwrap();
    assert_eq!(last.summaries, reopened.summaries);
    assert_eq!(last.frames, reopened.frames);
    json!({"active":10000,"mode":"cycle","rep":0,"virtual_seconds":240,
        "committed":samples,"expired":expired,"removed_streams":removed,
        "write_bytes":writes,"peak_rss":costs.peak_resident_bytes,"reads":reads,
        "per_minute":history,"reopened":true})
}
