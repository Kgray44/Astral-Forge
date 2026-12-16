//! Mergeable summaries. Count extrema never pass through f64.
use crate::v1::{Fault, Sample, Value};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct Extreme {
    pub value: Value,
    pub sequence: u64,
    pub at_us: u64,
}

#[derive(Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Summary {
    pub observations: u64,
    pub quality: BTreeMap<String, u64>,
    pub gaps: u64,
    pub numeric: u64,
    pub min: Option<Extreme>,
    pub max: Option<Extreme>,
    pub mean: Option<f64>,
    /// Signed base-2 log bins, 16 per octave, zero in its own bin.
    pub distribution: BTreeMap<i32, u64>,
    pub categories: BTreeMap<String, u64>,
    pub other: u64,
    pub histogram: Option<(Vec<f64>, Vec<u128>)>,
    pub max_uncertainty: Option<f64>,
}

fn bin(x: f64) -> i32 {
    if x == 0.0 {
        return 0;
    }
    let bucket = (x.abs().log2() * 16.).floor() as i32 + 17_185;
    if x < 0.0 {
        -bucket
    } else {
        bucket
    }
}

fn less(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Count(a), Value::Count(b)) => (a.len(), a) < (b.len(), b),
        (Value::Gauge(a), Value::Gauge(b)) => a < b,
        _ => false,
    }
}

impl Summary {
    pub(crate) fn observe(
        &mut self,
        sample: &Sample,
        at_us: u64,
        sequence: u64,
        gap: bool,
    ) -> Result<(), Fault> {
        self.observations += 1;
        self.gaps += u64::from(gap);
        *self
            .quality
            .entry(format!("{:?}", sample.quality))
            .or_default() += 1;
        let Some(value) = &sample.value else {
            return Ok(());
        };
        if let Some(u) = sample.uncertainty {
            self.max_uncertainty = Some(self.max_uncertainty.unwrap_or(u).max(u));
        }
        let x = match value {
            Value::Gauge(x) => *x,
            Value::Count(n) => n.parse::<u64>().map_err(|_| Fault::Invalid)? as f64,
            Value::Histogram { bounds, counts } => {
                let (schema, bins) = self
                    .histogram
                    .get_or_insert_with(|| (bounds.clone(), vec![0; counts.len()]));
                if schema != bounds || bins.len() != counts.len() {
                    return Err(Fault::Incompatible);
                }
                for (sum, n) in bins.iter_mut().zip(counts) {
                    *sum = sum
                        .checked_add(n.parse::<u64>().map_err(|_| Fault::Invalid)? as u128)
                        .ok_or(Fault::Exhausted)?;
                }
                return Ok(());
            }
            Value::Event(_) => return Ok(()),
            other => {
                let key = match other {
                    Value::Boolean(b) => b.to_string(),
                    Value::Enumeration(e) => e.clone(),
                    _ => return Err(Fault::Invalid),
                };
                if self.categories.len() < 32 || self.categories.contains_key(&key) {
                    *self.categories.entry(key).or_default() += 1;
                } else {
                    self.other += 1;
                }
                return Ok(());
            }
        };
        let extreme = || Extreme {
            value: value.clone(),
            sequence,
            at_us,
        };
        if self.min.as_ref().is_none_or(|lo| less(value, &lo.value)) {
            self.min = Some(extreme());
        }
        if self.max.as_ref().is_none_or(|hi| less(&hi.value, value)) {
            self.max = Some(extreme());
        }
        self.numeric += 1;
        let n = self.numeric as f64;
        let mean = self.mean.unwrap_or(0.) * ((n - 1.) / n) + x / n;
        if !mean.is_finite() {
            return Err(Fault::Invalid);
        }
        self.mean = Some(mean);
        *self.distribution.entry(bin(x)).or_default() += 1;
        Ok(())
    }

    /// Conservative bin endpoints, not an exact reconstructed percentile.
    pub fn quantile_band(&self, q: f64) -> Option<(f64, f64)> {
        if self.numeric == 0 || !(0.0..=1.0).contains(&q) {
            return None;
        }
        let mut rank = ((self.numeric as f64 * q).ceil() as u64).max(1);
        for (&bucket, &count) in &self.distribution {
            if rank > count {
                rank -= count;
                continue;
            }
            if bucket == 0 {
                return Some((0., 0.));
            }
            let exp = (bucket.abs() - 17_185) as f64 / 16.;
            let l = exp.exp2().min(f64::MAX);
            let h = (exp + 1. / 16.).exp2().min(f64::MAX);
            return Some(if bucket > 0 { (l, h) } else { (-h, -l) });
        }
        None
    }
}
