use crate::{
    metrics::{ticks, Batch},
    sentinel::Collector,
    store::{self, History, Limits, Request, Store, CHUNK},
};
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::{
        mpsc::{self, Receiver, SyncSender},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

type Reply = Result<History, String>;
enum Event {
    Sample(Batch),
    Query(Request, SyncSender<Reply>),
    Flush,
    Erase,
    Stop,
}
#[derive(Serialize, Clone, Default)]
pub struct Snapshot {
    pub minimized: bool,
    pub latest: Option<Batch>,
    pub paused: bool,
    pub dropped: u64,
    pub saved: u64,
    pub storage: String,
    pub faults: u64,
    // Elapsed time inside acquisition only. Excludes waiting and the storage worker.
    pub acquisition_us: Option<u64>,
    pub age: u64,
    pub days: u64,
    pub mib: u64,
}
type State = Arc<Mutex<Snapshot>>;
struct Workers {
    sampling: JoinHandle<()>,
    writing: JoinHandle<()>,
    stop: mpsc::Sender<()>,
}
pub struct Engine {
    state: State,
    events: SyncSender<Event>,
    workers: Mutex<Option<Workers>>,
}
fn writer(path: PathBuf, limits: Limits, state: State, rx: Receiver<Event>) {
    let mut db: Option<Store> = None;
    let mut pending = Vec::with_capacity(CHUNK);
    while let Ok(event) = rx.recv() {
        let stop = matches!(event, Event::Stop);
        match event {
            Event::Sample(b) => {
                pending.push(b);
                if pending.len() < CHUNK {
                    continue;
                }
            }
            Event::Query(q, reply) => {
                let result = db
                    .as_ref()
                    .ok_or_else(|| "Waiting for the first durable batch".to_string())
                    .and_then(|s| s.history(&q));
                let _ = reply.try_send(result);
                continue;
            }
            Event::Erase => {
                pending.clear();
                db = None;
                let result = store::erase(&path);
                let mut s = state.lock().unwrap();
                if result.is_ok() {
                    s.saved = 0;
                    s.latest = None
                }
                s.storage = result.err().unwrap_or_else(|| "History deleted".into());
                continue;
            }
            _ => {}
        }
        if !pending.is_empty() {
            let result = (|| -> Result<String, String> {
                if !store::admitted(&path) {
                    return Err("Reserve · writes suspended".into());
                }
                if db.is_none() {
                    db = Some(Store::connect(&path, limits)?)
                }
                let s = db.as_mut().unwrap();
                s.append(&pending, true)?;
                Ok(if s.isolated {
                    "Recovered · damaged file isolated"
                } else {
                    "Recording"
                }
                .into())
            })();
            let mut s = state.lock().unwrap();
            match result {
                Ok(msg) => {
                    s.storage = msg;
                    s.saved += pending.len() as u64
                }
                Err(msg) => {
                    s.storage = msg;
                    s.dropped += pending.len() as u64;
                    db = None
                }
            }
            pending.clear()
        }
        if stop {
            break;
        }
    }
}
impl Engine {
    pub fn start(path: PathBuf) -> Self {
        let limits = Limits::configured();
        let state = State::new(Mutex::new(Snapshot {
            days: limits.days,
            mib: limits.mib,
            storage: "Buffering".into(),
            ..Default::default()
        }));
        let (events, rx) = mpsc::sync_channel(16);
        let (stop, quit) = mpsc::channel();
        let write_state = state.clone();
        let writing = thread::spawn(move || writer(path, limits, write_state, rx));
        let sample_state = state.clone();
        let tx = events.clone();
        let sampling = thread::spawn(move || {
            let mut sensor = None;
            loop {
                let start = Instant::now();
                if !sample_state.lock().unwrap().paused {
                    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        sensor.get_or_insert_with(Collector::new).sample()
                    }));
                    let elapsed = start.elapsed().as_micros() as u64;
                    let mut s = sample_state.lock().unwrap();
                    s.acquisition_us = Some(elapsed);
                    match result {
                        Ok(b) if !s.paused => {
                            s.latest = Some(b.clone());
                            if tx.try_send(Event::Sample(b)).is_err() {
                                s.dropped += 1;
                                s.storage = "Write queue unavailable".into()
                            }
                        }
                        Err(_) => {
                            sensor = None;
                            s.faults += 1;
                            s.dropped += 1
                        }
                        _ => {}
                    }
                } else {
                    sensor = None
                }
                if !matches!(
                    quit.recv_timeout(Duration::from_secs(1).saturating_sub(start.elapsed())),
                    Err(mpsc::RecvTimeoutError::Timeout)
                ) {
                    break;
                }
            }
        });
        Self {
            state,
            events,
            workers: Mutex::new(Some(Workers {
                sampling,
                writing,
                stop,
            })),
        }
    }
    pub fn snapshot(&self) -> Snapshot {
        let mut s = self.state.lock().unwrap().clone();
        s.age = s
            .latest
            .as_ref()
            .map(|b| ticks().saturating_sub(b.mono))
            .unwrap_or(0);
        s
    }
    pub fn pause(&self, paused: bool) {
        let mut s = self.state.lock().unwrap();
        s.paused = paused;
        if paused {
            let _ = self.events.try_send(Event::Flush);
        }
    }
    pub fn erase_paused(&self) -> bool {
        let s = self.state.lock().unwrap();
        s.paused && self.events.try_send(Event::Erase).is_ok()
    }
    pub fn history(&self, q: Request) -> Reply {
        q.validate()?;
        let (tx, rx) = mpsc::sync_channel(1);
        self.events
            .try_send(Event::Query(q, tx))
            .map_err(|_| "Busy · try again")?;
        rx.recv_timeout(Duration::from_secs(3))
            .map_err(|_| "Query timed out".to_owned())?
    }
    pub fn shutdown(&self) {
        if let Some(w) = self.workers.lock().unwrap().take() {
            let _ = w.stop.send(());
            let _ = w.sampling.join();
            let _ = self.events.send(Event::Stop);
            let _ = w.writing.join();
        }
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        self.shutdown()
    }
}
#[test]
fn pressure_counts_whole_and_partial_chunks() {
    // Missing volume makes admission fail deterministically without filling a drive.
    let state = State::new(Mutex::new(Snapshot::default()));
    let (tx, rx) = mpsc::sync_channel(CHUNK + 3);
    for _ in 0..=CHUNK {
        tx.send(Event::Sample(Batch::default())).unwrap()
    }
    tx.send(Event::Flush).unwrap();
    tx.send(Event::Stop).unwrap();
    writer(PathBuf::new(), Limits::configured(), state.clone(), rx);
    let s = state.lock().unwrap();
    assert_eq!(s.dropped, (CHUNK + 1) as u64);
    assert_eq!(s.saved, 0);
    assert!(s.storage.contains("suspended"));
}

#[test]
fn lifecycle() {
    let path =
        std::env::temp_dir().join(format!("af-life-{}-{}.sqlite", std::process::id(), ticks()));
    assert!(!path.exists());
    let engine = Engine::start(path.clone());
    assert!(!engine.erase_paused());
    engine.pause(true);
    assert!(engine.snapshot().paused);
    engine.pause(false);
    assert!(!engine.snapshot().paused);
    engine.shutdown();
    engine.shutdown();
    store::erase(&path).unwrap();
}
