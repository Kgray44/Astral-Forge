//! Bounded analysis windows in a single host run. UTC never determines duration.
use crate::{store::Store, v1::*};
use serde::Serialize;

pub const POINTS: usize = 8192;
#[derive(Default, Debug, Clone, Copy, Serialize)]
pub struct TimingModel {
    /// Residual collection delay not already accounted for by Sentinel age.
    pub latency_us: u64,
    pub uncertainty_us: u64,
}
#[derive(Debug, Serialize, Clone, PartialEq)]
pub struct Source {
    pub stream: i64,
    pub provider: String,
    pub version: String,
    pub generation: u64,
    pub boot: String,
    pub run: String,
    pub device: String,
    pub device_kind: DeviceKind,
    pub descriptor: Descriptor,
}
#[derive(Debug, Serialize, Clone)]
pub struct Point {
    pub at_us: u64,
    pub utc_us: u64,
    pub sequence: u64,
    pub gap: bool,
    pub sample: Sample,
}
impl Point {
    pub fn gauge(&self) -> Result<f64, Fault> {
        match self.sample.value {
            Some(Value::Gauge(x)) if x.is_finite() => Ok(x),
            None => Err(quality_fault(self.sample.quality)),
            _ => Err(Fault::Incompatible),
        }
    }
    pub fn count(&self) -> Result<u64, Fault> {
        match &self.sample.value {
            Some(Value::Count(n)) => n.parse().map_err(|_| Fault::Invalid),
            None => Err(quality_fault(self.sample.quality)),
            _ => Err(Fault::Incompatible),
        }
    }
}
fn quality_fault(q: Quality) -> Fault {
    match q {
        Quality::Failed => Fault::Failed,
        Quality::Unsupported => Fault::Unsupported,
        Quality::Gone => Fault::Disconnected,
        Quality::Denied => Fault::Denied,
        Quality::Invalid | Quality::Reset => Fault::Invalid,
        _ => Fault::Unavailable,
    }
}

#[derive(Debug, Serialize)]
pub struct Track {
    pub(crate) source: Source,
    pub(crate) timing: TimingModel,
    pub(crate) points: Vec<Point>,
}
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub struct Interval {
    pub from_us: u64,
    pub through_us: u64,
}
impl Interval {
    pub fn overlaps(self, other: Self) -> bool {
        self.from_us <= other.through_us && other.from_us <= self.through_us
    }
}
#[derive(Debug, Serialize)]
pub struct Match {
    pub track: usize,
    pub point: usize,
    pub possible: Interval,
}
impl Store {
    /// Load a series with every sample whose possible observation time intersects the
    /// interval. The query is refused rather than silently clipping an analysis input.
    pub fn track(
        &mut self,
        stream: i64,
        id: &str,
        w: &Window,
        timing: TimingModel,
        cancel: &Cancellation,
    ) -> Result<Track, Fault> {
        if w.after != 0
            || w.through_us < w.from_us
            || w.through_us > MAX_SAFE_INTEGER
            || timing.latency_us.max(timing.uncertainty_us) > MAX_SAFE_INTEGER
        {
            return Err(Fault::Invalid);
        }
        let c = self.cached_catalog(stream)?;
        let d = c
            .metrics
            .iter()
            .find(|d| d.id == id)
            .cloned()
            .ok_or(Fault::Unsupported)?;
        let device = c
            .devices
            .iter()
            .find(|v| v.local_id == d.device)
            .ok_or(Fault::Invalid)?;
        let provider = c.provider.clone();
        let version = c.provider_version.clone();
        let generation = c.generation;
        let device_kind = device.kind;
        let device = device.canonical()?;
        let mut query = w.clone();
        query.from_us = (w.from_us + timing.latency_us).saturating_sub(timing.uncertainty_us);
        query.through_us =
            (w.through_us + timing.latency_us + timing.uncertainty_us).min(MAX_SAFE_INTEGER);
        let mut points: Vec<Point> = Vec::new();
        let mut boot = None;
        let mut pending_gap = false;
        let mut scanned = 0;
        let mut bytes = 0;
        loop {
            let page = self.read_page(stream, &query, cancel, true)?;
            if page.batches.is_empty() {
                break;
            }
            query.after = page.cursor;
            for batch in page.batches {
                cancel.check()?;
                scanned += 1;
                if scanned > POINTS * 2 {
                    return Err(Fault::Exhausted);
                }
                pending_gap |= batch.gap;
                let Some(sample) = batch.samples.into_iter().find(|s| s.id == id) else {
                    continue;
                };
                let when = batch.stamp.mono_us - sample.age_us;
                if !(query.from_us..=query.through_us).contains(&when) {
                    continue;
                }
                let at_us = when.checked_sub(timing.latency_us).ok_or(Fault::Invalid)?;
                let utc_us = batch
                    .stamp
                    .utc_us
                    .checked_sub(sample.age_us + timing.latency_us)
                    .ok_or(Fault::Invalid)?;
                if let Some(p) = points.last() {
                    let dt = at_us.checked_sub(p.at_us).ok_or(Fault::Conflict)?;
                    pending_gap |= dt > d.cadence.stale_us;
                }
                bytes += crate::store::encoded(&sample)?.len();
                if points.len() >= POINTS || bytes > MAX_FRAME {
                    return Err(Fault::Exhausted);
                }
                boot.get_or_insert(batch.stamp.boot);
                points.push(Point {
                    at_us,
                    utc_us,
                    sequence: batch.sequence,
                    gap: pending_gap,
                    sample,
                });
                pending_gap = false;
            }
        }
        let source = Source {
            stream,
            provider,
            version,
            generation,
            boot: boot.ok_or(Fault::Unavailable)?,
            run: w.run.clone(),
            device,
            device_kind,
            descriptor: d,
        };
        Ok(Track {
            source,
            timing,
            points,
        })
    }
}

impl Track {
    pub fn source(&self) -> &Source {
        &self.source
    }
    pub fn points(&self) -> &[Point] {
        &self.points
    }
    pub fn timing(&self) -> TimingModel {
        self.timing
    }
    pub fn unit(&self) -> &str {
        &self.source.descriptor.unit
    }
    pub(crate) fn compatible_run(&self, b: &Self) -> Result<(), Fault> {
        if self.source.boot != b.source.boot
            || self.source.run != b.source.run
            || (self.source.provider == b.source.provider
                && self.source.generation != b.source.generation)
        {
            return Err(Fault::Incompatible);
        }
        Ok(())
    }
    pub fn possible(&self, p: &Point) -> Interval {
        Interval {
            from_us: p
                .at_us
                .saturating_sub(self.timing.uncertainty_us)
                .saturating_sub(p.sample.interval_us),
            through_us: (p.at_us + self.timing.uncertainty_us).min(MAX_SAFE_INTEGER),
        }
    }
    pub(crate) fn pair(&self, i: usize) -> Result<(&Point, &Point, u64), Fault> {
        let current = self.points.get(i).ok_or(Fault::Invalid)?;
        let prev = self
            .points
            .get(i.checked_sub(1).ok_or(Fault::Invalid)?)
            .ok_or(Fault::Invalid)?;
        let dt = current
            .at_us
            .checked_sub(prev.at_us)
            .ok_or(Fault::Invalid)?;
        if current.gap || dt <= 2 * self.timing.uncertainty_us {
            return Err(Fault::Unavailable);
        }
        Ok((prev, current, dt))
    }
    pub(crate) fn align(&self, i: usize, b: &Self, j: usize, tolerance: u64) -> Result<(), Fault> {
        self.compatible_run(b)?;
        let a = self.points.get(i).ok_or(Fault::Invalid)?;
        let other = b.points.get(j).ok_or(Fault::Invalid)?;
        let skew =
            a.at_us.abs_diff(other.at_us) + self.timing.uncertainty_us + b.timing.uncertainty_us;
        if skew > tolerance
            || skew
                > self
                    .source
                    .descriptor
                    .cadence
                    .stale_us
                    .min(b.source.descriptor.cadence.stale_us)
        {
            return Err(Fault::Incompatible);
        }
        Ok(())
    }
}

/// Include the measured interval before each timestamp for overlapping activity.
/// Identity remains an index into the supplied source tracks, never a fuzzy name.
pub fn correlate(tracks: &[&Track], during: Interval) -> Result<Vec<Match>, Fault> {
    if tracks.is_empty() || tracks.len() > 64 || during.through_us < during.from_us {
        return Err(Fault::Invalid);
    }
    let mut out = Vec::new();
    for (track, t) in tracks.iter().enumerate() {
        tracks[0].compatible_run(t)?;
        for (point, p) in t.points.iter().enumerate() {
            let possible = t.possible(p);
            if during.overlaps(possible) {
                if out.len() == POINTS {
                    return Err(Fault::Exhausted);
                }
                out.push(Match {
                    track,
                    point,
                    possible,
                });
            }
        }
    }
    out.sort_by_key(|m| m.possible.from_us);
    Ok(out)
}
