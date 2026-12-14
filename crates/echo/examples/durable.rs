//! Hosted qualification of Echo's real file path. Never run the durable driver on a workstation.
#![recursion_limit = "512"]
#[path = "durable/check.rs"]
mod check;
#[path = "durable/cycle.rs"]
mod cycle;
#[path = "durable/meter.rs"]
mod meter;
#[path = "durable/workload.rs"]
mod workload;

use astral_echo::{store::*, v1::*};
use meter::{Meter, Shared};
use serde_json::{json, Value as Json};
use std::{
    path::{Path, PathBuf},
    sync::{atomic::Ordering::SeqCst, Arc},
    thread,
    time::{Duration, Instant},
};
use workload::*;

const MIB: u64 = 1 << 20;
const DB_MIB: u64 = 192;
fn lease(bytes: u64) -> Result<(), Fault> {
    if bytes > (DB_MIB * 3 + 8) * MIB {
        Err(Fault::Exhausted)
    } else {
        Ok(())
    }
}
fn temp(pid: u32) -> PathBuf {
    let root = PathBuf::from(std::env::var_os("RUNNER_TEMP").expect("runner scratch"));
    assert!(root.is_absolute());
    root.join(format!("echo-mixed-{pid}"))
}
fn main() {
    assert!(
        cfg!(target_os = "linux")
            && std::env::var("GITHUB_ACTIONS").as_deref() == Ok("true")
            && std::env::var("RUNNER_ENVIRONMENT").as_deref() == Ok("github-hosted"),
        "hosted Linux qualification only"
    );
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() == 2 && args[0] == "crash" {
        let dir = temp(args[1].parse().unwrap());
        assert!(dir.join("owned").is_file());
        check::crash(&dir.join("history.sqlite"))
    }
    assert_eq!(args.len(), 3);
    let active: usize = args[0].parse().unwrap();
    assert!([1000, 5000, 10000].contains(&active));
    let scenario = args[1].as_str();
    assert!(["plain", "zlib", "paced", "control", "cycle"].contains(&scenario));
    let rep: u64 = args[2].parse().unwrap();
    assert!(rep < 3);
    if scenario == "control" {
        println!("{}", control(active, rep));
        return;
    }
    let dir = temp(std::process::id());
    std::fs::create_dir(&dir).unwrap();
    std::fs::File::create_new(dir.join("owned")).unwrap();
    let result = if scenario == "cycle" {
        assert_eq!((active, rep), (10000, 0));
        cycle::run(&dir.join("history.sqlite"))
    } else {
        run(&dir, active, scenario, rep)
    };
    // Only delete the files created by this trial. A failed run remains on the ephemeral VM.
    for name in ["history.sqlite", "pressure.sqlite", "owned"] {
        let p = dir.join(name);
        if p.exists() {
            std::fs::remove_file(p).unwrap()
        }
    }
    std::fs::remove_dir(dir).unwrap();
    println!("{}", result);
}

// Fresh process, identical traffic and independent digest work, no database or readers.
fn control(active: usize, rep: u64) -> Json {
    let before = Meter::snapshot();
    let mut sources = sources(active, rep + 17);
    let mut expected = check::Expected::default();
    for sec in 1..=SECONDS {
        for source in &mut sources {
            for frame in source.tick(sec) {
                expected.observe(&source.catalog, &frame);
            }
        }
    }
    let cpu = Meter::snapshot().cpu - before.cpu;
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let peak = status
        .lines()
        .find_map(|l| l.strip_prefix("VmHWM:"))
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .parse::<u64>()
        .unwrap()
        * 1024;
    assert!(peak < 512 * MIB);
    json!({"active":active,"mode":"control","rep":rep,"input_samples":expected.samples,
        "input_frames":expected.frames, "events":expected.events, "nulls":expected.nulls,
        "source_frame_bytes":expected.input_bytes,"source_catalog_bytes":expected.catalog_bytes,
        "cpu_us":cpu, "peak_rss":peak})
}

fn run(dir: &Path, active: usize, scenario: &str, rep: u64) -> Json {
    let path = dir.join("history.sqlite");
    let paced = scenario == "paced";
    let codec = if scenario == "plain" {
        Codec::Plain
    } else {
        Codec::Zlib
    };
    let cache = if std::env::var_os("ECHO_DEFAULT_CACHE").is_some() {
        StorageBudget::default().writer_cache_kib
    } else {
        12288
    };
    let config = StorageBudget {
        policy: Policy {
            mib: DB_MIB,
            raw_us: RAW,
            codec,
            ..Default::default()
        },
        queue_items: 192,
        writer_cache_kib: cache,
        queue_bytes: 16 << 20,
        commit_frames: 8,
        ..Default::default()
    };
    let mut db = config.open(&path, lease).unwrap();
    let initial = db.layout().unwrap();
    assert_eq!(initial.journal_mode, "delete");
    assert_eq!(initial.synchronous, 2);
    assert_eq!(initial.cache_size, -i64::from(cache));
    let mut inbox = config.inbox().unwrap();
    let cancel = Cancellation::default();
    let shared = Arc::new(Shared::default());
    let observer = thread::spawn({
        let state = shared.clone();
        let p = path.clone();
        move || meter::sample_files(&p, state)
    });
    let mut readers = Vec::new();
    let mut expected = check::Expected::default();
    let mut ingest_us = Vec::new();
    let mut work_us = Vec::new();
    let mut maintenance_us = Vec::new();
    let mut growth = Vec::new();
    let mut windows = Vec::new();
    let mut peak = 0;
    let mut compacted = 0;
    let mut overdue = 0;
    let mut baseline = None;
    let mut burst = Vec::new();
    let mut deadlines = Vec::new();
    let mut max_live_bytes = 0;
    let before = Meter::snapshot();
    let start = Instant::now();
    let mut sources = sources(active, rep + 17);
    let catalog_us = start.elapsed().as_micros() as u64;
    let mut window_start = start;
    let mut window_samples = 0;
    for sec in 1..=SECONDS {
        let tick = Instant::now();
        let mut inserted = 0;
        let frame_start = expected.frames;
        let mut bytes = 0;
        for source in &mut sources {
            let frames = source.tick(sec);
            if frames.is_empty() {
                continue;
            }
            for b in &frames {
                expected.observe(&source.catalog, b);
                inserted += b.samples.len() as u64;
            }
            let t = Instant::now();
            shared.phase.store(1, SeqCst);
            for b in frames {
                inbox.offer(source.catalog.clone(), b, Tier::Raw).unwrap()
            }
            bytes = bytes.max(inbox.metrics().queue_bytes);
            inbox.flush(&mut db, &cancel).unwrap();
            shared.phase.store(0, SeqCst);
            ingest_us.push(t.elapsed().as_micros() as u64);
        }
        max_live_bytes = max_live_bytes.max(bytes);
        window_samples += inserted;
        shared.second.store(sec, SeqCst);
        if sec == 1 {
            let first = db
                .streams(0, 16)
                .unwrap()
                .into_iter()
                .find(|s| s.provider == CORE)
                .unwrap()
                .id;
            for analytics in [false, true] {
                let reader = db.reader().unwrap();
                let state = shared.clone();
                readers.push(thread::spawn(move || {
                    meter::reader(reader, first, state, analytics)
                }));
            }
        }
        if sec == RAW / SECOND {
            // At this boundary no raw observation has expired. Count physical pages including
            // indexes and catalog metadata against every sample retained at this moment.
            let layout = db.layout().unwrap();
            let file = layout.database_bytes;
            let files = meter::files(&path);
            assert_eq!(layout.frames, expected.frames);
            baseline = Some(
                json!({"at_second":sec,"file_bytes":file,"files":files,"samples":expected.samples,
                "file_bytes_per_sample":file as f64/expected.samples as f64,"layout":layout,
                "source_frame_bytes":expected.input_bytes,"source_catalog_bytes":expected.catalog_bytes}),
            );
        }
        let watermark = DAY + (sec + 1) * SECOND - 1;
        for step in 0..32 {
            let t = Instant::now();
            shared.phase.store(2, SeqCst);
            let p = db.maintain(watermark, &cancel).unwrap();
            shared.phase.store(0, SeqCst);
            if p.compacted == 0 {
                break;
            }
            maintenance_us.push(t.elapsed().as_micros() as u64);
            compacted += p.compacted as u64;
            assert!(step < 31, "retention backlog");
        }
        let costs = db.costs().unwrap();
        peak = peak.max(costs.peak_resident_bytes.unwrap());
        assert!(peak < 512 * MIB);
        let current = Meter::snapshot();
        assert!(
            current.written - before.written < 2048 * MIB,
            "process storage write ceiling"
        );
        assert!(start.elapsed() < Duration::from_secs(135), "case deadline");
        let us = tick.elapsed().as_micros() as u64;
        work_us.push(us);
        if sec % 15 == 0 {
            burst.push(
                json!({"s":sec,"samples":inserted,"frames":expected.frames-frame_start,"us":us}),
            )
        }
        if paced {
            let target = start + Duration::from_secs(sec);
            let now = Instant::now();
            if now > target {
                overdue += 1;
                deadlines.push((now - target).as_micros() as u64)
            } else {
                thread::sleep(target - now)
            }
        }
        if sec % 10 == 0 {
            let elapsed = window_start.elapsed();
            windows.push((window_samples as f64 / elapsed.as_secs_f64()).round() as u64);
            growth.push(meter::files(&path));
            window_start = Instant::now();
            window_samples = 0;
        }
    }
    inbox.close(&mut db, &cancel).unwrap();
    let elapsed = start.elapsed();
    let after = Meter::snapshot();
    shared.finished.store(true, SeqCst);
    let queries: Vec<_> = readers.into_iter().map(|r| r.join().unwrap()).collect();
    let peaks = observer.join().unwrap();
    let costs = db.costs().unwrap();
    let layout = db.layout().unwrap();
    assert_eq!(expected.compacted, compacted);
    assert_eq!(costs.committed, expected.samples);
    assert_eq!(costs.rejected + inbox.metrics().dropped, 0);
    assert_eq!(inbox.metrics().queue_bytes, 0);
    assert_eq!(layout.frames, expected.retained_frames);
    assert!(layout.summaries > 0 && layout.database_bytes <= DB_MIB * MIB);
    assert_eq!(layout.synchronous, 2);
    assert!(peaks.iter().sum::<u64>() < config.policy.reservation());
    assert_eq!(expected.generation_count, 10);
    assert!(
        queries
            .iter()
            .map(|q| q["overlapping_reader"].as_u64().unwrap())
            .sum::<u64>()
            > 0
    );
    let closing = Instant::now();
    drop(db);
    let close_us = closing.elapsed().as_micros() as u64;
    let closed = meter::files(&path);
    assert_eq!(layout.database_bytes, closed[0]);
    assert_eq!(closed[1..], [0, 0, 0]);
    let through_close = Meter::snapshot().written - before.written;
    let recovery = check::recovery(&path, config, &expected);
    let pressure = if paced {
        check::pressure(&dir.join("pressure.sqlite"))
    } else {
        Json::Null
    };
    let cpu = after.cpu - before.cpu;
    let writes = after.written - before.written;
    let seconds = elapsed.as_secs_f64();
    let retained = expected.retained_samples;
    json!({"active":active,"mode":scenario,"rep":rep,"virtual_seconds":SECONDS,"catalog_series":18013,
        "epochs":expected.generation_count,"catalog_build_us":catalog_us,"input_frames":expected.frames,
        "input_samples":expected.samples,"events":expected.events,"nulls":expected.nulls,
        "elapsed_us":elapsed.as_micros() as u64,"samples_s":(expected.samples as f64/seconds).round() as u64,
        "ten_second_rates":windows,"work_us":meter::percentiles(&mut work_us),
        "offer_and_flush_us":meter::percentiles(&mut ingest_us),"overdue":overdue,
        "lateness_us":meter::percentiles(&mut deadlines),"bursts":burst,
        "commits":costs.writes.calls,"write_transaction_us":costs.writes.total_us,
        "enqueue_us":inbox.metrics().ingestion.total_us,"peak_queue_bytes":max_live_bytes,
        "dropped":inbox.metrics().dropped,"rejected":costs.rejected,
        "cpu_us":cpu,"core_equivalents":cpu as f64/(seconds*1e6),"peak_rss":peak,
        "io":{"write_bytes":writes,"wchar":after.wchar-before.wchar,"syscw":after.calls-before.calls,
            "through_close_bytes":through_close,"close_us":close_us,"closed":closed,
            "writes_per_input_byte":writes as f64/expected.input_bytes as f64},
        "reads":queries,"before_expiry":baseline,"compacted":compacted,
        "rollup_step_us":meter::percentiles(&mut maintenance_us),"maintenance_us":costs.maintenance.total_us,
        "layout":layout,"retained_samples":retained,
        "final_bytes_per_raw_or_event":layout.database_bytes as f64/retained as f64,
        "retained_frame_json":expected.retained_bytes,"source_frame_bytes":expected.input_bytes,
        "source_catalog_bytes":expected.catalog_bytes,"initial_bytes":initial.database_bytes,
        "growth":growth,"sampled_peaks":peaks,"recovery":recovery,"pressure":pressure})
}
