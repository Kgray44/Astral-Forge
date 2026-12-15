use super::*;
use crate::{directory::Directory, observation::Profile, store};
use astral_sentinel::phase1;

#[test]
fn pressure_counts_whole_and_partial_chunks() {
    let state = State::new(Mutex::new(Snapshot::default()));
    let (tx, rx) = mpsc::sync_channel(10);
    for _ in 0..6 {
        let mut b = Batch {
            version: 1,
            seq: 1,
            ..Default::default()
        };
        b.put("busy", "Load", "cpu", "%", "PDH", Ok(20.));
        let (cat, b) = phase1::decode(&serde_json::to_vec(&b).unwrap(), "test", 1).unwrap();
        tx.send(Event::Sample(
            Record {
                catalog: Arc::new(cat),
                batch: b,
            },
            5,
        ))
        .unwrap();
    }
    tx.send(Event::Flush).unwrap();
    tx.send(Event::Stop).unwrap();
    writer(
        PathBuf::new(),
        Limits::configured(),
        state.clone(),
        rx,
        Permit::default(),
    );
    let s = state.lock().unwrap();
    assert_eq!(s.dropped, 6);
    assert_eq!(s.losses.append_failed, 6);
    assert_eq!(
        s.losses.queue_full + s.losses.writer_closed + s.losses.failed_ticks,
        0
    );
    assert_eq!(s.saved, 0);
    assert!(s.storage.contains("suspended"));
}
#[test]
fn lifecycle_without_sensor_access() {
    let path =
        std::env::temp_dir().join(format!("af-life-{}-{}.sqlite", std::process::id(), ticks()));
    assert!(!path.exists());
    let engine = Engine::spawn(
        path.clone(),
        Directory::default(),
        Selection {
            profile: Profile::Dormant,
            ..Default::default()
        },
        || Ok(()),
    );
    assert!(!engine.erase_paused());
    assert_eq!(engine.snapshot().saved, 0);
    engine.pause(true);
    assert!(engine.snapshot().paused);
    engine.pause(false);
    assert!(!engine.snapshot().paused);
    engine.shutdown();
    engine.shutdown();
    assert!(!path.exists() && !archive::echo_path(&path).exists());
}
#[test]
fn echo_history_projects_one_series_and_validates_epoch() {
    use astral_echo::store::{Policy, Store, Tier};
    let mut db = Store::memory(Policy::default()).unwrap();
    let mut raw = Batch {
        version: 1,
        seq: 1,
        utc: 1000,
        mono: 500,
        ..Default::default()
    };
    for n in 1..=3 {
        raw.seq = n;
        raw.utc += 1000;
        raw.mono += 1000;
        raw.put(
            "busy",
            "Load",
            if n < 3 { "cpu" } else { "replacement" },
            "%",
            "PDH",
            Ok(20.),
        );
        raw.put(
            "die",
            "Die",
            "cpu",
            "°C",
            "No verified adapter",
            Err(crate::metrics::Quality::Unsupported),
        );
        let (c, b) = phase1::decode(
            &serde_json::to_vec(&raw).unwrap(),
            "recording",
            if n < 3 { 1 } else { 2 },
        )
        .unwrap();
        db.append(&c, &[b], Tier::Raw, &Cancellation::default())
            .unwrap();
    }
    let query = |db: &mut Store, id: &str| {
        db.series_utc(
            crate::observation::CORE,
            id,
            0,
            5_000_000,
            &Cancellation::default(),
        )
        .unwrap()
    };
    let page = query(&mut db, "busy");
    assert_eq!(page.epochs.len(), 2);
    assert_eq!(page.epochs[0].batches.len(), 2);
    assert!(page.epochs[1].batches[0].gap);
    assert_eq!(page.epochs[1].catalog.devices[0].local_id, "replacement");
    assert_eq!(
        query(&mut db, "die").epochs[0].batches[0].samples[0].value,
        None
    );
    assert!(query(&mut db, "other").epochs.is_empty());
    assert!(db
        .series_utc("p", "i", 0, 300_000_001, &Cancellation::default())
        .is_err());
}
#[test]
fn schema_one_remains_read_only() {
    let path = std::env::temp_dir().join(format!(
        "af-legacy-{}-{}.sqlite",
        std::process::id(),
        ticks()
    ));
    assert!(!path.exists());
    let db = rusqlite::Connection::open(&path).unwrap();
    let t = crate::metrics::now();
    db.execute_batch("CREATE TABLE chunks(id INTEGER PRIMARY KEY,lo INTEGER,hi INTEGER,payload BLOB); PRAGMA user_version=1;").unwrap();
    let mut raw = Batch {
        version: 1,
        seq: 1,
        utc: t,
        ..Default::default()
    };
    raw.put("busy", "Load", "cpu", "%", "PDH", Ok(42.));
    db.execute(
        "INSERT INTO chunks(lo,hi,payload) VALUES(?,?,?)",
        rusqlite::params![t, t, serde_json::to_vec(&[raw]).unwrap()],
    )
    .unwrap();
    drop(db);
    let bytes = std::fs::read(&path).unwrap();
    let mut a = Archive::new(path.clone(), Limits::configured(), Permit::default());
    let h = a
        .history(&Request {
            id: "busy".into(),
            start: t - 1,
            end: t + 1,
        })
        .unwrap();
    assert_eq!(h.points[0].metric.as_ref().unwrap().value, Some(42.));
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    assert!(!archive::echo_path(&path).exists());
    store::erase(&path).unwrap();
}

#[test]
fn failed_exclusion_prevents_sampler_and_writer_start() {
    let engine = Engine::spawn(
        PathBuf::new(),
        Directory::default(),
        Selection::default(),
        || Err::<(), _>(Fault::Conflict),
    );
    engine.shutdown();
    let s = engine.snapshot();
    assert!(s.storage.contains("Conflict"));
    assert!(s.latest.is_none() && s.saved == 0);
    assert!(engine.subscribe(Subscription::default()).is_err());
}

#[test]
fn no_prompt_for_ineligible_or_stopped_host() {
    let engine = Engine::spawn(
        PathBuf::new(),
        Directory::default(),
        Selection::default(),
        || Err::<(), _>(Fault::Conflict),
    );
    assert!(matches!(
        engine.trace(astral_etw::Profile::Scheduling),
        Err(Fault::Denied)
    ));
    let cancel = Cancellation::default();
    engine.state.lock().unwrap().trace = Some(cancel.clone());
    engine.pause(true);
    assert!(cancel.check().is_err());
    engine.shutdown();
    assert!(matches!(
        engine.trace(astral_etw::Profile::File),
        Err(Fault::Cancelled)
    ));
}

#[test]
fn saturated_writer_recovers_and_distinguishes_disconnect() {
    let record = || {
        let mut raw = Batch {
            version: 1,
            seq: 1,
            ..Default::default()
        };
        raw.put("busy", "Load", "cpu", "%", "PDH", Ok(20.));
        let (catalog, batch) =
            phase1::decode(&serde_json::to_vec(&raw).unwrap(), "test", 1).unwrap();
        Record {
            catalog: Arc::new(catalog),
            batch,
        }
    };
    let mut state = Snapshot::default();
    let (tx, rx) = mpsc::sync_channel(1);
    tx.send(Event::Flush).unwrap();
    assert_eq!(enqueue(&tx, &mut state, record(), 5), Err(Fault::Exhausted));
    assert!(state.storage.contains("saturated"));
    assert!(matches!(rx.try_recv(), Ok(Event::Flush)));
    enqueue(&tx, &mut state, record(), 5).unwrap();
    assert!(matches!(rx.try_recv(), Ok(Event::Sample(_, 5))));
    assert_eq!(state.dropped, 1);
    assert_eq!(state.losses.queue_full, 1);
    assert_eq!(state.losses.writer_closed, 0);
    drop(rx);
    assert_eq!(
        enqueue(&tx, &mut state, record(), 5),
        Err(Fault::Unavailable)
    );
    assert_eq!(state.dropped, 2);
    assert_eq!(state.losses.queue_full, 1);
    assert_eq!(state.losses.writer_closed, 1);
    assert_eq!(state.losses.append_failed + state.losses.failed_ticks, 0);
}
