use crate::{hub::Hub, v1::*};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Confidence {
    Unknown,
    Declared,
    Checked,
}
#[derive(Debug, Clone)]
pub struct Candidate {
    pub provider: String,
    pub sample: Sample,
    pub confidence: Confidence,
}
#[derive(Debug)]
pub struct Selection {
    pub preferred: Candidate,
    pub alternatives: Vec<Candidate>,
    pub conflict: bool,
}

/// Callers configure trusted provider order and set quantity-specific tolerances.
/// A candidate must match *all* measurement dimensions even when preferred.
impl Hub {
    pub fn select(
        &self,
        key: (&str, &str),
        now: &Stamp,
        priority: &[&str],
        tolerance: f64,
        max_skew_us: u64,
    ) -> Result<Selection, Fault> {
        if !tolerance.is_finite() || tolerance < 0.0 {
            return Err(Fault::Invalid);
        }
        let origin = self.entries.get(key.0).ok_or(Fault::Unavailable)?;
        let reference = self.descriptor(key.0, key.1)?;
        let canonical = origin
            .index
            .device(&origin.catalog, reference)?
            .canonical()?;
        let mut candidates = Vec::new();
        for (p, e) in &self.entries {
            let Ok(live) = self.live(p, now) else {
                continue;
            };
            for sample in live.samples {
                if sample.value.is_none() {
                    continue;
                }
                let m = e.index.metric(&e.catalog, &sample.id)?;
                if m.class != reference.class
                    || m.kind != reference.kind
                    || m.semantics != reference.semantics
                    || m.taxonomy != reference.taxonomy
                    || m.unit != reference.unit
                    || e.index.device(&e.catalog, m)?.canonical()? != canonical
                {
                    continue;
                }
                // An unspecified mapping can only stand for itself.
                if (m.class == Class::Unspecified
                    || m.verification == Verification::Recorded
                    || reference.verification == Verification::Recorded)
                    && (p.as_str(), m.id.as_str()) != key
                {
                    continue;
                }
                let confidence = match m.verification {
                    Verification::HardwareVerified => Confidence::Checked,
                    Verification::Observed => Confidence::Declared,
                    _ => Confidence::Unknown,
                };
                candidates.push(Candidate {
                    provider: p.clone(),
                    sample,
                    confidence,
                });
            }
        }
        if candidates.is_empty() {
            return Err(Fault::Unavailable);
        }
        candidates.sort_by_key(|c| {
            (
                priority
                    .iter()
                    .position(|p| *p == c.provider)
                    .unwrap_or(usize::MAX),
                std::cmp::Reverse(c.confidence),
                c.sample.age_us,
                c.provider.clone(),
                c.sample.id.clone(),
            )
        });
        let preferred = candidates.remove(0);
        let a = &preferred.sample;
        let conflict = candidates.iter().any(|c| {
            let b = &c.sample;
            if a.age_us.abs_diff(b.age_us) > max_skew_us {
                return false;
            }
            match (&a.value, &b.value) {
                (Some(Value::Gauge(x)), Some(Value::Gauge(y))) => {
                    (x - y).abs()
                        > tolerance
                            + a.uncertainty.unwrap_or_default()
                            + b.uncertainty.unwrap_or_default()
                }
                (x, y) => x != y,
            }
        });
        Ok(Selection {
            preferred,
            alternatives: candidates,
            conflict,
        })
    }
}
