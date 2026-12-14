//! Bounded synthetic dispatch, fanout, queued writes and exact Echo reads.
//! Hosted comparisons use one process. Timing never drives the provider clock.
use astral_echo::{
    runtime::Inbox,
    store::{Policy, Store, Tier},
};
use astral_qualification::{fixture, host, stamp, MODES};
use astral_sentinel::{
    admission::{Budget, Conditions},
    sdk::Session,
    v1::*,
};
use serde_json::{json, Value as Json};
use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};

const SPAN: u64 = 20_000_000;
const SLOW: u64 = 5_000_000;
const QUEUE: usize = 16;
const BYTES: usize = 2 << 20;

#[cfg(windows)]
fn meter() -> Result<Json, Fault> {
    let r = astral_qualification::windows::snapshot()?;
    Ok(
        json!({"rss_bytes":r.rss, "handles":r.handles, "write_transfer_bytes":r.written,
        "cpu_ticks_100ns":r.cpu_ticks}),
    )
}
#[cfg(not(windows))]
fn meter() -> Result<Json, Fault> {
    let field = |file: &str, name: &str| -> Option<u64> {
        let content = fs::read_to_string(file).ok()?;
        content
            .lines()
            .find_map(|s| s.strip_prefix(name))?
            .split_whitespace()
            .next()?
            .parse()
            .ok()
    };
    Ok(json!({
        "rss_bytes":field("/proc/self/status","VmRSS:").map(|kib|kib*1024),
        "storage_write_bytes":field("/proc/self/io","write_bytes:"),
        "fds":fs::read_dir("/proc/self/fd").ok().map(|dir|dir.count())
    }))
}

fn p95(values: &mut [u64]) -> Option<u64> {
    values.sort_unstable();
    values
        .get((values.len() * 95).div_ceil(100).checked_sub(1)?)
        .copied()
}

fn open(path: Option<&Path>) -> Result<Store, Fault> {
    let policy = Policy {
        mib: 4,
        ..Default::default()
    };
    match path {
        None => Store::memory(policy),
        Some(path) => Store::open(path, policy, |bytes| {
            if bytes > 20 << 20 {
                return Err(Fault::Exhausted);
            }
            Ok(())
        }),
    }
}

fn history(db: &mut Store, batches: &[Batch], cancel: &Cancellation) -> Result<Json, Fault> {
    let streams = db.streams(0, 8)?;
    assert_eq!(streams.len(), 2);
    let mut times = vec![];
    let mut seen = 0;
    for stream in streams {
        let expected: Vec<_> = batches
            .iter()
            .filter(|b| b.provider == stream.provider)
            .collect();
        let mut window = Window {
            run: "t8".into(),
            provider: Some(stream.provider),
            from_us: 0,
            through_us: SPAN,
            after: 0,
            limit: 16,
        };
        for chunk in expected.chunks(16) {
            let t = Instant::now();
            let page = db.history(stream.id, &window, cancel)?;
            times.push(t.elapsed().as_micros() as u64);
            assert!(page.cursor > window.after);
            assert_eq!(page.lost, 0);
            assert_eq!(page.batches.iter().collect::<Vec<_>>(), chunk);
            seen += page.batches.len();
            window.after = page.cursor;
        }
        assert!(db.history(stream.id, &window, cancel)?.batches.is_empty());
    }
    assert_eq!(seen, batches.len());
    Ok(json!({"verified_batches":seen,"query_p95_us":p95(&mut times),"queries":times.len()}))
}

// Isolate commit size using the same ordered batches and Store::append in both arms.
// Never group across a stream boundary. This compares offline writes, not a live policy.
fn write_comparison(
    hub: &astral_sentinel::hub::Hub,
    batches: &[Batch],
    path: Option<&Path>,
    reverse: bool,
    deadline: Instant,
) -> Result<Json, Fault> {
    let mut rows = vec![];
    let cancel = Cancellation::default();
    for size in if reverse { [8, 1] } else { [1, 8] } {
        let target = path.map(|p| p.with_extension(format!("group-{size}.sqlite")));
        let mut db = open(target.as_deref())?;
        let before = meter()?;
        let start = Instant::now();
        let mut commits = 0;
        for group in batches.chunk_by(|a, b| {
            a.provider == b.provider
                && a.generation == b.generation
                && a.stamp.run == b.stamp.run
                && a.stamp.boot == b.stamp.boot
                && !b.gap
        }) {
            let catalog = hub.discover(&group[0].provider)?;
            for chunk in group.chunks(size) {
                if Instant::now() >= deadline {
                    return Err(Fault::Timeout);
                }
                db.append(catalog, chunk, Tier::Raw, &cancel)?;
                commits += 1;
            }
        }
        let elapsed = start.elapsed().as_micros() as u64;
        let after = meter()?;
        let costs = db.costs()?;
        assert_eq!(costs.writes.calls, commits);
        assert_eq!(costs.committed, 6404);
        assert_eq!(costs.dropped + costs.rejected, 0);
        if target.is_some() {
            drop(db);
            db = open(target.as_deref())?;
        }
        let checked = history(&mut db, batches, &cancel)?;
        rows.push(
            json!({"max_group":size,"writes":commits,"before":before,"after":after,
        "db_bytes":costs.database_bytes, "elapsed_us":elapsed, "history":checked}),
        );
    }
    Ok(Json::Array(rows))
}

fn trial(
    mode: usize,
    rep: usize,
    storage: bool,
    path: Option<&Path>,
    deadline: Instant,
) -> Result<(String, Json), Fault> {
    let (_, period, width) = MODES[mode];
    let cancel = Cancellation::default();
    let conditions = Conditions::default();
    let mut rt = host()?;
    let mut wire = String::new();
    for (name, n, p) in [("fast", width, period), ("slow", 1, SLOW)] {
        let provider = fixture(name, n)?;
        let lease = Budget::observation(&provider.catalog, p, n as u32, SPAN + SLOW);
        rt.connect(name, Session::new(provider), lease, &conditions, &cancel)?;
        for i in 0..n {
            rt.configure(name, &format!("test.{i}"), p)?;
        }
        let catalog = rt.hub().discover(name)?;
        wire.push_str(&json!(Envelope::new(catalog)).to_string());
        wire.push('\n');
    }
    let mut store = if storage { Some(open(path)?) } else { None };
    let mut inbox = Inbox::new(QUEUE, BYTES)?;
    let mut peak = 0;
    let mut consumer = 0;
    let mut delivered = Vec::new();
    let mut dispatch = vec![];
    let mut flush = vec![];
    let mut growth = vec![];
    let mut peak_rss = 0;
    let before = meter()?;
    let start = Instant::now();
    for tick in 0..SPAN / period {
        if Instant::now() >= deadline {
            return Err(Fault::Timeout);
        }
        let call = Instant::now();
        let results = rt.tick(stamp(tick * period), &conditions, &cancel, None)?;
        dispatch.push(call.elapsed().as_micros() as u64);
        for (_, result) in results {
            let cursor = result?;
            if storage {
                inbox.capture(rt.hub(), cursor, Tier::Raw)?;
                peak = peak.max(inbox.metrics().queue_depth);
            }
        }
        if (tick + 1) % 8 == 0 || ((tick + 1) * period).is_multiple_of(SLOW) {
            let page = rt.hub().subscribe(consumer, QUEUE as u16)?;
            assert_eq!(page.lost, 0);
            consumer = page.cursor;
            wire.push_str(&json!(Envelope::new(&page)).to_string());
            wire.push('\n');
            assert!(wire.len() < MAX_FRAME);
            delivered.extend(page.batches);
            if let Some(db) = &mut store {
                let t = Instant::now();
                inbox.flush(db, &cancel)?;
                flush.push(t.elapsed().as_micros() as u64);
            }
            if let Some(rss) = meter()?["rss_bytes"].as_u64() {
                peak_rss = peak_rss.max(rss);
            }
        }
        if ((tick + 1) * period).is_multiple_of(SLOW) {
            if let Some(db) = &store {
                growth.push(db.costs()?.database_bytes);
            }
        }
    }
    let elapsed = start.elapsed();
    let after = meter()?;
    assert_eq!(rt.scheduler().skipped, 0);
    assert_eq!(rt.scheduler().dropped, 0);
    assert!(rt.shutdown().is_empty());
    let samples = delivered.iter().map(|b| b.samples.len()).sum::<usize>();
    assert_eq!(
        samples,
        (SPAN / period) as usize * width + (SPAN / SLOW) as usize
    );
    assert_eq!(delivered.len(), (SPAN / period + SPAN / SLOW) as usize);
    let mut result = json!({"before":before,"after":after,"wall_us":elapsed.as_micros() as u64,
        "rss_flush_sample_max":(peak_rss>0).then_some(peak_rss),
        "dispatch_p95_us":p95(&mut dispatch), "batches":delivered.len(),"samples":samples,
        "skipped":rt.scheduler().skipped,"dropped":rt.scheduler().dropped});
    if let Some(mut db) = store {
        inbox.close(&mut db, &cancel)?;
        let costs = db.costs()?;
        let stats = inbox.metrics();
        assert_eq!(costs.committed, samples as u64);
        assert_eq!(costs.rejected + costs.dropped + stats.dropped, 0);
        assert_eq!(stats.queue_depth + stats.queue_bytes, 0);
        assert!(stats.peak_queue_bytes <= BYTES && peak <= QUEUE);
        assert_eq!(growth.len(), 4);
        assert!(growth.iter().all(|n| *n <= 4 << 20));
        if path.is_some() {
            drop(db);
            db = open(path)?;
        }
        result["echo"] = json!({"history":history(&mut db,&delivered,&cancel)?,
            "queue_peak":peak,"queue_peak_bytes":stats.peak_queue_bytes,"queue_end":stats.queue_depth,
            "dropped":stats.dropped,"writes":costs.writes.calls,"flush_p95_us":p95(&mut flush),
            "db_bytes_5s":growth, "reopened":path.is_some()});
    }
    if storage && MODES[mode].0 == "diagnostic" {
        result["write_comparison"] =
            write_comparison(rt.hub(), &delivered, path, !rep.is_multiple_of(2), deadline)?;
    }
    Ok((wire, result))
}

fn main() -> Result<(), Fault> {
    let suite = match std::env::args().nth(1).as_deref() {
        Some("--check") => false,
        Some("--hosted") if std::env::var("GITHUB_ACTIONS").as_deref() == Ok("true") => true,
        _ => return Err(Fault::Denied),
    };
    let scratch = if suite && cfg!(target_os = "linux") {
        let folder = std::env::current_dir()
            .map_err(|_| Fault::Unavailable)?
            .join("echo-qualification");
        fs::create_dir(&folder).map_err(|_| Fault::Conflict)?;
        Some(folder)
    } else {
        None
    };
    let deadline = Instant::now() + Duration::from_secs(90);
    for rep in 0..if suite { 4 } else { 1 } {
        for index in 0..MODES.len() {
            let mode = if rep % 2 == 0 {
                index
            } else {
                MODES.len() - 1 - index
            };
            let folder = scratch
                .as_ref()
                .map(|root| root.join(format!("{rep}-{mode}.sqlite")));
            let path = folder.as_deref();
            let first = (index + rep) % 2 == 0;
            let a = trial(mode, rep, first, path, deadline)?;
            let b = trial(mode, rep, !first, path, deadline)?;
            if a.0 != b.0 {
                return Err(Fault::Failed);
            }
            let (base, candidate) = if first { (b.1, a.1) } else { (a.1, b.1) };
            let (label, period, width) = MODES[mode];
            println!(
                "{}",
                json!({"rep":rep,"mode":label,"period_us":period,"width":width,
                "echo_first":first,"wire":a.0,"base":base,"candidate":candidate,"closed":meter()?})
            );
        }
    }
    Ok(())
}
