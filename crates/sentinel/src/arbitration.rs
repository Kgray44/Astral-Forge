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
    pub run: String,
    pub generation: u64,
    pub sequence: u64,
    pub sample: Sample,
    pub confidence: Confidence,
}
#[derive(Debug)]
pub struct Selection {
    pub reason: Reason,
    /// True if the first configured provider could not be used.
    pub fallback: bool,
    pub preferred: Candidate,
    pub alternatives: Vec<Candidate>,
    pub conflict: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Reason {
    SoleEligible,
    Policy,
    Verification,
    Freshness,
    StableId,
}
impl Selection {
    /// A switch breaks all counter, histogram and integration baselines.
    pub fn switched_from(&self, old: &Self) -> bool {
        let (a, b) = (&self.preferred, &old.preferred);
        a.run != b.run
            || a.provider != b.provider
            || a.generation != b.generation
            || a.sample.id != b.sample.id
    }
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
                    run: live.stamp.run.clone(),
                    generation: live.generation,
                    sequence: e.sequence(&sample.id)?,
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
        let rank = |c: &Candidate| priority.iter().position(|p| *p == c.provider);
        let fallback = !priority.is_empty() && rank(&preferred) != Some(0);
        let reason = match candidates.first() {
            None => Reason::SoleEligible,
            Some(c) if rank(&preferred) != rank(c) => Reason::Policy,
            Some(c) if preferred.confidence != c.confidence => Reason::Verification,
            Some(c) if preferred.sample.age_us != c.sample.age_us => Reason::Freshness,
            _ => Reason::StableId,
        };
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
            reason,
            fallback,
            preferred,
            alternatives: candidates,
            conflict,
        })
    }
}
