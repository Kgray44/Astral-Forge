use crate::{
    archive::{self, Archive, Permit, Record},
    directory::Directory,
    fusion::{Fusion, Subscription, Update, WindowsStarts},
    metrics::{ticks, Batch},
    observation::{Policy, Selection, Source},
    store::{History, Limits, Request},
};
use astral_echo::store::SeriesPage;
use astral_sentinel::v1::{Cancellation, Envelope, Fault};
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

const HISTORY_WAIT: Duration = Duration::from_secs(3);
type Reply = Result<History, String>;
enum Event {
    Sample(Record, u64),
    Query(Request, SyncSender<Reply>, Instant),
    Series(
        String,
        String,
        u64,
        u64,
        SyncSender<Result<SeriesPage, Fault>>,
        Instant,
    ),
    Flush,
    Drain(SyncSender<()>),
    Erase,
    Stop,
}
enum Control {
    Trace {
        profile: astral_etw::Profile,
        epoch: u64,
        owner: std::sync::Weak<()>,
        cancel: Cancellation,
        reply: SyncSender<Result<(), Fault>>,
    },
    Sample(Source, u64, SyncSender<Result<usize, Fault>>),
    Read(Subscription, SyncSender<Result<Envelope<Update>, Fault>>),
    Wake,
    Stop,
}
/// Per-process counts. Keep the original aggregate for older clients and
/// pressure adaptation. A missed collector tick is not a lost stored batch.
#[derive(Serialize, Clone, Default)]
pub struct Losses {
    pub queue_full: u64,
    pub writer_closed: u64,
    pub append_failed: u64,
    pub failed_ticks: u64,
}

#[derive(Serialize, Clone, Default)]
pub struct Snapshot {
    pub minimized: bool,
    pub latest: Option<Batch>,
    pub paused: bool,
    pub dropped: u64,
    pub losses: Losses,
    pub saved: u64,
    pub storage: String,
    pub faults: u64,
    pub acquisition_us: Option<u64>,
    pub age: u64,
    pub days: u64,
    pub mib: u64,
    pub observation: Selection,
    pub policy: Option<Policy>,
    pub echo_batches: u64,
    #[serde(skip)]
    epoch: u64,
    #[serde(skip)]
    power_epoch: Cancellation,
    #[serde(skip)]
    trace: Option<Cancellation>,
    #[serde(skip)]
    trace_blocked: bool,
}
type State = Arc<Mutex<Snapshot>>;
struct Workers {
    sampling: JoinHandle<()>,
}
#[derive(Serialize)]
pub struct TraceAttempt {
    outcome: &'static str,
    report: Option<astral_etw::diagnostic::Report>,
    failure: Option<astral_etw::diagnostic::AttemptFailure>,
}

pub struct Engine {
    state: State,
    events: SyncSender<Event>,
    control: SyncSender<Control>,
    workers: Mutex<Option<Workers>>,
    cancel: Cancellation,
}
// Delivery is always nonblocking, including one-shot reads. Both paths
// report exactly one gap per rejected batch and can recover on the next send.
fn enqueue(
    events: &SyncSender<Event>,
    state: &mut Snapshot,
    record: Record,
    flush: u64,
) -> Result<(), Fault> {
    events
        .try_send(Event::Sample(record, flush))
        .map_err(|error| {
            state.dropped += 1;
            match error {
                mpsc::TrySendError::Full(_) => {
                    state.losses.queue_full += 1;
                    state.storage = "Echo queue saturated".into();
                    Fault::Exhausted
                }
                mpsc::TrySendError::Disconnected(_) => {
                    state.losses.writer_closed += 1;
                    state.storage = "Echo writer unavailable".into();
                    Fault::Unavailable
                }
            }
        })
}
// A ready channel can satisfy recv_timeout even when the duration is zero.
// Service an elapsed flush deadline before taking more work from the queue.
fn next_writer_event(rx: &Receiver<Event>, due: Instant) -> Event {
    let wait = due.saturating_duration_since(Instant::now());
    if wait.is_zero() {
        return Event::Flush;
    }
    match rx.recv_timeout(wait) {
        Ok(event) => event,
        Err(mpsc::RecvTimeoutError::Disconnected) => Event::Stop,
        Err(mpsc::RecvTimeoutError::Timeout) => Event::Flush,
    }
}
fn writer(path: PathBuf, limits: Limits, state: State, rx: Receiver<Event>, permit: Permit) {
    let mut db = Archive::new(path, limits, permit.clone());
    let mut pending: Vec<Record> = vec![];
    let mut due = Instant::now() + Duration::from_secs(10);
    loop {
        let event = next_writer_event(&rx, due);
        let stop = matches!(event, Event::Stop);
        let mut drain = None;
        match event {
            Event::Sample(record, flush) => {
                if pending.is_empty() {
                    due = Instant::now() + Duration::from_secs(flush);
                }
                let core = record.batch.provider == crate::observation::CORE;
                pending.push(record);
                if pending.len() < 16
                    && (!core || pending.len() < flush as usize)
                    && Instant::now() < due
                {
                    continue;
                }
            }
            Event::Query(q, tx, deadline) => {
                let _ = tx.try_send(if Instant::now() >= deadline {
                    Err("Query timed out".into())
                } else {
                    db.history(&q)
                });
                continue;
            }
            Event::Series(p, id, start, end, tx, deadline) => {
                let _ = tx.try_send(if Instant::now() >= deadline {
                    Err(Fault::Timeout)
                } else {
                    db.series(&p, &id, start, end)
                });
                continue;
            }
            Event::Drain(tx) => drain = Some(tx),
            Event::Erase => {
                pending.clear();
                let result = db.erase();
                let mut s = state.lock().unwrap();
                if result.is_ok() {
                    s.saved = 0;
                    s.echo_batches = 0;
                    s.latest = None;
                }
                s.storage = result.err().unwrap_or_else(|| "History deleted".into());
                continue;
            }
            _ => (),
        }
        due = Instant::now() + Duration::from_secs(10);
        if let Err(e) = db.maintain() {
            state.lock().unwrap().storage = format!("Echo maintenance · {e:?}");
        }
        let mut failure = None;
        let mut saved = 0;
        // Group only adjacent, identical epochs. Transactions never cross runs.
        while !pending.is_empty() {
            let first = &pending[0].batch;
            let n = pending
                .iter()
                .take_while(|r| {
                    r.batch.provider == first.provider
                        && r.batch.generation == first.generation
                        && r.batch.stamp.run == first.stamp.run
                })
                .count();
            match db.append(&pending[..n]) {
                Ok(()) => saved += n as u64,
                Err(e) => {
                    failure = Some(e);
                    let mut s = state.lock().unwrap();
                    s.losses.append_failed += n as u64;
                    s.dropped += n as u64;
                }
            }
            pending.drain(..n);
        }
        if saved > 0 || failure.is_some() {
            let mut s = state.lock().unwrap();
            s.saved += saved;
            s.echo_batches += saved;
            s.storage = match failure {
                None => "Recording · Echo".into(),
                Some(Fault::Exhausted) => "Echo suspended · reserve, lease or capacity".into(),
                Some(f) => format!("Echo gap · {f:?}"),
            };
        }
        if let Some(tx) = drain {
            permit.store(0, std::sync::atomic::Ordering::Release);
            let _ = tx.try_send(());
        }
        if stop {
            break;
        }
    }
}
// Finish the outgoing epoch while its host still owns the storage budget.
// Blocking is reserved for a transition or shutdown, never ordinary delivery.
fn drain(
    fusion: &mut Option<Fusion>,
    events: &SyncSender<Event>,
    permit: &Permit,
    starts: &mut WindowsStarts,
) {
    let Some(active) = fusion.as_mut() else {
        return;
    };
    *starts = std::mem::take(&mut active.windows_starts);
    let (tx, ack) = mpsc::sync_channel(1);
    if events.send(Event::Drain(tx)).is_ok() {
        let _ = ack.recv();
    }
    permit.store(0, std::sync::atomic::Ordering::Release);
    *fusion = None;
}
fn sampler(
    directory: Directory,
    state: State,
    events: SyncSender<Event>,
    rx: Receiver<Control>,
    permit: Permit,
    bytes: u64,
    cancel: Cancellation,
) {
    let mut fusion = None;
    let mut due = Instant::now();
    let mut epoch = 0;
    let mut dropped = 0;
    // Scope cooldowns to the desktop lifetime, including profile changes.
    let mut starts = WindowsStarts::default();
    loop {
        let (paused, selection, generation, power_epoch) = {
            let s = state.lock().unwrap();
            (s.paused, s.observation, s.epoch, s.power_epoch.clone())
        };
        if epoch != generation {
            drain(&mut fusion, &events, &permit, &mut starts);
            epoch = generation;
            due = Instant::now();
        }
        if !paused && Instant::now() >= due {
            let start = Instant::now();
            let result =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<(), Fault> {
                    if fusion.is_none() {
                        let mut next = Fusion::new(
                            directory.clone(),
                            selection,
                            permit.clone(),
                            bytes,
                            cancel.clone(),
                        )?;
                        next.windows_starts = std::mem::take(&mut starts);
                        next.bind_power_epoch(power_epoch);
                        fusion = Some(next);
                    }
                    let flush = selection.policy()?.flush;
                    let loss = state.lock().unwrap().dropped;
                    let pressure = loss > dropped;
                    dropped = loss;
                    fusion.as_mut().unwrap().step(pressure, |raw, record| {
                        let mut s = state.lock().unwrap();
                        if s.epoch != epoch || s.paused {
                            return;
                        }
                        if let Some(b) = raw {
                            s.latest = Some(b);
                            s.acquisition_us = Some(start.elapsed().as_micros() as u64);
                        }
                        let _ = enqueue(&events, &mut s, record, flush);
                    })
                }));
            if !matches!(result, Ok(Ok(()))) {
                drain(&mut fusion, &events, &permit, &mut starts);
                if cancel.check().is_err() {
                    break;
                }
                let mut s = state.lock().unwrap();
                s.faults += 1;
                s.losses.failed_ticks += 1;
                s.dropped += 1;
            }
            // GetTickCount64 can be slightly coarser than the wait timer. The
            // monotonic acquisition deadline in Fusion independently enforces cadence.
            due = start + Duration::from_millis(1016);
            if due <= Instant::now() {
                due = Instant::now() + Duration::from_millis(200);
            }
        } else if paused {
            due = Instant::now() + Duration::from_secs(1);
        }
        match rx.recv_timeout(due.saturating_duration_since(Instant::now())) {
            Ok(Control::Trace {
                profile,
                epoch: requested,
                owner,
                cancel: stop,
                reply,
            }) => {
                let result = (|| {
                    {
                        let s = state.lock().map_err(|_| Fault::Failed)?;
                        if s.paused
                            || s.epoch != requested
                            || epoch != requested
                            || s.trace.is_none()
                            || s.trace_blocked
                        {
                            return Err(Fault::Denied);
                        }
                    }
                    fusion
                        .as_mut()
                        .ok_or(Fault::Unavailable)?
                        .admit_trace(profile, owner, stop)
                })();
                let _ = reply.try_send(result);
            }
            Ok(Control::Sample(source, requested, tx)) => {
                let result = (|| {
                    {
                        let s = state.lock().map_err(|_| Fault::Failed)?;
                        if s.epoch != requested
                            || s.epoch != epoch
                            || s.paused
                            || !selection.policy()?.sources.contains(&source)
                            || !source.manual()
                        {
                            return Err(Fault::Denied);
                        }
                    }
                    let f = fusion.as_mut().ok_or(Fault::Unavailable)?;
                    let r = f.read_once(source)?;
                    let n = r.batch.samples.len();
                    let mut s = state.lock().map_err(|_| Fault::Failed)?;
                    if s.epoch != epoch || s.paused {
                        return Err(Fault::Cancelled);
                    }
                    enqueue(&events, &mut s, r, selection.policy()?.flush)?;
                    Ok(n)
                })();
                let _ = tx.try_send(result);
            }
            Ok(Control::Read(q, tx)) => {
                let _ = tx.try_send(
                    fusion
                        .as_ref()
                        .ok_or(Fault::Unavailable)
                        .and_then(|f| f.read(q)),
                );
            }
            Ok(Control::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
            _ => (),
        }
    }
    drain(&mut fusion, &events, &permit, &mut starts);
}
impl Engine {
    pub fn start(path: PathBuf) -> Self {
        Self::with_selection(path, Directory::default(), Selection::default())
    }
    pub fn with_selection(path: PathBuf, directory: Directory, selection: Selection) -> Self {
        Self::spawn(
            path,
            directory,
            selection,
            crate::ownership::Ownership::acquire,
        )
    }
    fn spawn<T: 'static>(
        path: PathBuf,
        directory: Directory,
        selection: Selection,
        acquire: fn() -> Result<T, Fault>,
    ) -> Self {
        let limits = Limits::configured();
        let state = State::new(Mutex::new(Snapshot {
            days: limits.days,
            mib: limits.mib,
            storage: "Buffering".into(),
            observation: selection,
            policy: selection.policy().ok(),
            ..Default::default()
        }));
        let (events, rx) = mpsc::sync_channel(16);
        let (control, input) = mpsc::sync_channel(4);
        let permit = Permit::default();
        let cancel = Cancellation::default();
        let (ws, wp) = (state.clone(), permit.clone());
        let (ss, tx, stop) = (state.clone(), events.clone(), cancel.clone());
        let sampling = thread::spawn(move || {
            // No writer, acquisition, or capability probe until exclusion succeeds.
            // The owner thread joins the writer before releasing either gate.
            let _owner = match acquire() {
                Ok(g) => g,
                Err(f) => {
                    let mut s = ss.lock().unwrap();
                    s.storage =
                        format!("Observation blocked · {f:?} · reopen after other collectors exit");
                    s.faults += 1;
                    return;
                }
            };
            let stop_writer = tx.clone();
            let writing = thread::spawn(move || writer(path, limits, ws, rx, wp));
            let interrupted = ss.clone();
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                sampler(
                    directory,
                    ss,
                    tx,
                    input,
                    permit,
                    archive::policy(limits).reservation(),
                    stop,
                )
            }));
            let _ = stop_writer.send(Event::Stop);
            if writing.join().is_err() || result.is_err() {
                if let Ok(mut s) = interrupted.lock() {
                    s.faults += 1;
                    s.latest = None;
                    s.storage = "Collector stopped · restart required".into();
                }
            }
        });
        Self {
            state,
            events,
            control,
            cancel,
            workers: Mutex::new(Some(Workers { sampling })),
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
    pub fn select(&self, selection: Selection) -> Result<(), Fault> {
        let policy = selection.policy()?;
        let mut s = self.state.lock().unwrap();
        if s.observation != selection {
            if let Some(t) = &s.trace {
                t.cancel();
            }
            std::mem::take(&mut s.power_epoch).cancel();
            s.epoch += 1;
            s.latest = None;
            s.observation = selection;
            s.policy = Some(policy);
            let _ = self.control.try_send(Control::Wake);
        }
        Ok(())
    }
    pub fn pause(&self, paused: bool) {
        let mut s = self.state.lock().unwrap();
        if paused != s.paused {
            if let Some(t) = &s.trace {
                t.cancel();
            }
            s.paused = paused;
            std::mem::take(&mut s.power_epoch).cancel();
            s.epoch += 1;
            if !paused {
                s.latest = None;
            }
            let _ = self.control.try_send(Control::Wake);
        }
    }
    pub fn erase_paused(&self) -> bool {
        self.state.lock().unwrap().paused && self.events.try_send(Event::Erase).is_ok()
    }
    pub fn history(&self, q: Request) -> Reply {
        q.validate()?;
        let (tx, rx) = mpsc::sync_channel(1);
        let deadline = Instant::now() + HISTORY_WAIT;
        self.events
            .try_send(Event::Query(q, tx, deadline))
            .map_err(|_| "Busy · try again")?;
        rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .map_err(|_| "Query timed out".to_owned())?
    }
    pub fn series(&self, p: String, id: String, start: u64, end: u64) -> Result<SeriesPage, Fault> {
        if p.len() > 128 || id.len() > 512 || end <= start || end - start > 300_000_000 {
            return Err(Fault::Invalid);
        }
        let (tx, rx) = mpsc::sync_channel(1);
        let deadline = Instant::now() + HISTORY_WAIT;
        self.events
            .try_send(Event::Series(p, id, start, end, tx, deadline))
            .map_err(|_| Fault::Exhausted)?;
        rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .map_err(|_| Fault::Timeout)?
    }
    pub fn sample_once(&self, source: Source) -> Result<usize, Fault> {
        if !source.manual() {
            return Err(Fault::Denied);
        }
        let epoch = self.state.lock().map_err(|_| Fault::Failed)?.epoch;
        let (tx, rx) = mpsc::sync_channel(1);
        self.control
            .try_send(Control::Sample(source, epoch, tx))
            .map_err(|_| Fault::Exhausted)?;
        rx.recv_timeout(Duration::from_secs(10))
            .map_err(|_| Fault::Timeout)?
    }
    pub fn subscribe(&self, q: Subscription) -> Result<Envelope<Update>, Fault> {
        q.validate()?;
        let (tx, rx) = mpsc::sync_channel(1);
        self.control
            .try_send(Control::Read(q, tx))
            .map_err(|_| Fault::Exhausted)?;
        rx.recv_timeout(Duration::from_secs(2))
            .map_err(|_| Fault::Timeout)?
    }
    pub fn stop_trace(&self) {
        if let Ok(state) = self.state.lock() {
            if let Some(t) = &state.trace {
                t.cancel();
            }
        }
    }

    pub fn trace(&self, profile: astral_etw::Profile) -> Result<TraceAttempt, Fault> {
        self.trace_with_route(profile, astral_etw::diagnostic::ApprovalRoute::Auto)
    }

    pub fn trace_with_route(
        &self,
        profile: astral_etw::Profile,
        route: astral_etw::diagnostic::ApprovalRoute,
    ) -> Result<TraceAttempt, Fault> {
        use astral_etw::diagnostic;
        self.cancel.check()?;
        diagnostic::config(profile)?;
        let cancel = Cancellation::default();
        let epoch = {
            let mut state = self.state.lock().map_err(|_| Fault::Failed)?;
            if state.paused
                || state.trace_blocked
                || state.latest.is_none()
                || !state.observation.policy()?.diagnostics.contains(&"ETW")
            {
                return Err(Fault::Denied);
            }
            if state.trace.is_some() {
                return Err(Fault::Conflict);
            }
            state.trace = Some(cancel.clone());
            state.epoch
        };
        // Native confirmation and UAC run off the sampler and webview threads.
        // A single strong owner spans authorization, capture, and worker exit.
        let mut admitted = false;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            diagnostic::request_with_route(
                profile,
                route,
                &cancel,
                |_| {
                    self.cancel.check()?;
                    let owner = Arc::new(());
                    let (reply, rx) = mpsc::sync_channel(1);
                    self.control
                        .try_send(Control::Trace {
                            profile,
                            epoch,
                            owner: Arc::downgrade(&owner),
                            cancel: cancel.clone(),
                            reply,
                        })
                        .map_err(|_| Fault::Exhausted)?;
                    rx.recv_timeout(Duration::from_secs(2))
                        .map_err(|_| Fault::Timeout)??;
                    admitted = true;
                    Ok(owner)
                },
                || Ok(()),
            )
        }));
        cancel.cancel();
        let mut state = self.state.lock().map_err(|_| Fault::Failed)?;
        state.trace = None;
        if admitted && !matches!(&result, Ok(Ok(r)) if r.outcome() != "CleanupUnconfirmed") {
            state.trace_blocked = true;
        }
        match result {
            Ok(Ok(report)) => Ok(TraceAttempt {
                outcome: report.outcome(),
                report: Some(report),
                failure: None,
            }),
            Ok(Err(failure)) => Ok(TraceAttempt {
                outcome: if admitted {
                    "CleanupUnconfirmed"
                } else {
                    "NoReport"
                },
                report: None,
                failure: Some(failure),
            }),
            Err(_) => Err(Fault::Failed),
        }
    }

    pub fn shutdown(&self) {
        self.stop_trace();
        if let Some(w) = self.workers.lock().unwrap().take() {
            self.cancel.cancel();
            if let Ok(s) = self.state.lock() {
                s.power_epoch.cancel();
            }
            let _ = self.control.send(Control::Stop);
            let _ = w.sampling.join();
        }
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        self.shutdown()
    }
}
#[cfg(test)]
pub(crate) mod tests;
