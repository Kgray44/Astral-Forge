//! T8 offline instrumentation. All provider, clock, recording and queue semantics belong to T0.
use astral_sentinel::{
    admission::{Activity, Budget, Conditions},
    hub::Hub,
    runtime::Runtime,
    schedule::Scheduler,
    sdk::{Session, Synthetic, Tape},
    v1::*,
};
use serde_json::{json, Value as Json};
use std::{collections::BTreeSet, io::Read, path::Path};

pub mod accuracy;
#[cfg(windows)]
pub mod windows;

pub fn stamp(mono_us: u64) -> Stamp {
    Stamp {
        boot: "fixture".into(),
        run: "t8".into(),
        mono_us,
        utc_us: 1_700_000_000_000_000 + mono_us,
    }
}

pub fn host() -> Result<Runtime, Fault> {
    Runtime::new(Hub::new(32, 2 << 20)?, Scheduler::new(4)?, stamp(0))
}

pub fn fixture(name: &str, count: usize) -> Result<Synthetic, Fault> {
    let mut source = Synthetic::new(count)?;
    source.catalog.provider = name.into();
    Ok(source)
}

/// Synthetic densities only. No benchmark lease, recording sink or hardware backend.
pub const MODES: [(&str, u64, usize); 5] = [
    ("passive", 5_000_000, 2),
    ("standard", 1_000_000, 8),
    ("engineering", 500_000, 16),
    ("benchmark", 200_000, 24),
    ("diagnostic", 100_000, 32),
];

pub fn exercise(mode: &str, cancel: &Cancellation) -> Result<Json, Fault> {
    let (_, period, width) = MODES
        .into_iter()
        .find(|p| p.0 == mode)
        .ok_or(Fault::Unsupported)?;
    let conditions = Conditions::default();
    let mut rt = host()?;
    for (name, n, p) in [("fast", width, period), ("slow", 1, 5_000_000)] {
        let s = fixture(name, n)?;
        let budget = Budget::observation(&s.catalog, p, n as u32, 20_000_000);
        rt.connect(name, Session::new(s), budget, &conditions, cancel)?;
        for i in 0..n {
            rt.configure(name, &format!("test.{i}"), p)?;
        }
    }
    let mut batches = 0;
    let mut samples = 0;
    let mut wire = 0;
    let mut peak = 0;
    let mut consumer = 0;
    let mut delivered = 0;
    // Two streams share the same host clock and bounded consumer. Poll every fourth tick.
    for i in 0..10_000_000 / period {
        for (_, cursor) in rt.tick(stamp(i * period), &conditions, cancel, None)? {
            let (cat, b) = rt.hub().evidence(cursor?).ok_or(Fault::Failed)?;
            if b.samples.iter().any(|s| s.quality != Quality::Good)
                || cat.metrics.iter().any(|m| m.class != Class::Synthetic)
            {
                return Err(Fault::Invalid);
            }
            wire += serde_json::to_vec(b).map_err(|_| Fault::Invalid)?.len();
            samples += b.samples.len();
            batches += 1;
        }
        peak = peak.max(rt.hub().retained().1);
        if i % 4 == 3 || i + 1 == 10_000_000 / period {
            let page = rt.hub().subscribe(consumer, 16)?;
            if page.lost != 0 {
                return Err(Fault::Exhausted);
            }
            consumer = page.cursor;
            delivered += page.batches.len();
        }
    }
    let (depth, bytes) = rt.hub().retained();
    let lost = rt.hub().subscribe(0, 1)?.lost;
    if samples != (10_000_000 / period) as usize * width + 2
        || delivered != batches
        || lost as usize + depth != batches
        || !rt.shutdown().is_empty()
    {
        return Err(Fault::Failed);
    }
    Ok(
        json!({"mode":mode,"synthetic":true,"virtual_us":10_000_000,"period_us":period,
        "series":width+1,"samples":samples,"batches":batches,"delivered":delivered,
        "dropped_series":rt.scheduler().dropped,"missed_periods":rt.scheduler().skipped,
        "batch_json_bytes":wire,"retained_batches":depth,"late_reader_lost":lost,
        "peak_retained_bytes":peak,"end_retained_bytes":bytes}),
    )
}

/// Validate and replay using the owning SDK. Reject truncation even for valid large tapes.
pub fn replay(raw: &[u8]) -> Result<Hub, Fault> {
    let tape = Tape::decode(raw)?;
    let load = || -> Result<Hub, Fault> {
        let mut hub = Hub::new(4096, 64 << 20)?;
        let n = tape.replay(&mut hub, &Cancellation::default())?;
        if n == 0 || hub.retained().0 != n {
            return Err(Fault::Exhausted);
        }
        Ok(hub)
    };
    let one = load()?;
    let two = load()?;
    for i in 1..=one.retained().0 as u64 {
        if one.evidence(i) != two.evidence(i) {
            return Err(Fault::Failed);
        }
    }
    Ok(one)
}

pub fn from_file(path: &Path) -> Result<Hub, Fault> {
    let f = std::fs::File::open(path).map_err(|_| Fault::Unavailable)?;
    if !f
        .metadata()
        .is_ok_and(|m| m.is_file() && m.len() <= MAX_FRAME as u64)
    {
        return Err(Fault::Invalid);
    }
    let mut bytes = Vec::new();
    f.take(MAX_FRAME as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Fault::Failed)?;
    replay(&bytes)
}

pub fn summarize(hub: &Hub) -> Result<Json, Fault> {
    let n = hub.retained().0;
    let mut qualities = std::collections::BTreeMap::new();
    let mut gaps = 0;
    for i in 1..=n as u64 {
        let (_, b) = hub.evidence(i).ok_or(Fault::Unavailable)?;
        gaps += usize::from(b.gap);
        for sample in &b.samples {
            *qualities
                .entry(format!("{:?}", sample.quality))
                .or_insert(0usize) += 1;
        }
    }
    Ok(json!({"batches":n,"gap_flags":gaps,"qualities":qualities,"replays":2}))
}

/// A synthetic policy fixture, never submitted to a hardware worker.
pub fn budget(activity: Activity) -> Budget {
    Budget {
        activities: BTreeSet::from([activity]),
        duration_us: 10_000_000,
        period_us: 1_000_000,
        series: 1,
        write_bytes: [0, 0],
        exclusive: vec![],
    }
}
