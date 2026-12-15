//! Host-side resource leases. Admission does not start a workload or elevate privileges.
#[cfg(windows)]
pub mod machine;
use crate::{v1::*, validate::text};
use std::collections::{BTreeMap, BTreeSet};
pub const RESERVE: u64 = 30 << 30;
pub const BACKGROUND_MIN_US: u64 = 100_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Activity {
    Background,
    HighFrequency,
    Etw,
    Profiling,
    Benchmark,
    LowLevel,
    Storage,
}
#[derive(Default)]
pub struct Conditions {
    pub approved: BTreeSet<Activity>,
    pub ac: bool,
    pub fresh_safe_sensors: bool,
    pub quiet: bool,
    pub watchdog: bool,
    pub visible_stop: bool,
    pub external_sensor_clear: bool,
    /// Measured free bytes before outstanding reservations on C and D.
    pub free: Option<[u64; 2]>,
}
#[derive(Clone, Debug)]
pub struct Budget {
    pub activities: BTreeSet<Activity>,
    pub duration_us: u64,
    pub period_us: u64,
    pub series: u32,
    pub write_bytes: [u64; 2],
    pub exclusive: Vec<String>,
}
impl Budget {
    pub fn observation(c: &Catalog, period_us: u64, series: u32, duration_us: u64) -> Self {
        let mut activities = BTreeSet::from([Activity::Background]);
        if period_us < BACKGROUND_MIN_US {
            activities.insert(Activity::HighFrequency);
        }
        Self {
            activities,
            duration_us,
            period_us,
            series,
            write_bytes: [0; 2],
            exclusive: c.conflicts.clone(),
        }
    }
    fn cost(&self) -> Result<u64, Fault> {
        if self.activities.is_empty()
            || self.duration_us == 0
            || self.duration_us > 300_000_000
            || self.period_us == 0
            || self.series == 0
            || self.series as usize > MAX_SERIES
            || self.exclusive.len() > 64
            || self.exclusive.iter().any(|s| !text(s))
        {
            return Err(Fault::Invalid);
        }
        Ok((self.series as u64 * 1_000_000).div_ceil(self.period_us))
    }
    fn validate(&self, c: &Conditions) -> Result<(), Fault> {
        use Activity::*;
        self.cost()?;
        let has = |k| self.activities.contains(&k);
        if self
            .activities
            .iter()
            .any(|a| *a != Background && !c.approved.contains(a))
            || (self.period_us < BACKGROUND_MIN_US && !has(HighFrequency))
            || (has(LowLevel) && (!c.external_sensor_clear || self.exclusive.is_empty()))
            || (has(Storage) != (self.write_bytes != [0; 2]))
        {
            return Err(Fault::Denied);
        }
        if (has(Benchmark) || has(Profiling))
            && !(c.ac && c.fresh_safe_sensors && c.quiet && c.watchdog && c.visible_stop)
        {
            return Err(Fault::Denied);
        }
        Ok(())
    }
}
#[derive(Default)]
pub struct Governor {
    leases: BTreeMap<u64, (u64, Budget)>,
    next: u64,
    last: u64,
}
impl Governor {
    /// Expired or unsafe leases must be stopped by their owner before reuse.
    pub fn revoked(&self, now: u64, c: &Conditions) -> Vec<u64> {
        let pressure = self.check_storage([0; 2], c).is_err();
        self.leases
            .iter()
            .filter_map(|(&id, (end, b))| {
                (now < self.last
                    || now >= *end
                    || b.validate(c).is_err()
                    || (pressure && b.write_bytes != [0; 2]))
                    .then_some(id)
            })
            .collect()
    }
    fn check_storage(&self, extra: [u64; 2], c: &Conditions) -> Result<(), Fault> {
        for (i, n) in extra.into_iter().enumerate() {
            let total = self
                .leases
                .values()
                .try_fold(n, |sum, (_, b)| sum.checked_add(b.write_bytes[i]))
                .ok_or(Fault::Exhausted)?;
            if c.free.ok_or(Fault::Unavailable)?[i].saturating_sub(total) <= RESERVE {
                return Err(Fault::Exhausted);
            }
        }
        Ok(())
    }
    pub fn admit(&mut self, now: u64, b: Budget, c: &Conditions) -> Result<u64, Fault> {
        use Activity::*;
        b.validate(c)?;
        if now < self.last || now > MAX_SAFE_INTEGER {
            return Err(Fault::Invalid);
        }
        self.last = now;
        if self.leases.len() >= 32 {
            return Err(Fault::Exhausted);
        }
        let mut cost = b.cost()?;
        for (_, old) in self.leases.values() {
            let both = |a| b.activities.contains(&a) && old.activities.contains(&a);
            if both(LowLevel)
                || both(Etw)
                || b.exclusive.iter().any(|k| old.exclusive.contains(k))
                || [Benchmark, Profiling]
                    .iter()
                    .any(|a| b.activities.contains(a) || old.activities.contains(a))
            {
                return Err(Fault::Conflict);
            }
            cost += old.cost()?;
        }
        if cost > 100_000 {
            return Err(Fault::Exhausted);
        }
        if b.write_bytes != [0; 2] {
            self.check_storage(b.write_bytes, c)?
        }
        self.next = self.next.checked_add(1).ok_or(Fault::Exhausted)?;
        self.leases.insert(self.next, (now + b.duration_us, b));
        Ok(self.next)
    }
    pub fn release(&mut self, id: u64) -> bool {
        self.leases.remove(&id).is_some()
    }
}
