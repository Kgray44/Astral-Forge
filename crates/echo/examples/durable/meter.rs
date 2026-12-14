use super::workload::{CORE, RUN};
use astral_echo::{
    derived::Statistic,
    store::{HistoryReader, SECOND},
    v1::*,
};
use serde_json::{json, Value as Json};
use std::{
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::SeqCst},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Shared {
    pub finished: AtomicBool,
    pub second: AtomicU64,
    /// 0 idle, 1 ingestion, 2 retention.
    pub phase: AtomicU64,
    pub busy: AtomicU64,
}

pub fn percentiles(values: &mut [u64]) -> Json {
    if values.is_empty() {
        return Json::Null;
    }
    values.sort_unstable();
    let q = |p: usize| values[(values.len() * p).div_ceil(100) - 1];
    json!({"n":values.len(),"p50":q(50),"p95":q(95),"p99":q(99),"max":q(100)})
}

pub fn reader(mut conn: HistoryReader, stream: i64, shared: Arc<Shared>, analytics: bool) -> Json {
    let cancel = Cancellation::default();
    let mut times = Vec::new();
    let mut timeouts = 0;
    let mut writes = 0;
    let mut maintenance = 0;
    let mut simultaneous = 0;
    while !shared.finished.load(SeqCst) && times.len() + timeouts < 12000 {
        let second = shared.second.load(SeqCst);
        let w = Window {
            run: RUN.into(),
            provider: Some(CORE.into()),
            from_us: (second.saturating_sub(2)) * SECOND,
            through_us: (second + 1) * SECOND - 1,
            after: 0,
            limit: 64,
        };
        let phase = shared.phase.load(SeqCst);
        if shared.busy.fetch_add(1, SeqCst) > 0 {
            simultaneous += 1
        }
        let t = Instant::now();
        let result =
            if analytics {
                conn.track(
                    stream,
                    "synthetic.system.0.0",
                    &w,
                    Default::default(),
                    &cancel,
                )
                .and_then(|track| {
                    let n = track.points().len();
                    if n < 2 {
                        return Err(Fault::Unavailable);
                    }
                    let p = track.rolling(n - 1, n, Statistic::Percentile(0.95))?;
                    assert!((0.0..=100.0).contains(&p.value));
                    Ok(())
                })
            } else {
                conn.history(stream, &w, &cancel).map(|p| {
                    assert!(!p.batches.is_empty());
                    assert!(p.batches.iter().all(|b| b.provider == CORE
                        && (w.from_us..=w.through_us).contains(&b.stamp.mono_us)));
                })
            };
        let us = t.elapsed().as_micros() as u64;
        shared.busy.fetch_sub(1, SeqCst);
        match result {
            Ok(()) => times.push(us),
            Err(Fault::Timeout) => timeouts += 1,
            Err(e) => panic!("read failed {e:?}"),
        }
        writes += usize::from(phase == 1);
        maintenance += usize::from(phase == 2);
        thread::sleep(Duration::from_millis(if analytics { 29 } else { 23 }));
    }
    assert!(!times.is_empty());
    json!({"kind":if analytics{"series_p95"}else{"history"},"latency_us":percentiles(&mut times),"timeouts":timeouts,
        "started_during_ingest":writes,"started_during_retention":maintenance,"overlapping_reader":simultaneous})
}

pub fn bytes(path: &Path, suffix: &str) -> u64 {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    match std::fs::metadata(name) {
        Ok(m) => m.len(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => 0,
        Err(e) => panic!("metadata {e}"),
    }
}
pub fn files(path: &Path) -> [u64; 4] {
    ["", "-journal", "-wal", "-shm"].map(|s| bytes(path, s))
}
pub fn sample_files(path: &Path, shared: Arc<Shared>) -> [u64; 4] {
    let mut high = [0; 4];
    while !shared.finished.load(SeqCst) {
        for (peak, n) in high.iter_mut().zip(files(path)) {
            *peak = (*peak).max(n)
        }
        thread::sleep(Duration::from_millis(3));
    }
    high
}

#[cfg(target_os = "linux")]
fn cpu_us() -> u64 {
    let mut t = std::mem::MaybeUninit::<libc::timespec>::uninit();
    // SAFETY: valid process clock and output pointer. Only read on success.
    let stamp = unsafe {
        assert_eq!(
            libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, t.as_mut_ptr()),
            0
        );
        t.assume_init()
    };
    stamp.tv_sec as u64 * SECOND + stamp.tv_nsec as u64 / 1000
}
#[cfg(not(target_os = "linux"))]
fn cpu_us() -> u64 {
    unreachable!("hosted Linux only")
}

pub struct Meter {
    pub cpu: u64,
    pub written: u64,
    pub wchar: u64,
    pub calls: u64,
}
impl Meter {
    pub fn snapshot() -> Self {
        let io = std::fs::read_to_string("/proc/self/io").unwrap();
        let field = |key: &str| {
            io.lines()
                .find_map(|l| l.strip_prefix(key))
                .unwrap()
                .trim()
                .parse::<u64>()
                .unwrap()
        };
        Self {
            cpu: cpu_us(),
            written: field("write_bytes:"),
            wchar: field("wchar:"),
            calls: field("syscw:"),
        }
    }
}
