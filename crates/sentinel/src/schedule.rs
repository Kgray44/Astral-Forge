//! Multi-rate dispatch. Each tick coalesces missed deadlines without a catch-up burst.
use crate::{hub::Hub, v1::*};
use std::{
    collections::{BTreeMap, VecDeque},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

pub trait Clock {
    fn now(&self) -> Result<Stamp, Fault>;
}
pub struct SystemClock {
    boot: String,
    run: String,
    start: Instant,
}
impl SystemClock {
    pub fn new(boot: String, run: String) -> Self {
        Self {
            boot,
            run,
            start: Instant::now(),
        }
    }
}
impl Clock for SystemClock {
    fn now(&self) -> Result<Stamp, Fault> {
        let stamp = Stamp {
            boot: self.boot.clone(),
            run: self.run.clone(),
            mono_us: self
                .start
                .elapsed()
                .as_micros()
                .try_into()
                .map_err(|_| Fault::Invalid)?,
            utc_us: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|_| Fault::Invalid)?
                .as_micros()
                .try_into()
                .map_err(|_| Fault::Invalid)?,
        };
        stamp.validate()?;
        Ok(stamp)
    }
}
pub struct ManualClock(pub Stamp);
impl Clock for ManualClock {
    fn now(&self) -> Result<Stamp, Fault> {
        self.0.validate()?;
        Ok(self.0.clone())
    }
}
impl ManualClock {
    pub fn advance(&mut self, us: u64) -> Result<(), Fault> {
        let mut next = self.0.clone();
        next.mono_us = next.mono_us.saturating_add(us);
        next.utc_us = next.utc_us.saturating_add(us);
        next.validate()?;
        self.0 = next;
        Ok(())
    }
}

struct Lane {
    generation: u64,
    cadence: Cadence,
    period: u64,
    due: u64,
}
pub trait Adaptive {
    fn period(&self, provider: &str, id: &str, period: u64, missed: u64) -> u64;
}
#[derive(Debug)]
pub struct Job {
    pub provider: String,
    pub generation: u64,
    pub ids: Vec<String>,
    pub gap: bool,
}
pub struct Scheduler {
    lanes: BTreeMap<(String, String), Lane>,
    jobs: VecDeque<Job>,
    limit: usize,
    last: Option<Stamp>,
    rotation: usize,
    pending_gaps: std::collections::BTreeSet<String>,
    pub skipped: u64,
    pub dropped: u64,
}
impl Scheduler {
    pub fn new(limit: usize) -> Result<Self, Fault> {
        if !(1..=256).contains(&limit) {
            return Err(Fault::Invalid);
        }
        Ok(Self {
            lanes: BTreeMap::new(),
            jobs: VecDeque::new(),
            limit,
            last: None,
            rotation: 0,
            pending_gaps: Default::default(),
            skipped: 0,
            dropped: 0,
        })
    }
    /// Current scheduled periods after policy and descriptor checks, in microseconds.
    /// Several lanes may share one provider. This query never advances a deadline.
    pub fn periods_us(&self, provider: &str) -> Option<[u64; 2]> {
        let mut periods = self
            .lanes
            .iter()
            .filter(|((name, _), _)| name == provider)
            .map(|(_, lane)| lane.period);
        let first = periods.next()?;
        Some(periods.fold([first, first], |[min, max], us| [min.min(us), max.max(us)]))
    }
    pub fn configure(&mut self, hub: &Hub, p: &str, id: &str, period: u64) -> Result<(), Fault> {
        let c = hub.discover(p)?;
        let m = hub.descriptor(p, id)?;
        if !c.modes.contains(&Mode::Poll) || m.state != Capability::Available {
            return Err(Fault::Unsupported);
        }
        if !m.cadence.supports(period) {
            return Err(Fault::Invalid);
        }
        let key = (p.to_owned(), id.to_owned());
        if self.lanes.len() >= MAX_SERIES && !self.lanes.contains_key(&key) {
            return Err(Fault::Exhausted);
        }
        self.cancel(p, id);
        self.lanes.insert(
            key,
            Lane {
                generation: c.generation,
                cadence: m.cadence,
                period,
                due: 0,
            },
        );
        Ok(())
    }
    /// For adapters whose discovery already reads a complete snapshot, wait
    /// one requested period before the first scheduled read.
    pub(crate) fn defer_initial(&mut self, p: &str, now: u64) {
        for ((provider, _), lane) in &mut self.lanes {
            if provider == p && lane.due == 0 {
                lane.due = now.saturating_add(lane.period);
            }
        }
    }
    pub fn cancel(&mut self, p: &str, id: &str) {
        self.lanes.remove(&(p.into(), id.into()));
        for j in self.jobs.iter_mut().filter(|j| j.provider == p) {
            j.ids.retain(|i| i != id)
        }
        self.jobs.retain(|j| !j.ids.is_empty());
    }
    pub fn tick(
        &mut self,
        now: Stamp,
        cancel: &Cancellation,
        policy: Option<&dyn Adaptive>,
    ) -> Result<(), Fault> {
        if cancel.check().is_err() {
            self.jobs.clear();
            self.lanes.clear();
            self.pending_gaps.clear();
            return Err(Fault::Cancelled);
        }
        now.validate()?;
        let gap = if let Some(last) = &self.last {
            now.elapsed(last)?;
            now.discontinuity(last)
        } else {
            true
        };
        let mut ready = BTreeMap::new();
        for ((p, id), lane) in &mut self.lanes {
            if now.mono_us < lane.due {
                continue;
            }
            if lane.due == 0 {
                lane.due = now.mono_us
            }
            let missed = (now.mono_us - lane.due) / lane.period;
            self.skipped = self.skipped.saturating_add(missed);
            // Rebase on actual dispatch. Timer jitter must never create a too-fast read.
            lane.due = now.mono_us.saturating_add(lane.period);
            if let Some(policy) = policy {
                let proposed = policy.period(p, id, lane.period, missed);
                if proposed != lane.period && lane.cadence.supports(proposed) {
                    lane.period = proposed;
                    lane.due = now.mono_us.saturating_add(proposed);
                }
            }
            let job = ready.entry((p, lane.generation)).or_insert_with(|| Job {
                provider: p.clone(),
                generation: lane.generation,
                ids: Vec::new(),
                gap,
            });
            job.gap |= missed > 0;
            job.ids.push(id.clone());
        }
        self.last = Some(now);
        let mut ready: Vec<_> = ready.into_values().collect();
        if ready.len() > self.limit {
            let len = ready.len();
            ready.rotate_left(self.rotation % len);
            self.rotation = (self.rotation + self.limit) % len;
        }
        for mut job in ready {
            if let Some(pos) = self
                .jobs
                .iter()
                .position(|j| j.provider == job.provider && j.generation == job.generation)
            {
                if let Some(old) = self.jobs.remove(pos) {
                    job.ids.extend(old.ids);
                    let total = job.ids.len();
                    job.ids.sort();
                    job.ids.dedup();
                    self.dropped = self.dropped.saturating_add((total - job.ids.len()) as u64);
                    job.gap = true;
                }
            }
            if self.jobs.len() == self.limit {
                if let Some(old) = self.jobs.pop_front() {
                    self.pending_gaps.insert(old.provider);
                    self.dropped = self.dropped.saturating_add(old.ids.len() as u64)
                }
                job.gap = true;
            }
            job.gap |= self.pending_gaps.remove(&job.provider);
            self.jobs.push_back(job)
        }
        Ok(())
    }
    pub fn pop(&mut self) -> Option<Job> {
        self.jobs.pop_front()
    }
}
impl Scheduler {
    pub fn remove_provider(&mut self, provider: &str) {
        self.lanes.retain(|(p, _), _| p != provider);
        self.jobs.retain(|j| j.provider != provider);
        self.pending_gaps.remove(provider);
    }
}
