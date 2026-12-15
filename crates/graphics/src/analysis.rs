//! Analytics over recorded or live Sentinel events. One analyzer per task and run.
use super::*;
use serde::Serialize;

pub const MAX_ROWS: usize = 32_768;
const MAX_CHAINS: usize = 64;

#[derive(Debug, Serialize)]
pub struct Statistics {
    pub n: usize,
    pub mean_fps: f64,
    pub median_fps: f64,
    pub low_1_fps: Option<f64>,
    pub low_01_fps: Option<f64>,
    pub mean_ms: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub p999_ms: f64,
    pub variance_ms2: f64,
    pub stddev_ms: f64,
    pub pacing_cv: f64,
    pub slow_threshold_ms: f64,
    pub slow_frames: usize,
    pub stutter_episodes: usize,
    pub episodes_per_min: f64,
    pub longest_slow_run: usize,
}

pub fn statistics(intervals: &[Option<f64>]) -> Result<Option<Statistics>, Fault> {
    if intervals.len() > MAX_ROWS {
        return Err(Fault::Exhausted);
    }
    let mut sorted: Vec<_> = intervals.iter().flatten().copied().collect();
    let n = sorted.len();
    if n == 0 {
        return Ok(None);
    }
    if sorted.iter().any(|d| !(0.000001..=86400000.).contains(d)) {
        return Err(Fault::Invalid);
    }
    sorted.sort_unstable_by(f64::total_cmp);
    let sum: f64 = sorted.iter().sum();
    let mean = sum / n as f64;
    let variance = sorted.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n as f64;
    let quantile = |p: usize| sorted[(p * n).div_ceil(1000) - 1];
    let median = (sorted[(n - 1) / 2] + sorted[n / 2]) * 0.5;
    let threshold = 2.0 * median;
    let low = |den: usize| {
        (n >= den).then(|| {
            let count = n.div_ceil(den);
            1000. * count as f64 / sorted[n - count..].iter().sum::<f64>()
        })
    };
    let (mut slow, mut streak, mut longest, mut episodes) = (0, 0, 0, 0);
    for d in intervals {
        if d.is_some_and(|x| x > threshold) {
            slow += 1;
            if streak == 0 {
                episodes += 1
            }
            streak += 1;
            longest = longest.max(streak)
        } else {
            streak = 0
        }
    }
    Ok(Some(Statistics {
        n,
        mean_fps: 1000. / mean,
        median_fps: 500. / sorted[(n - 1) / 2] + 500. / sorted[n / 2],
        low_1_fps: low(100),
        low_01_fps: low(1000),
        mean_ms: mean,
        p50_ms: median,
        p95_ms: quantile(950),
        p99_ms: quantile(990),
        p999_ms: quantile(999),
        variance_ms2: variance,
        stddev_ms: variance.sqrt(),
        pacing_cv: variance.sqrt() / mean,
        slow_threshold_ms: threshold,
        slow_frames: slow,
        stutter_episodes: episodes,
        episodes_per_min: 60000. * episodes as f64 / sum,
        longest_slow_run: longest,
    }))
}

#[derive(Default, Serialize)]
struct Breakdown {
    rows: usize,
    display_changes: usize,
    over_nominal_period: Option<usize>,
    undisplayed_v2: Option<usize>,
    missing_display_timestamp: Option<usize>,
    hybrid_copies: Option<usize>,
    tearing_permitted: Option<usize>,
    generated: Option<usize>,
    unknown_type: usize,
    composed: Option<usize>,
}

#[derive(Default)]
struct Chain {
    broken: bool,
    last_qpc: Option<u64>,
    presented: Vec<Option<f64>>,
    displayed: Vec<Option<f64>>,
    application: Vec<Option<f64>>,
    counts: Breakdown,
    groups: BTreeMap<String, Breakdown>,
    measurements: BTreeMap<String, (usize, f64)>,
}

#[derive(Serialize)]
pub struct Report {
    pub presented: Option<Statistics>,
    pub displayed: Option<Statistics>,
    pub application: Option<Statistics>,
    counts: Breakdown,
    by_mode_type_source: BTreeMap<String, Breakdown>,
    pub means_ms: BTreeMap<String, (usize, f64)>,
}

pub struct Analysis {
    hz: Option<f64>,
    frequency: u64,
    rows: usize,
    chains: BTreeMap<String, Chain>,
    last: Option<(u64, Stamp)>,
}

impl Analysis {
    pub fn new(hz: Option<f64>, frequency: u64) -> Result<Self, Fault> {
        if hz.is_some_and(|n| !(1.0..=2000.).contains(&n)) || frequency == 0 {
            return Err(Fault::Invalid);
        }
        Ok(Self {
            hz,
            frequency,
            rows: 0,
            chains: BTreeMap::new(),
            last: None,
        })
    }

    pub fn push(&mut self, b: &Batch) -> Result<(), Fault> {
        if b.provider != NAME
            || b.provider_version != VERSION_ID
            || b.sequence == 0
            || b.generation == 0
            || b.stamp.mono_us > MAX_SAFE_INTEGER
            || b.stamp.utc_us > MAX_SAFE_INTEGER
            || b.stamp.utc_us == 0
            || !token(&b.stamp.boot)
            || !token(&b.stamp.run)
            || self.last.as_ref().is_some_and(|(s, t)| {
                *s >= b.sequence
                    || t.run != b.stamp.run
                    || t.boot != b.stamp.boot
                    || t.mono_us > b.stamp.mono_us
            })
        {
            return Err(Fault::Invalid);
        }
        if self.rows >= MAX_ROWS {
            return Err(Fault::Exhausted);
        }
        self.rows += 1;
        let gap = b.gap
            || self
                .last
                .as_ref()
                .is_some_and(|(_, old)| b.stamp.discontinuity(old))
            || self
                .last
                .as_ref()
                .is_some_and(|(s, _)| s.checked_add(1) != Some(b.sequence));
        self.last = Some((b.sequence, b.stamp.clone()));
        if gap {
            for c in self.chains.values_mut() {
                c.last_qpc = None;
                c.broken = true;
            }
        }
        let sample = |id: &str| b.samples.iter().find(|s| s.id == id);
        let get = |id: &str| {
            sample(id)
                .filter(|s| s.quality == Quality::Good)
                .and_then(|s| s.value.as_ref())
        };
        let number = |id: &str| match get(id) {
            Some(Value::Gauge(x)) => Some(*x),
            _ => None,
        };
        let text = |id: &str| match get(id) {
            Some(Value::Enumeration(x)) => Some(x.as_str()),
            _ => None,
        };
        let flag = |id: &str| matches!(get(id), Some(Value::Boolean(true)));
        if b.samples.iter().all(|s| s.quality == Quality::Stale) {
            return Ok(());
        }
        let addr = text("SwapChainAddress").ok_or(Fault::Invalid)?;
        if !self.chains.contains_key(addr) && self.chains.len() >= MAX_CHAINS {
            return Err(Fault::Exhausted);
        }
        let c = self.chains.entry(addr.into()).or_default();
        let gap = std::mem::take(&mut c.broken) || gap;
        let mode = text("PresentMode").unwrap_or("unavailable");
        let ty = text("FrameType").unwrap_or("unavailable");
        let source = text("VidPnSourceId").unwrap_or("unavailable");
        let group = format!("{mode} | {ty} | {source}");
        if !c.groups.contains_key(&group) && c.groups.len() >= 256 {
            return Err(Fault::Exhausted);
        }
        let qpc = |key: &str| {
            text(key)
                .and_then(|v| v.parse::<u64>().ok())
                .filter(|t| *t > 0)
        };
        let current = qpc("TimeInQPC").or_else(|| qpc("CPUStartQPC"));
        let prior = c.last_qpc;
        if current.zip(prior).is_some_and(|(x, y)| x < y) {
            return Err(Fault::Invalid);
        }
        c.last_qpc = current;
        let positive = |x: &f64| *x > 0.;
        let present = number("MsBetweenPresents").filter(positive);
        let display = number("MsBetweenDisplayChange")
            .or_else(|| number("DisplayedTime"))
            .filter(positive);
        let app = number("MsBetweenAppStart")
            .or_else(|| number("FrameTime"))
            .filter(positive);
        let new_present = current.is_some() && current != prior;
        c.presented.push(present.filter(|_| new_present && !gap));
        c.displayed.push(display.filter(|_| !gap));
        c.application
            .push(app.filter(|_| ty == "Application" && !gap));
        for counts in [&mut c.counts, c.groups.entry(group).or_default()] {
            counts.rows += 1;
            counts.display_changes += usize::from(display.is_some());
            for (key, total) in [
                ("DisplayedTime", &mut counts.undisplayed_v2),
                ("MsUntilDisplayed", &mut counts.missing_display_timestamp),
            ] {
                if let Some(s) =
                    sample(key).filter(|s| matches!(s.quality, Quality::Good | Quality::Missing))
                {
                    *total.get_or_insert(0) += usize::from(s.quality == Quality::Missing)
                }
            }
            if matches!(
                ty,
                "Intel XeSS-FG" | "AMD AFMF" | "Repeated" | "Application"
            ) {
                *counts.generated.get_or_insert(0) +=
                    usize::from(matches!(ty, "Intel XeSS-FG" | "AMD AFMF"));
            }
            counts.unknown_type += usize::from(!matches!(
                ty,
                "Intel XeSS-FG" | "AMD AFMF" | "Repeated" | "Application"
            ));
            for (key, total) in [
                ("HybridPresent", &mut counts.hybrid_copies),
                ("AllowsTearing", &mut counts.tearing_permitted),
            ] {
                if get(key).is_some() {
                    *total.get_or_insert(0) += usize::from(flag(key))
                }
            }
            if text("PresentMode").is_some() {
                *counts.composed.get_or_insert(0) += usize::from(mode.starts_with("Composed:"));
            }
            if let (Some(hz), Some(d)) = (self.hz, display.filter(|_| !gap)) {
                *counts.over_nominal_period.get_or_insert(0) += usize::from(d > 1000. / hz + 0.1);
            }
        }
        let mut add = |id: &str, x: f64| {
            let entry = c.measurements.entry(id.into()).or_default();
            entry.0 += 1;
            entry.1 += x;
        };
        for s in &b.samples {
            if let Some(Value::Gauge(x)) = s.value {
                if s.quality == Quality::Good
                    && !matches!(s.id.as_str(), "SyncInterval" | "PresentFlags")
                {
                    add(&s.id, x)
                }
            }
        }
        if let (Some(start), Some(p), Some(until)) = (
            qpc("CPUStartQPC"),
            qpc("TimeInQPC"),
            number("MsUntilDisplayed"),
        ) {
            if let Some(delta) = p.checked_sub(start) {
                add(
                    "derived.cpu_start_to_display",
                    delta as f64 * 1000. / self.frequency as f64 + until,
                )
            }
        }
        Ok(())
    }

    pub fn finish(self) -> Result<BTreeMap<String, Report>, Fault> {
        if self.chains.is_empty() {
            return Err(Fault::Unavailable);
        }
        self.chains
            .into_iter()
            .map(|(addr, c)| {
                Ok((
                    addr,
                    Report {
                        presented: statistics(&c.presented)?,
                        displayed: statistics(&c.displayed)?,
                        application: statistics(&c.application)?,
                        counts: c.counts,
                        by_mode_type_source: c.groups,
                        means_ms: c
                            .measurements
                            .into_iter()
                            .map(|(id, (n, sum))| (id, (n, sum / n as f64)))
                            .collect(),
                    },
                ))
            })
            .collect()
    }
}
