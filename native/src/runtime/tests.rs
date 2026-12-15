use super::*;
use crate::{directory::Directory, observation::Profile, store};
use astral_sentinel::phase1;

#[test]
fn elapsed_flush_precedes_queued_reads_and_expired_requests_skip_storage() {
    let (tx, rx) = mpsc::sync_channel(3);
    let (legacy, first) = mpsc::sync_channel(1);
    let (series, second) = mpsc::sync_channel(1);
    let expired = Instant::now();
    let request = Request {
        id: "busy".into(),
        start: 1,
        end: 2,
    };
    tx.send(Event::Query(request, legacy, expired)).unwrap();
    tx.send(Event::Series(
        crate::observation::CORE.into(),
        "busy".into(),
        1000,
        2000,
        series,
        expired,
    ))
    .unwrap();
    tx.send(Event::Stop).unwrap();

    // No sleeps. Both reads are already available at the elapsed deadline.
    assert!(matches!(next_writer_event(&rx, expired), Event::Flush));
    let state = State::new(Mutex::new(Snapshot::default()));
    writer(
        PathBuf::new(),
        Limits::configured(),
        state.clone(),
        rx,
        Permit::default(),
    );
    assert_eq!(
        first.recv().unwrap().err().as_deref(),
        Some("Query timed out")
    );
    assert!(matches!(second.recv().unwrap(), Err(Fault::Timeout)));
    let s = state.lock().unwrap();
    assert_eq!((s.saved, s.dropped, s.faults), (0, 0, 0));
}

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
    use astral_etw::diagnostic::ApprovalRoute::WindowsOnce;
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
    assert!(matches!(
        engine.trace_with_route(astral_etw::Profile::Scheduling, WindowsOnce),
        Err(Fault::Denied)
    ));
    assert!(engine.state.lock().unwrap().trace.is_none());
    let cancel = Cancellation::default();
    {
        let mut state = engine.state.lock().unwrap();
        state.latest = Some(Batch::default());
        state.observation.profile = Profile::DeepTrace;
        state.trace = Some(cancel.clone());
    }
    assert!(matches!(
        engine.trace_with_route(astral_etw::Profile::Disk, WindowsOnce),
        Err(Fault::Conflict)
    ));
    assert!(cancel.check().is_ok());
    engine.pause(true);
    assert!(cancel.check().is_err());
    assert!(matches!(
        engine.trace_with_route(astral_etw::Profile::Disk, WindowsOnce),
        Err(Fault::Denied)
    ));
    {
        let mut state = engine.state.lock().unwrap();
        state.trace = None;
        state.trace_blocked = true;
        state.paused = false;
    }
    assert!(matches!(
        engine.trace_with_route(astral_etw::Profile::Disk, WindowsOnce),
        Err(Fault::Denied)
    ));
    engine.shutdown();
    assert!(matches!(
        engine.trace(astral_etw::Profile::File),
        Err(Fault::Cancelled)
    ));
    assert!(matches!(
        engine.trace_with_route(astral_etw::Profile::File, WindowsOnce),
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

// Scoped test harness for the real writer. No sampler or hardware thread.
// Each query goes through the same bounded channel as Engine::series.
pub(crate) struct ReplayQueue {
    state: State,
    tx: SyncSender<Event>,
    thread: Option<JoinHandle<()>>,
}
impl ReplayQueue {
    pub(crate) fn new(path: PathBuf, limits: Limits, permit: Permit) -> Self {
        let (tx, rx) = mpsc::sync_channel(16);
        let state = State::new(Mutex::new(Snapshot::default()));
        let shared = state.clone();
        let thread = thread::spawn(move || writer(path, limits, shared, rx, permit));
        Self {
            state,
            tx,
            thread: Some(thread),
        }
    }
    fn submit(&self, record: Record) {
        enqueue(&self.tx, &mut self.state.lock().unwrap(), record, 5).unwrap();
    }
    pub(crate) fn series(&self, id: &str, start: u64, end: u64) -> SeriesPage {
        let (tx, rx) = mpsc::sync_channel(1);
        self.tx
            .try_send(Event::Series(
                crate::observation::CORE.into(),
                id.into(),
                start,
                end,
                tx,
                Instant::now() + HISTORY_WAIT,
            ))
            .unwrap();
        rx.recv_timeout(Duration::from_secs(3)).unwrap().unwrap()
    }
    pub(crate) fn close(mut self) -> Snapshot {
        self.tx.send(Event::Stop).unwrap();
        self.thread.take().unwrap().join().unwrap();
        let snapshot = self.state.lock().unwrap().clone();
        snapshot
    }
}
impl Drop for ReplayQueue {
    fn drop(&mut self) {
        if let Some(thread) = self.thread.take() {
            let _ = self.tx.send(Event::Stop);
            let _ = thread.join();
        }
    }
}

pub(crate) fn write_recording(path: PathBuf, limits: Limits, permit: Permit, records: Vec<Record>) {
    let count = records.len() as u64;
    assert!(count >= 2);
    let mut items = records.into_iter();
    let first = items.next().unwrap();
    let id = first.batch.samples[0].id.clone();
    let t = first.batch.stamp.utc_us;
    let expected = first.batch.samples[0].clone();

    // A denied first write must neither open a file nor consume the
    // subsequent admitted writer's reservation.
    let denied = ReplayQueue::new(path.clone(), limits, Permit::default());
    denied.submit(Record {
        catalog: first.catalog.clone(),
        batch: first.batch.clone(),
    });
    let status = denied.close();
    assert_eq!(
        (status.saved, status.dropped, status.losses.append_failed),
        (0, 1, 1)
    );
    assert!(status.storage.contains("suspended"));
    assert!(!archive::echo_path(&path).exists());

    let queue = ReplayQueue::new(path, limits, permit.clone());
    queue.submit(first);
    // A read behind the first sample sees committed data only.
    let pending = queue.series(&id, t - 1, t);
    assert!(pending.epochs.is_empty() && !pending.truncated);
    queue.tx.send(Event::Flush).unwrap();
    let committed = queue.series(&id, t - 1, t);
    assert_eq!(committed.epochs.len(), 1);
    let batches = &committed.epochs[0].batches;
    assert_eq!(batches.len(), 1);
    assert_eq!(
        batches[0].samples.as_slice(),
        std::slice::from_ref(&expected)
    );

    for (i, record) in items.enumerate() {
        queue.submit(record);
        // Keep even the largest allowed replay below channel capacity.
        if i % 8 == 7 {
            assert_eq!(queue.series(&id, t - 1, t).epochs.len(), 1);
        }
    }
    let (tx, rx) = mpsc::sync_channel(1);
    queue.tx.send(Event::Drain(tx)).unwrap();
    rx.recv_timeout(Duration::from_secs(3)).unwrap();
    assert_eq!(permit.load(std::sync::atomic::Ordering::Acquire), 0);
    let status = queue.close();
    assert_eq!(
        (
            status.saved,
            status.echo_batches,
            status.dropped,
            status.faults
        ),
        (count, count, 0, 0)
    );
    eprintln!("Queued replay confirmed denied write, pending read, flush, drain and {count} saved batches");
}
