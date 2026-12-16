//! Host integration. Queue ownership stays with the host so no detached worker
//! can outlive a cancellation or compete for a sensor.
use crate::{
    store::{encoded, Store, Tier},
    v1::*,
};
use astral_sentinel::schedule::Adaptive;
use serde::Serialize;
use std::{
    collections::{BTreeMap, VecDeque},
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Default, Debug, Clone, Copy, Serialize)]
pub struct Timing {
    pub calls: u64,
    pub total_us: u64,
    pub max_us: u64,
}
impl Timing {
    pub fn add(&mut self, duration: Duration) {
        let us = u64::try_from(duration.as_micros()).unwrap_or(u64::MAX);
        self.calls = self.calls.saturating_add(1);
        self.total_us = self.total_us.saturating_add(us);
        self.max_us = self.max_us.max(us);
    }
}

#[derive(Default, Debug, Clone, Serialize)]
pub struct Costs {
    pub ingestion: Timing,
    pub writes: Timing,
    pub queries: Timing,
    pub maintenance: Timing,
    pub provider: Timing,
    pub frontend: Timing,
    pub committed: u64,
    pub dropped: u64,
    pub rejected: u64,
    pub queue_depth: usize,
    pub queue_bytes: usize,
    pub peak_queue_bytes: usize,
    pub database_bytes: u64,
    pub resident_bytes: Option<u64>,
    pub peak_resident_bytes: Option<u64>,
}

#[cfg(windows)]
pub(crate) fn memory() -> (Option<u64>, Option<u64>) {
    use windows_sys::Win32::System::{
        ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        Threading::GetCurrentProcess,
    };
    let mut c: PROCESS_MEMORY_COUNTERS = Default::default();
    let size = std::mem::size_of_val(&c) as u32;
    // SAFETY: the pseudo handle is for this process and the destination is a full sized record.
    if unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, size) } != 0 {
        (
            Some(c.WorkingSetSize as u64),
            Some(c.PeakWorkingSetSize as u64),
        )
    } else {
        (None, None)
    }
}
#[cfg(not(windows))]
pub(crate) fn memory() -> (Option<u64>, Option<u64>) {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let read = |name: &str| {
        status
            .lines()
            .find_map(|l| l.strip_prefix(name))?
            .split_whitespace()
            .next()?
            .parse::<u64>()
            .ok()?
            .checked_mul(1024)
    };
    (read("VmRSS:"), read("VmHWM:"))
}

struct Pending {
    catalog: Arc<Catalog>,
    batch: Batch,
    tier: Tier,
    bytes: usize,
    catalog_bytes: usize,
}
pub struct Inbox {
    pending: VecDeque<Pending>,
    budget: usize,
    depth: usize,
    commit_frames: usize,
    closed: bool,
    stats: Costs,
}
impl Inbox {
    pub fn new(depth: usize, bytes: usize) -> Result<Self, Fault> {
        if !(1..=256).contains(&depth) || !(1..=64 * 1024 * 1024).contains(&bytes) {
            return Err(Fault::Invalid);
        }
        Ok(Self {
            pending: VecDeque::new(),
            budget: bytes,
            depth,
            commit_frames: 1,
            closed: false,
            stats: Costs::default(),
        })
    }
    pub fn metrics(&self) -> &Costs {
        &self.stats
    }
    /// Group only adjacent frames with the same stream, epoch and evidence tier.
    /// This never waits to fill a transaction. The host owns the flush deadline.
    pub fn grouped(mut self, frames: usize) -> Result<Self, Fault> {
        if !(1..=64).contains(&frames) {
            return Err(Fault::Invalid);
        }
        self.commit_frames = frames;
        Ok(self)
    }
    /// Accept a committed T0 dispatch cursor. Never poll the provider again.
    pub fn capture(
        &mut self,
        hub: &astral_sentinel::hub::Hub,
        cursor: u64,
        tier: Tier,
    ) -> Result<(), Fault> {
        let (catalog, batch) = hub.evidence(cursor).ok_or(Fault::Unavailable)?;
        let shared = self
            .pending
            .iter()
            .rev()
            .find(|p| p.catalog.as_ref() == catalog)
            .map(|p| p.catalog.clone())
            .unwrap_or_else(|| Arc::new(catalog.clone()));
        self.offer(shared, batch.clone(), tier)
    }
    pub fn offer(&mut self, catalog: Arc<Catalog>, batch: Batch, tier: Tier) -> Result<(), Fault> {
        let start = Instant::now();
        let n = batch.samples.len() as u64;
        let result = (|| {
            if self.closed {
                return Err(Fault::Disconnected);
            }
            if self.pending.len() >= self.depth {
                return Err(Fault::Exhausted);
            }
            let bytes = encoded(&batch)?.len();
            // A shared immutable catalog is charged once, until its last reference leaves.
            let (catalog_bytes, extra) = if let Some(p) = self
                .pending
                .iter()
                .find(|p| Arc::ptr_eq(&p.catalog, &catalog))
            {
                (p.catalog_bytes, 0)
            } else {
                let len = encoded(catalog.as_ref())?.len();
                (len, len)
            };
            if self.stats.queue_bytes + bytes + extra > self.budget {
                return Err(Fault::Exhausted);
            }
            self.pending.push_back(Pending {
                catalog,
                batch,
                tier,
                bytes,
                catalog_bytes,
            });
            self.stats.queue_bytes += bytes + extra;
            self.stats.peak_queue_bytes = self.stats.peak_queue_bytes.max(self.stats.queue_bytes);
            self.stats.queue_depth = self.pending.len();
            Ok(())
        })();
        if result.is_err() {
            self.stats.dropped = self.stats.dropped.saturating_add(n)
        }
        self.stats.ingestion.add(start.elapsed());
        result
    }
    /// Failed writes are explicit gaps. Cancellation before dequeue leaves the queue intact.
    pub fn flush(&mut self, store: &mut Store, cancel: &Cancellation) -> Result<(), Fault> {
        while !self.pending.is_empty() {
            cancel.check()?;
            let Some(p) = self.pending.pop_front() else {
                break;
            };
            let mut bytes = p.bytes;
            let mut frames = vec![p.batch];
            while frames.len() < self.commit_frames {
                let Some(next) = self.pending.front() else {
                    break;
                };
                if !Arc::ptr_eq(&next.catalog, &p.catalog)
                    || p.tier != next.tier
                    || frames[0].stamp.boot != next.batch.stamp.boot
                    || frames[0].stamp.run != next.batch.stamp.run
                    || bytes + next.bytes > MAX_FRAME
                {
                    break;
                }
                bytes += next.bytes;
                frames.push(self.pending.pop_front().ok_or(Fault::Invalid)?.batch);
            }
            self.stats.queue_depth = self.pending.len();
            self.stats.queue_bytes -= bytes;
            if !self
                .pending
                .iter()
                .any(|q| Arc::ptr_eq(&q.catalog, &p.catalog))
            {
                self.stats.queue_bytes -= p.catalog_bytes;
            }
            let count = frames.iter().map(|b| b.samples.len() as u64).sum();
            if let Err(e) = store.append(&p.catalog, &frames, p.tier, cancel) {
                self.stats.dropped = self.stats.dropped.saturating_add(count);
                return Err(e);
            }
        }
        Ok(())
    }
    pub fn close(&mut self, store: &mut Store, cancel: &Cancellation) -> Result<(), Fault> {
        self.closed = true;
        self.flush(store, cancel)
    }
    pub fn discard(&mut self) {
        self.closed = true;
        for p in self.pending.drain(..) {
            self.stats.dropped = self
                .stats
                .dropped
                .saturating_add(p.batch.samples.len() as u64)
        }
        self.stats.queue_depth = 0;
        self.stats.queue_bytes = 0;
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum OperatingMode {
    Saver,
    #[default]
    Balanced,
    Detail,
}
#[derive(Default, Debug, Clone, Copy)]
pub struct Context {
    pub mode: OperatingMode,
    pub active: bool,
    pub resource_pressure: bool,
    pub thermal_pressure: bool,
    pub diagnostic: bool,
}
struct Lane {
    base: u64,
    admitted_min_us: u64,
    limits: Cadence,
    cost_us: u64,
    anomaly: bool,
}
#[derive(Default)]
pub struct Sampling {
    pub context: Context,
    lanes: BTreeMap<String, BTreeMap<String, Lane>>,
    count: usize,
}
impl Sampling {
    pub fn configure(
        &mut self,
        c: &Catalog,
        id: &str,
        base: u64,
        admitted_min_us: u64,
        cost: Duration,
        anomaly: bool,
    ) -> Result<(), Fault> {
        let d = c
            .metrics
            .iter()
            .find(|m| m.id == id)
            .ok_or(Fault::Unsupported)?;
        if !c.modes.contains(&Mode::Poll) {
            return Err(Fault::Unsupported);
        }
        match d.state {
            Capability::Available => {}
            Capability::Unsupported => return Err(Fault::Unsupported),
            Capability::Unavailable => return Err(Fault::Unavailable),
            Capability::Failed => return Err(Fault::Failed),
            Capability::Denied => return Err(Fault::Denied),
            Capability::Gone => return Err(Fault::Disconnected),
        }
        if !d.cadence.supports(base) || admitted_min_us == 0 || base < admitted_min_us {
            return Err(Fault::Invalid);
        }
        if self
            .lanes
            .get(&c.provider)
            .is_none_or(|m| !m.contains_key(id))
        {
            if self.count >= MAX_SERIES {
                return Err(Fault::Exhausted);
            }
            self.count += 1;
        }
        self.lanes.entry(c.provider.clone()).or_default().insert(
            id.to_owned(),
            Lane {
                base,
                admitted_min_us,
                limits: d.cadence,
                cost_us: cost.as_micros().try_into().unwrap_or(u64::MAX),
                anomaly,
            },
        );
        Ok(())
    }
}
impl Adaptive for Sampling {
    fn period(&self, p: &str, id: &str, period: u64, missed: u64) -> u64 {
        let Some(lane) = self.lanes.get(p).and_then(|l| l.get(id)) else {
            return period;
        };
        let c = self.context;
        let desired = if c.resource_pressure
            || c.thermal_pressure
            || missed > 0
            || c.mode == OperatingMode::Saver
        {
            lane.base.saturating_mul(4)
        } else if c.diagnostic || lane.anomaly || c.mode == OperatingMode::Detail {
            (lane.base / 2).max(astral_sentinel::admission::BACKGROUND_MIN_US.min(lane.base))
        } else if c.active {
            lane.base
        } else {
            lane.base.saturating_mul(2)
        };
        // Aim below 2% per lane, subject to the provider's supported maximum period.
        desired
            .max(lane.cost_us.saturating_mul(50))
            .max(lane.admitted_min_us)
            .clamp(lane.limits.min_us, lane.limits.max_us)
    }
}
