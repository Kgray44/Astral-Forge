//! Workload shape and matched, paired recording comparisons.
use crate::{
    derived::{percentile, Statistic},
    store::Store,
    track::Track,
    v1::*,
};
use serde::{Deserialize, Serialize};

/// Opaque, non-secret experiment labels supplied by the benchmark owner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Environment {
    pub workload: String,
    pub hardware: String,
    pub power: String,
    pub cooling: String,
    pub driver: String,
    pub profile: String,
    pub build: String,
    pub background: String,
    pub protocol: String,
    pub intervention: String,
}
impl Environment {
    pub(crate) fn validate(&self) -> Result<(), Fault> {
        for key in [
            &self.workload,
            &self.hardware,
            &self.power,
            &self.cooling,
            &self.driver,
            &self.profile,
            &self.build,
            &self.background,
            &self.protocol,
            &self.intervention,
        ] {
            if key.is_empty()
                || key.len() > 128
                || !key
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            {
                return Err(Fault::Invalid);
            }
        }
        Ok(())
    }
    fn matched(&self, other: &Self) -> Result<(), Fault> {
        let mut control = self.clone();
        control.intervention = other.intervention.clone();
        if &control != other
            || [
                &self.workload,
                &self.hardware,
                &self.power,
                &self.cooling,
                &self.driver,
                &self.profile,
                &self.build,
                &self.background,
                &self.protocol,
            ]
            .iter()
            .any(|v| {
                ["unknown", "unavailable", "unset"]
                    .iter()
                    .any(|s| v.eq_ignore_ascii_case(s))
            })
        {
            return Err(Fault::Incompatible);
        }
        Ok(())
    }
}
#[derive(Debug, Serialize, PartialEq)]
pub struct Feature {
    pub provider: String,
    pub provider_version: String,
    pub device: String,
    pub descriptor: Descriptor,
    pub samples: usize,
    pub mean: f64,
    pub p95: f64,
    pub average_step: f64,
    pub quarters: [f64; 4],
}
#[derive(Debug, Serialize)]
pub struct Fingerprint {
    pub version: u16,
    pub duration_us: u64,
    pub completed_operations: u64,
    pub features: Vec<Feature>,
}
fn same_measurement(a: &Track, b: &Track) -> bool {
    a.source.provider == b.source.provider
        && a.source.version == b.source.version
        && a.source.device == b.source.device
        && a.source.descriptor == b.source.descriptor
}
impl Fingerprint {
    /// Equal-cadence gauge tracks only. No zero filling or resampling over gaps.
    pub fn build(tracks: &[&Track], completed_operations: u64) -> Result<Self, Fault> {
        if tracks.is_empty() || tracks.len() > 32 || completed_operations > MAX_SAFE_INTEGER {
            return Err(Fault::Invalid);
        }
        let base = tracks[0];
        let n = base.points.len();
        if n < 4 {
            return Err(Fault::Unavailable);
        }
        let step = base.pair(1)?.2;
        let mut features = Vec::new();
        for t in tracks {
            if t.points.len() != n {
                return Err(Fault::Incompatible);
            }
            let mut values = Vec::with_capacity(n);
            let mut quarters = [0.; 4];
            let mut counts = [0; 4];
            let mut steps = 0.;
            for (i, p) in t.points.iter().enumerate() {
                base.align(i, t, i, step / 10)?;
                let v = p.gauge()?;
                if i > 0 {
                    if t.pair(i)?.2.abs_diff(step) > step / 10 {
                        return Err(Fault::Incompatible);
                    }
                    steps += (v - t.points[i - 1].gauge()?).abs();
                }
                let q = i * 4 / n;
                quarters[q] += v;
                counts[q] += 1;
                values.push(v);
            }
            for (x, k) in quarters.iter_mut().zip(counts) {
                *x /= k as f64;
            }
            let mean = values.iter().sum::<f64>() / n as f64;
            if !mean.is_finite() || !steps.is_finite() || quarters.iter().any(|q| !q.is_finite()) {
                return Err(Fault::Invalid);
            }
            features.push(Feature {
                provider: t.source.provider.clone(),
                provider_version: t.source.version.clone(),
                device: t.source.device.clone(),
                descriptor: t.source.descriptor.clone(),
                samples: n,
                mean,
                p95: percentile(&mut values, 0.95)?,
                average_step: steps / (n - 1) as f64,
                quarters,
            });
        }
        features
            .sort_by(|a, b| (&a.provider, &a.descriptor.id).cmp(&(&b.provider, &b.descriptor.id)));
        if features
            .windows(2)
            .any(|w| w[0].provider == w[1].provider && w[0].descriptor.id == w[1].descriptor.id)
        {
            return Err(Fault::Conflict);
        }
        Ok(Self {
            version: 1,
            duration_us: base.points[n - 1].at_us - base.points[0].at_us,
            completed_operations,
            features,
        })
    }
    /// Mean symmetric relative distance [0,1]. A descriptive comparison, never a classification.
    pub fn distance(&self, other: &Self) -> Result<f64, Fault> {
        if self.version != other.version
            || self.features.len() != other.features.len()
            || self.features.is_empty()
        {
            return Err(Fault::Incompatible);
        }
        fn d(a: f64, b: f64) -> f64 {
            let scale = a.abs().max(b.abs());
            if scale == 0. {
                0.
            } else {
                ((a / scale) - (b / scale)).abs() / ((a / scale).abs() + (b / scale).abs())
            }
        }
        let mut total = d(
            self.completed_operations as f64,
            other.completed_operations as f64,
        ) + d(self.duration_us as f64, other.duration_us as f64);
        for (a, b) in self.features.iter().zip(&other.features) {
            if a.provider != b.provider
                || a.provider_version != b.provider_version
                || a.device != b.device
                || a.descriptor != b.descriptor
                || a.samples != b.samples
            {
                return Err(Fault::Incompatible);
            }
            total += d(a.mean, b.mean) + d(a.p95, b.p95) + d(a.average_step, b.average_step);
            for (x, y) in a.quarters.iter().zip(b.quarters) {
                total += d(*x, y)
            }
        }
        Ok(total / (2 + 7 * self.features.len()) as f64)
    }
}

pub struct Trial<'a> {
    pub recording: &'a str,
    pub stream: i64,
    pub metric: &'a str,
    pub window: &'a Window,
}
#[derive(Debug, Serialize)]
pub struct Comparison {
    pub baseline: Environment,
    pub candidate: Environment,
    pub pairs: Vec<(String, String)>,
    pub metric: Descriptor,
    pub baseline_mean: f64,
    pub candidate_mean: f64,
    pub paired_differences: Vec<f64>,
    pub change: f64,
    pub bootstrap_95: [f64; 2],
    pub includes_zero: bool,
}
impl Store {
    fn trial(
        &mut self,
        t: &Trial<'_>,
        cancel: &Cancellation,
    ) -> Result<(Track, Environment, f64), Fault> {
        let (env, finished) = self.recording(t.recording)?;
        if !finished {
            return Err(Fault::Unavailable);
        }
        let stream = self
            .streams(t.stream.checked_sub(1).ok_or(Fault::Invalid)?, 1)?
            .pop()
            .ok_or(Fault::Unavailable)?;
        if stream.id != t.stream || stream.recording != t.recording {
            return Err(Fault::Conflict);
        }
        let track = self.track(t.stream, t.metric, t.window, Default::default(), cancel)?;
        let n = track.points.len();
        if n < 2
            || track.points[0].at_us != t.window.from_us
            || track.points[n - 1].at_us != t.window.through_us
        {
            return Err(Fault::Unavailable);
        }
        let mean = track.rolling(n - 1, n, Statistic::Mean)?.value;
        Ok((track, env.ok_or(Fault::Unavailable)?, mean))
    }
    /// One mean per recording. The independent resampling unit is a matched pair.
    pub fn compare_recordings(
        &mut self,
        pairs: &[(Trial<'_>, Trial<'_>)],
        cancel: &Cancellation,
    ) -> Result<Comparison, Fault> {
        if !(3..=64).contains(&pairs.len()) {
            return Err(Fault::Invalid);
        }
        let mut reference: Option<(Track, Environment, Environment)> = None;
        let mut labels = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        let mut a_sum = 0.;
        let mut b_sum = 0.;
        let mut diffs = Vec::new();
        for (a, b) in pairs {
            if !seen.insert(a.recording) || !seen.insert(b.recording) {
                return Err(Fault::Conflict);
            }
            let (ta, ea, ma) = self.trial(a, cancel)?;
            let (tb, eb, mb) = self.trial(b, cancel)?;
            ea.matched(&eb)?;
            let comparable = |x: &Track, y: &Track| {
                // Permit scheduler jitter up to 5% of the shortest observed period.
                // Never resample or interpolate when comparing matched trials.
                let slack = x
                    .points
                    .windows(2)
                    .chain(y.points.windows(2))
                    .map(|w| w[1].at_us - w[0].at_us)
                    .min()
                    .unwrap_or(0)
                    / 20;
                same_measurement(x, y)
                    && x.points.len() == y.points.len()
                    && x.points.iter().zip(&y.points).all(|(p, q)| {
                        (p.at_us - x.points[0].at_us).abs_diff(q.at_us - y.points[0].at_us) <= slack
                    })
            };
            if !comparable(&ta, &tb) {
                return Err(Fault::Incompatible);
            }
            if let Some((t, x, y)) = &reference {
                if !comparable(&ta, t) || x != &ea || y != &eb {
                    return Err(Fault::Incompatible);
                }
            } else {
                reference = Some((ta, ea, eb))
            }
            labels.push((a.recording.into(), b.recording.into()));
            a_sum += ma;
            b_sum += mb;
            diffs.push(mb - ma);
        }
        let (t, baseline, candidate) = reference.ok_or(Fault::Invalid)?;
        let n = diffs.len() as f64;
        let change = diffs.iter().sum::<f64>() / n;
        if !change.is_finite() || !a_sum.is_finite() || !b_sum.is_finite() {
            return Err(Fault::Invalid);
        }
        let mut seed = 0xeca0_7007_u64;
        let mut means = Vec::with_capacity(2048);
        for _ in 0..2048 {
            cancel.check()?;
            let mut sum = 0.;
            for _ in 0..pairs.len() {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                sum += diffs[(seed % pairs.len() as u64) as usize];
            }
            if !sum.is_finite() {
                return Err(Fault::Invalid);
            }
            means.push(sum / n);
        }
        let ci = [
            percentile(&mut means, 0.025)?,
            percentile(&mut means, 0.975)?,
        ];
        Ok(Comparison {
            baseline,
            candidate,
            pairs: labels,
            metric: t.source.descriptor,
            baseline_mean: a_sum / n,
            candidate_mean: b_sum / n,
            paired_differences: diffs,
            change,
            bootstrap_95: ci,
            includes_zero: ci[0] <= 0. && ci[1] >= 0.,
        })
    }
}
