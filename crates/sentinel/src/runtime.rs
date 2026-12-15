//! Native host. Only trusted, cooperative Rust adapters may run directly.
//! Use Worker for FFI, crash-prone or potentially blocking adapters.
use crate::{
    admission::{Budget, Conditions, Governor},
    hub::{Committed, Hub},
    schedule::{Adaptive, Scheduler},
    sdk::fault_state,
    v1::*,
    validate::text,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    panic::{catch_unwind, AssertUnwindSafe},
};

struct Slot {
    provider: Box<dyn Provider>,
    lease: u64,
    budget: Budget,
    raw_generation: Option<u64>,
    subscription: Vec<String>,
    last: BTreeMap<String, u64>,
}
impl Slot {
    fn call(&mut self, r: Request, cancel: &Cancellation) -> Response {
        catch_unwind(AssertUnwindSafe(|| self.provider.handle(r, cancel)))
            .unwrap_or(Err(Fault::Failed))
    }
    fn check(&mut self, hub: &Hub, p: &str, ids: &[String], stamp: &Stamp) -> Result<(), Fault> {
        stamp.validate()?;
        let mut seen = BTreeSet::new();
        if ids.is_empty() || ids.len() > self.budget.series as usize {
            return Err(Fault::Invalid);
        }
        let state = hub.health(p)?;
        if state.state != Capability::Available {
            return Err(state.last_fault.unwrap_or(Fault::Unavailable));
        }
        let mut new = 0;
        for id in ids {
            if !seen.insert(id) {
                return Err(Fault::Invalid);
            }
            let m = hub.descriptor(p, id)?;
            if let Some(last) = self.last.get(id) {
                if stamp.mono_us.saturating_sub(*last) < self.budget.period_us.max(m.cadence.min_us)
                {
                    return Err(Fault::Exhausted);
                }
            } else {
                new += 1
            }
        }
        if self.last.len() + new > self.budget.series as usize {
            return Err(Fault::Exhausted);
        }
        // Charge before entering the adapter, including a failed attempt.
        for id in ids {
            self.last.insert(id.clone(), stamp.mono_us);
        }
        Ok(())
    }
}

fn commit(
    hub: &mut Hub,
    slot: &Slot,
    p: &str,
    request: &Request,
    mut b: Batch,
    gap: bool,
) -> Result<u64, Fault> {
    let (ids, stamp, complete) = match request {
        Request::Sample { ids, stamp } => (ids, stamp, true),
        Request::Next { stamp } => (&slot.subscription, stamp, false),
        _ => return Err(Fault::Invalid),
    };
    if b.provider != p || Some(b.generation) != slot.raw_generation || &b.stamp != stamp {
        return Err(Fault::Incompatible);
    }
    let allowed: BTreeSet<_> = ids.iter().collect();
    if b.samples.iter().any(|s| !allowed.contains(&s.id))
        || (complete && b.samples.len() != ids.len())
    {
        return Err(Fault::Invalid);
    }
    b.generation = hub.discover(p)?.generation;
    b.gap |= gap;
    hub.ingest(b)
}

pub type Dispatch<T = u64> = Vec<(String, Result<T, Fault>)>;
type HostReservation = (Budget, Option<(String, u64)>);
pub struct Runtime {
    hub: Hub,
    scheduler: Scheduler,
    governor: Governor,
    slots: BTreeMap<String, Slot>,
    // Host-owned resources (e.g. the native compatibility reader and Echo)
    // must participate in the same admission decisions as supervised workers.
    host: BTreeMap<u64, HostReservation>,
    now: Stamp,
}
fn health(state: Capability, last_fault: Option<Fault>) -> Health {
    Health {
        state,
        last_fault,
        diagnostics: BTreeMap::new(),
    }
}
impl Runtime {
    pub fn new(hub: Hub, scheduler: Scheduler, now: Stamp) -> Result<Self, Fault> {
        now.validate()?;
        Ok(Self {
            hub,
            scheduler,
            governor: Governor::default(),
            slots: BTreeMap::new(),
            host: BTreeMap::new(),
            now,
        })
    }
    /// Call advance with fresh conditions before reservation or delivery.
    /// The caller stops the owned resource before releasing its lease.
    pub fn reserve_host(&mut self, budget: Budget, c: &Conditions) -> Result<u64, Fault> {
        let id = self.governor.admit(self.now.mono_us, budget.clone(), c)?;
        self.host.insert(id, (budget, None));
        Ok(id)
    }
    pub fn release_host(&mut self, id: u64) -> bool {
        self.host.remove(&id).is_some() && self.governor.release(id)
    }
    pub fn host_valid(&self, id: u64, c: &Conditions) -> bool {
        self.host.contains_key(&id) && !self.governor.revoked(self.now.mono_us, c).contains(&id)
    }
    /// Commit a single already-acquired host observation without polling it again.
    /// A host lease cannot take over a worker's catalog or change provider names.
    pub fn publish(
        &mut self,
        id: u64,
        c: &Conditions,
        catalog: Catalog,
        batch: Batch,
    ) -> Result<u64, Fault> {
        if !self.host_valid(id, c) {
            return Err(Fault::Denied);
        }
        let (budget, last) = self.host.get_mut(&id).ok_or(Fault::Denied)?;
        if !budget
            .activities
            .contains(&crate::admission::Activity::Background)
            || batch.stamp != self.now
            || batch.provider != catalog.provider
            || catalog.metrics.len() > budget.series as usize
            || batch.samples.len() > budget.series as usize
            || catalog
                .conflicts
                .iter()
                .any(|k| !budget.exclusive.contains(k))
            || self.slots.contains_key(&catalog.provider)
            || last.as_ref().is_some_and(|(name, when)| {
                name != &catalog.provider
                    || self.now.mono_us.saturating_sub(*when) < budget.period_us
            })
        {
            return Err(Fault::Conflict);
        }
        catalog.validate()?.check(&catalog, &batch)?;
        *last = Some((catalog.provider.clone(), self.now.mono_us));
        if self.hub.discover(&catalog.provider) != Ok(&catalog) {
            self.hub.register(catalog)?;
        }
        self.hub.ingest(batch)
    }
    pub fn scheduler(&self) -> &Scheduler {
        &self.scheduler
    }
    pub fn defer_initial(&mut self, p: &str) {
        self.scheduler.defer_initial(p, self.now.mono_us);
    }
    pub fn cancel_series(&mut self, p: &str, id: &str) {
        self.scheduler.cancel(p, id);
    }
    pub fn hub(&self) -> &Hub {
        &self.hub
    }
    /// The budget is the host's allowlist for this adapter, including exclusive resources.
    pub fn connect(
        &mut self,
        p: &str,
        provider: impl Provider + 'static,
        budget: Budget,
        conditions: &Conditions,
        cancel: &Cancellation,
    ) -> Result<(), Fault> {
        cancel.check()?;
        if !text(p)
            || self.slots.contains_key(p)
            || self
                .host
                .values()
                .any(|(_, last)| last.as_ref().is_some_and(|(name, _)| name == p))
        {
            return Err(Fault::Conflict);
        }
        let lease = self
            .governor
            .admit(self.now.mono_us, budget.clone(), conditions)?;
        self.slots.insert(
            p.into(),
            Slot {
                provider: Box::new(provider),
                lease,
                budget,
                raw_generation: None,
                subscription: Vec::new(),
                last: BTreeMap::new(),
            },
        );
        if let Err(f) = self.manage(p, Request::Initialize, cancel) {
            let _ = self.disconnect(p);
            self.fault(p, f);
            return Err(f);
        }
        Ok(())
    }
    fn fault(&mut self, p: &str, f: Fault) {
        let _ = self.hub.update_health(p, health(fault_state(f), Some(f)));
    }
    pub fn disconnect(&mut self, p: &str) -> Response {
        let mut slot = self.slots.remove(p).ok_or(Fault::Unavailable)?;
        let result = slot.call(Request::Shutdown, &Cancellation::default());
        self.governor.release(slot.lease);
        self.scheduler.remove_provider(p);
        self.fault(p, Fault::Disconnected);
        match result? {
            Reply::Stopped => Ok(Reply::Stopped),
            _ => Err(Fault::Invalid),
        }
    }
    pub fn shutdown(&mut self) -> Vec<(String, Fault)> {
        let ids: Vec<_> = self.slots.keys().cloned().collect();
        ids.into_iter()
            .filter_map(|p| self.disconnect(&p).err().map(|e| (p, e)))
            .collect()
    }
    pub fn configure(&mut self, p: &str, id: &str, period: u64) -> Result<(), Fault> {
        let s = self.slots.get(p).ok_or(Fault::Unavailable)?;
        if period < s.budget.period_us {
            return Err(Fault::Denied);
        }
        self.scheduler.configure(&self.hub, p, id, period)
    }
    /// Recheck externally sampled safety state before every dispatch, including on-demand reads.
    pub fn advance(&mut self, now: Stamp, c: &Conditions) -> Result<Vec<String>, Fault> {
        if let Err(f) = now.elapsed(&self.now) {
            self.shutdown();
            return Err(f);
        }
        let revoked = self.governor.revoked(now.mono_us, c);
        let ids: Vec<_> = self
            .slots
            .iter()
            .filter(|(_, s)| revoked.contains(&s.lease))
            .map(|(p, _)| p.clone())
            .collect();
        for p in &ids {
            let _ = self.disconnect(p);
        }
        self.now = now;
        Ok(ids)
    }
    pub fn tick(
        &mut self,
        now: Stamp,
        c: &Conditions,
        cancel: &Cancellation,
        policy: Option<&dyn Adaptive>,
    ) -> Result<Dispatch, Fault> {
        self.dispatch(now, c, cancel, policy, |_, cursor| Ok(cursor))
    }

    /// Same admission, scheduling and cancellation as tick. Capture each
    /// successful commit before a later job can evict its cursor. At most
    /// one checked batch per dispatched job, with shared catalogs. No I/O.
    pub fn tick_records(
        &mut self,
        now: Stamp,
        c: &Conditions,
        cancel: &Cancellation,
        policy: Option<&dyn Adaptive>,
    ) -> Result<Dispatch<Committed>, Fault> {
        self.dispatch(now, c, cancel, policy, Hub::capture)
    }

    fn dispatch<T>(
        &mut self,
        now: Stamp,
        c: &Conditions,
        cancel: &Cancellation,
        policy: Option<&dyn Adaptive>,
        capture: impl Fn(&Hub, u64) -> Result<T, Fault>,
    ) -> Result<Dispatch<T>, Fault> {
        if cancel.check().is_err() {
            self.shutdown();
            return Err(Fault::Cancelled);
        }
        self.advance(now.clone(), c)?;
        self.scheduler.tick(now.clone(), cancel, policy)?;
        let mut due = BTreeMap::new();
        while let Some(job) = self.scheduler.pop() {
            due.insert(job.provider.clone(), job);
        }
        let multiple = due.len() > 1;
        let mut replies = BTreeMap::new();
        // Start independent calls together so deadlines overlap. Single-adapter ticks
        // have no thread creation cost. A slot has at most one in-flight request.
        std::thread::scope(|scope| {
            let mut running = Vec::new();
            for (p, slot) in &mut self.slots {
                let Some(job) = due.get(p) else { continue };
                let request = Request::Sample {
                    ids: job.ids.clone(),
                    stamp: now.clone(),
                };
                let check = self.hub.discover(p).and_then(|cat| {
                    if cat.generation != job.generation {
                        return Err(Fault::Incompatible);
                    }
                    slot.check(&self.hub, p, &job.ids, &now)
                });
                if let Err(f) = check {
                    replies.insert(p.clone(), Err(f));
                    continue;
                }
                if multiple {
                    let call = std::thread::Builder::new()
                        .spawn_scoped(scope, move || slot.call(request, cancel));
                    match call {
                        Ok(handle) => running.push((p.clone(), handle)),
                        Err(_) => {
                            replies.insert(p.clone(), Err(Fault::Exhausted));
                        }
                    }
                } else {
                    replies.insert(p.clone(), slot.call(request, cancel));
                }
            }
            for (p, handle) in running {
                replies.insert(p, handle.join().unwrap_or(Err(Fault::Failed)));
            }
        });
        let mut out = Vec::with_capacity(due.len());
        for (p, job) in due {
            let result = replies
                .remove(&p)
                .unwrap_or(Err(Fault::Unavailable))
                .and_then(|reply| {
                    let Reply::Batch(b) = reply else {
                        return Err(Fault::Invalid);
                    };
                    let slot = self.slots.get(&p).ok_or(Fault::Unavailable)?;
                    let request = Request::Sample {
                        ids: job.ids,
                        stamp: now.clone(),
                    };
                    let cursor = commit(&mut self.hub, slot, &p, &request, b, job.gap)?;
                    capture(&self.hub, cursor)
                });
            if let Err(f) = result {
                self.fault(&p, f)
            }
            out.push((p, result));
        }
        if cancel.check().is_err() {
            self.shutdown();
            return Err(Fault::Cancelled);
        }
        Ok(out)
    }
    /// A single explicit request. Return its original committed cursor so
    /// hosts can forward exactly the checked batch to storage and subscribers.
    pub fn sample_once(
        &mut self,
        p: &str,
        ids: Vec<String>,
        cancel: &Cancellation,
    ) -> Result<u64, Fault> {
        if !self.hub.discover(p)?.modes.contains(&Mode::OnDemand) {
            return Err(Fault::Unsupported);
        }
        let r = Request::Sample {
            ids,
            stamp: self.now.clone(),
        };
        let answer = self
            .invoke(p, r, cancel, true)
            .and_then(|(_, n)| n.ok_or(Fault::Invalid));
        if let Err(f) = answer {
            self.fault(p, f);
        }
        answer
    }
    fn invoke(
        &mut self,
        p: &str,
        r: Request,
        cancel: &Cancellation,
        gap: bool,
    ) -> Result<(Reply, Option<u64>), Fault> {
        cancel.check()?;
        let slot = self.slots.get_mut(p).ok_or(Fault::Unavailable)?;
        match &r {
            Request::Sample { ids, .. } | Request::Subscribe { ids, .. } => {
                if let Request::Sample { stamp, .. } = &r {
                    if stamp != &self.now {
                        return Err(Fault::Invalid);
                    }
                    slot.check(&self.hub, p, ids, stamp)?;
                } else {
                    if ids.is_empty() || ids.len() > slot.budget.series as usize {
                        return Err(Fault::Invalid);
                    }
                    for id in ids {
                        self.hub.descriptor(p, id)?;
                    }
                }
            }
            Request::Next { stamp } => {
                if stamp != &self.now {
                    return Err(Fault::Invalid);
                }
                let ids = slot.subscription.clone();
                slot.check(&self.hub, p, &ids, stamp)?;
            }
            _ => {}
        }
        let mut reply = slot.call(r.clone(), cancel)?;
        let init = matches!(r, Request::Initialize | Request::Recover);
        if init {
            if reply != Reply::Ready {
                return Err(Fault::Invalid);
            }
            reply = slot.call(Request::Discover, cancel)?;
        }
        let mut cursor = None;
        match (&r, &mut reply) {
            (Request::Discover | Request::Initialize | Request::Recover, Reply::Catalog(c))
                if c.provider == p =>
            {
                if c.conflicts
                    .iter()
                    .any(|key| !slot.budget.exclusive.contains(key))
                {
                    return Err(Fault::Conflict);
                }
                let raw = c.generation;
                c.validate()?;
                if let Ok(prev) = self.hub.discover(p) {
                    if slot.raw_generation.is_some_and(|n| raw < n) {
                        return Err(Fault::Conflict);
                    }
                    let changed = slot.raw_generation != Some(raw);
                    if r == Request::Recover && !changed {
                        return Err(Fault::Conflict);
                    }
                    c.generation = prev.generation + u64::from(changed);
                }
                self.hub.register(c.clone())?;
                if slot.raw_generation != Some(raw) {
                    self.scheduler.remove_provider(p);
                    slot.last.clear();
                    slot.subscription.clear();
                }
                slot.raw_generation = Some(raw);
                if init {
                    reply = Reply::Ready
                }
            }
            (Request::Sample { .. } | Request::Next { .. }, Reply::Batch(b)) => {
                let n = commit(&mut self.hub, slot, p, &r, b.clone(), gap)?;
                *b = self.hub.evidence(n).ok_or(Fault::Invalid)?.1.clone();
                cursor = Some(n);
            }
            (Request::Health, Reply::Health(h)) => self.hub.update_health(p, h.clone())?,
            (Request::Subscribe { ids, .. }, Reply::Ready) => slot.subscription = ids.clone(),
            (Request::Unsubscribe, Reply::Ready) => slot.subscription.clear(),
            (Request::Next { .. }, Reply::Idle) => {}
            _ => return Err(Fault::Invalid),
        }
        Ok((reply, cursor))
    }
}
impl Management for Runtime {
    fn manage(&mut self, p: &str, r: Request, cancel: &Cancellation) -> Response {
        if r == Request::Shutdown {
            return self.disconnect(p);
        }
        let answer = self.invoke(p, r, cancel, false).map(|a| a.0);
        if let Err(f) = answer {
            self.fault(p, f)
        }
        answer
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        self.shutdown();
    }
}
