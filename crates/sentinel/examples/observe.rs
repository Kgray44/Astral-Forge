//! Five read-only snapshots. Standard output is an optional private recording.
//! The run-scoped boot token deliberately prevents joining distinct invocations.
use astral_sentinel::{
    admission::{Budget, Conditions},
    hub::Hub,
    reference::Reference,
    runtime::Runtime,
    schedule::{Clock, Scheduler, SystemClock},
    sdk::{Session, Tape},
    v1::*,
};
use std::{
    collections::BTreeSet,
    io::Write,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
fn main() -> Result<(), Fault> {
    #[cfg(windows)]
    let _qualification = astral_sentinel::admission::machine::QualificationLease::acquire()?;
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| Fault::Invalid)?
        .as_nanos()
        .to_string();
    let clock = SystemClock::new(id.clone(), id);
    let cancel = Cancellation::default();
    let env = Conditions::default();
    let p = "windows.performance";
    let mut rt = Runtime::new(Hub::new(8, 1 << 20)?, Scheduler::new(2)?, clock.now()?)?;
    if std::env::args().nth(1).as_deref() == Some("--idle") {
        for _ in 0..4 {
            std::thread::sleep(Duration::from_secs(1))
        }
        return Ok(());
    }
    let budget = Budget {
        activities: BTreeSet::from([astral_sentinel::admission::Activity::Background]),
        period_us: 1_000_000,
        series: 3,
        duration_us: 15_000_000,
        write_bytes: [0; 2],
        exclusive: vec![],
    };
    rt.connect(p, Session::new(Reference), budget, &env, &cancel)?;
    let c = rt.hub().discover(p)?.clone();
    if rt.hub().health(p)?.state != Capability::Available {
        eprintln!("PSAPI capability {:?}", c.dependencies);
        return Err(Fault::Unsupported);
    }
    for m in &c.metrics {
        rt.configure(p, &m.id, 1_000_000)?;
    }
    let mut tape = Tape::new("os-smoke", c.clone())?;
    let mut costs = Vec::new();
    for i in 0..5 {
        if i != 0 {
            std::thread::sleep(Duration::from_secs(1))
        }
        let start = Instant::now();
        let result = rt.tick(clock.now()?, &env, &cancel, None)?;
        costs.push(start.elapsed().as_micros());
        let cursor = result.first().ok_or(Fault::Unavailable)?.1?;
        let (_, b) = rt.hub().evidence(cursor).ok_or(Fault::Unavailable)?;
        tape.record("os-smoke", &c, b)?;
    }
    tape.finish("os-smoke")?;
    let bytes = tape.encode()?;
    let mut replay = Hub::new(8, 1 << 20)?;
    let n = Tape::decode(&bytes)?.replay(&mut replay, &cancel)?;
    if replay.subscribe(0, 8)? != rt.hub().subscribe(0, 8)? || !rt.shutdown().is_empty() {
        return Err(Fault::Failed);
    }
    eprintln!(
        "replayed={n} series={} bytes={} acquisition_us={costs:?}",
        c.metrics.len(),
        bytes.len()
    );
    std::io::stdout()
        .write_all(&bytes)
        .map_err(|_| Fault::Failed)
}
