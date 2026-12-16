//! Unit checks are strict. Conversions occur at the provider boundary unless stated here.
use crate::{
    store::SECOND,
    track::{Interval, Point, Track},
    v1::*,
};
use astral_sentinel::validate::counter_delta;
use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize)]
pub enum Statistic {
    Mean,
    Minimum,
    Maximum,
    StandardDeviation,
    Percentile(f64),
}
#[derive(Debug, Clone, Copy, Serialize)]
pub enum Operation {
    Delta,
    Rate,
    Rolling(Statistic),
    Ratio,
    UtilizationDifference,
    Discharge,
}
#[derive(Debug, Serialize)]
pub struct Input {
    pub stream: i64,
    pub metric: String,
    pub first_sequence: u64,
    pub last_sequence: u64,
}
impl Input {
    pub(crate) fn at(t: &Track, lo: &Point, hi: &Point) -> Self {
        Self {
            stream: t.source.stream,
            metric: t.source.descriptor.id.clone(),
            first_sequence: lo.sequence,
            last_sequence: hi.sequence,
        }
    }
}
#[derive(Debug, Serialize)]
pub struct Derived {
    pub operation: Operation,
    pub value: f64,
    pub unit: String,
    pub span: Interval,
    pub inputs: Vec<Input>,
    pub class: Class,
}
fn finite(n: f64) -> Result<f64, Fault> {
    if n.is_finite() {
        Ok(n)
    } else {
        Err(Fault::Invalid)
    }
}
pub(crate) fn percentile(values: &mut [f64], q: f64) -> Result<f64, Fault> {
    if values.is_empty() || !(0.0..=1.0).contains(&q) {
        return Err(Fault::Invalid);
    }
    values.sort_by(f64::total_cmp);
    Ok(values[((q * values.len() as f64).ceil() as usize).saturating_sub(1)])
}

impl Track {
    fn output(
        &self,
        op: Operation,
        value: f64,
        unit: &str,
        lo: &Point,
        hi: &Point,
    ) -> Result<Derived, Fault> {
        Ok(Derived {
            operation: op,
            value: finite(value)?,
            unit: unit.into(),
            span: Interval {
                from_us: lo.at_us,
                through_us: hi.at_us,
            },
            inputs: vec![Input::at(self, lo, hi)],
            class: Class::Derived,
        })
    }
    pub fn delta(&self, end: usize) -> Result<Derived, Fault> {
        let (p, q, _) = self.pair(end)?;
        let d = match &self.source.descriptor.kind {
            Kind::Gauge => q.gauge()? - p.gauge()?,
            kind @ Kind::Cumulative { .. } => {
                let n = counter_delta(kind, p.count()?, q.count()?, q.sample.quality, q.gap)
                    .map_err(|_| Fault::Invalid)?;
                if n > MAX_SAFE_INTEGER {
                    return Err(Fault::Exhausted);
                }
                n as f64
            }
            _ => return Err(Fault::Incompatible),
        };
        self.output(Operation::Delta, d, self.unit(), p, q)
    }
    pub fn rate(&self, end: usize) -> Result<Derived, Fault> {
        let mut result = if self.source.descriptor.kind == Kind::Delta {
            let p = self.points.get(end).ok_or(Fault::Invalid)?;
            let n = p.count()?;
            if p.gap
                || p.sample.interval_us > p.at_us
                || p.sample.interval_us == 0
                || n > MAX_SAFE_INTEGER
            {
                return Err(Fault::Invalid);
            }
            let mut r = self.output(Operation::Delta, n as f64, self.unit(), p, p)?;
            r.span.from_us -= p.sample.interval_us;
            r
        } else {
            self.delta(end)?
        };
        result.value = finite(
            result.value * SECOND as f64 / (result.span.through_us - result.span.from_us) as f64,
        )?;
        result.unit = format!("{}/s", self.unit());
        result.operation = Operation::Rate;
        Ok(result)
    }
    /// A trailing window of consecutive observations. Percentiles use nearest rank.
    pub fn rolling(&self, end: usize, n: usize, stat: Statistic) -> Result<Derived, Fault> {
        if n == 0 || end >= self.points.len() || n > end + 1 {
            return Err(Fault::Invalid);
        }
        let first = end + 1 - n;
        let mut v = Vec::with_capacity(n);
        for i in first..=end {
            if i > first {
                self.pair(i)?;
            }
            v.push(self.points[i].gauge()?);
        }
        let mean = || v.iter().sum::<f64>() / n as f64;
        let x = match stat {
            Statistic::Mean => mean(),
            Statistic::Minimum => v.iter().copied().reduce(f64::min).ok_or(Fault::Invalid)?,
            Statistic::Maximum => v.iter().copied().reduce(f64::max).ok_or(Fault::Invalid)?,
            Statistic::StandardDeviation => {
                let m = mean();
                (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n as f64).sqrt()
            }
            Statistic::Percentile(q) => percentile(&mut v, q)?,
        };
        self.output(
            Operation::Rolling(stat),
            x,
            self.unit(),
            &self.points[first],
            &self.points[end],
        )
    }
    pub fn compare(
        &self,
        i: usize,
        b: &Track,
        j: usize,
        tolerance_us: u64,
        op: Operation,
    ) -> Result<Derived, Fault> {
        self.align(i, b, j, tolerance_us)?;
        if self.unit() != b.unit() {
            return Err(Fault::Incompatible);
        }
        let (p, q) = (&self.points[i], &b.points[j]);
        let (left, right) = (p.gauge()?, q.gauge()?);
        let (x, unit) = match op {
            Operation::Ratio if right != 0.0 => (left / right, "1"),
            Operation::UtilizationDifference
                if self.unit() == "%"
                    && (0.0..=100.).contains(&left)
                    && (0.0..=100.).contains(&right) =>
            {
                (left - right, "percentage points")
            }
            _ => return Err(Fault::Incompatible),
        };
        let mut result = self.output(op, x, unit, p, p)?;
        result.inputs.push(Input::at(b, q, q));
        result.span = Interval {
            from_us: p.at_us.min(q.at_us),
            through_us: p.at_us.max(q.at_us),
        };
        Ok(result)
    }
    /// Positive values indicate net depletion. A charging interval has the opposite sign.
    pub fn battery_discharge(&self, end: usize) -> Result<Derived, Fault> {
        if self.source.device_kind != DeviceKind::Battery
            || self.source.descriptor.kind != Kind::Gauge
        {
            return Err(Fault::Incompatible);
        }
        let (factor, unit) = match self.unit() {
            "Wh" => (3600., "W"),
            "mWh" => (3.6, "W"),
            "%" => (3600., "percentage points/h"),
            _ => return Err(Fault::Incompatible),
        };
        let mut r = self.rate(end)?;
        r.value = finite(-factor * r.value)?;
        r.unit = unit.into();
        r.operation = Operation::Discharge;
        Ok(r)
    }
}

#[derive(Clone, Copy, Serialize, Debug)]
pub enum Scope {
    WholeSystem,
    Component,
    Unknown,
}
#[derive(Clone, Copy, Serialize, Debug)]
pub struct Completions {
    pub interval: Interval,
    pub workloads: Option<u64>,
    pub rendered_frames: Option<u64>,
}
#[derive(Debug, Serialize)]
pub struct Energy {
    pub input: Input,
    pub scope: Scope,
    pub source_class: Class,
    pub estimated: bool,
    pub complete_window: bool,
    pub covered_us: u64,
    pub omitted_intervals: usize,
    pub completions: Completions,
    pub observed_joules: f64,
    pub average_observed_watts: f64,
    pub joules_per_workload: Option<f64>,
    pub joules_per_frame: Option<f64>,
    pub workloads_per_second_per_watt: Option<f64>,
}
impl Track {
    /// Trapezoidal integration of reported power. Never infer whole-run efficiency across a gap.
    pub fn energy(&self, scope: Scope, work: Completions) -> Result<Energy, Fault> {
        if self.source.descriptor.kind != Kind::Gauge {
            return Err(Fault::Incompatible);
        }
        let factor = match self.unit() {
            "W" => 1.,
            "mW" => 0.001,
            _ => return Err(Fault::Incompatible),
        };
        let (first, last) = (
            self.points.first().ok_or(Fault::Unavailable)?,
            self.points.last().ok_or(Fault::Unavailable)?,
        );
        if work.interval.from_us != first.at_us
            || work.interval.through_us != last.at_us
            || [work.workloads, work.rendered_frames]
                .into_iter()
                .flatten()
                .any(|v| v > MAX_SAFE_INTEGER)
        {
            return Err(Fault::Incompatible);
        }
        let (mut joules, mut covered, mut missing) = (0., 0, 0);
        for i in 1..self.points.len() {
            let Ok((a, b, dt)) = self.pair(i) else {
                missing += 1;
                continue;
            };
            let (Ok(x), Ok(y)) = (a.gauge(), b.gauge()) else {
                missing += 1;
                continue;
            };
            if x < 0. || y < 0. {
                return Err(Fault::Invalid);
            }
            joules += 0.5 * (x + y) * factor * (dt as f64 / SECOND as f64);
            covered += dt;
        }
        if covered == 0 {
            return Err(Fault::Unavailable);
        }
        let complete = missing == 0;
        let per = |n: Option<u64>| n.filter(|n| complete && *n > 0).map(|n| joules / n as f64);
        let throughput = work
            .workloads
            .filter(|_| complete && joules > 0.)
            .map(|n| finite(n as f64 / joules))
            .transpose()?;
        Ok(Energy {
            input: Input::at(self, first, last),
            scope,
            source_class: self.source.descriptor.class,
            estimated: true,
            complete_window: complete,
            covered_us: covered,
            omitted_intervals: missing,
            completions: work,
            observed_joules: finite(joules)?,
            average_observed_watts: finite(joules * SECOND as f64 / covered as f64)?,
            joules_per_workload: per(work.workloads),
            joules_per_frame: per(work.rendered_frames),
            workloads_per_second_per_watt: throughput,
        })
    }
}
