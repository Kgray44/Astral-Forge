//! Profile-owned rotation. Only Fusion's collector calls step. Readers see
//! committed T0 records, never a worker. A new profile starts new cursors.
//! Each registration has its own generation and distinct-ID allowance.
use super::*;
use serde::Deserialize;

const GROUPS: [&str; 5] = ["process", "thread", "display", "audio", "events"];
const PROBES: usize = 512;
const SCAN: usize = 65_536;
const WIRE: usize = 1 << 20;
const TIMEOUT: Duration = Duration::from_millis(1400);

fn task(group: &str) -> bool {
    matches!(group, "process" | "thread")
}

#[derive(Deserialize)]
struct Plan {
    group: String,
    provider: String,
    worker: String,
    modes: Vec<Mode>,
    exclusive: Vec<String>,
    catalog_limit: usize,
    active_limit: usize,
    lease_us: u64,
    cadence_us: CadencePlan,
}
#[derive(Deserialize)]
struct CadencePlan {
    minimum: u64,
    recommended: u64,
    stale: u64,
}

fn plan(group: &str) -> Result<Plan, Fault> {
    #[derive(Deserialize)]
    struct Manifest {
        sentinel_version: u16,
        automatic_subscription: bool,
        response_limit_bytes: usize,
        max_task_scan: usize,
        max_task_probes: usize,
        providers: Vec<Plan>,
    }
    let m: Manifest = serde_json::from_str(include_str!(
        "../../../crates/windows-native/registration.json"
    ))
    .map_err(|_| Fault::Invalid)?;
    let mut matching = m.providers.into_iter().filter(|p| p.group == group);
    let p = matching.next().ok_or(Fault::Unsupported)?;
    let limits = match group {
        "process" => (640, 40),
        "thread" => (384, 24),
        "display" => (96, 32),
        "audio" => (192, 32),
        "events" => (32, 16),
        _ => return Err(Fault::Unsupported),
    };
    let period = if task(group) { 5 } else { 30 } * SECOND;
    if !GROUPS.contains(&group)
        || matching.next().is_some()
        || m.sentinel_version != 1
        || m.automatic_subscription
        || m.response_limit_bytes != WIRE
        || m.max_task_scan != SCAN
        || m.max_task_probes != PROBES
        || p.worker != format!("astral-windows-{group}.exe")
        || p.provider != format!("windows.{group}")
        || !p.modes.contains(&Mode::OnDemand)
        || !p.exclusive.is_empty()
        || (p.catalog_limit, p.active_limit) != limits
        || !(period..=180 * SECOND).contains(&p.lease_us)
        || p.cadence_us.recommended != period
        || p.cadence_us.minimum > 5 * SECOND
        || p.cadence_us.stale < period
    {
        return Err(Fault::Incompatible);
    }
    Ok(p)
}

// Task cursors order a scan only. The worker revalidates exact creation
// FILETIMEs. Other groups resume by ID rather than a shifting array index.
#[derive(Default, Clone)]
struct Cursor {
    after: u32,
    skip: usize,
    key: String,
}

#[derive(Clone)]
struct Page {
    ids: Vec<String>,
    next: Cursor,
    end: bool,
    deferred: usize,
    unavailable: usize,
    paired: bool,
}

fn page(p: &Plan, c: &Catalog, pos: &Cursor, h: &Health) -> Result<Page, Fault> {
    // T0 already validated the registration. Bound even the first frame,
    // with room for a full worker reply and Fusion's update metadata.
    if c.provider != p.provider
        || !c.modes.contains(&Mode::OnDemand)
        || c.metrics.len() > p.catalog_limit
        || serde_json::to_vec(c).map_err(|_| Fault::Invalid)?.len() + WIRE + 1024
            > MAX_FRAME - 65536
    {
        return Err(Fault::Exhausted);
    }
    let mut available: Vec<_> = c
        .metrics
        .iter()
        .filter(|d| d.state == Capability::Available)
        .collect();
    available.sort_unstable_by(|a, b| a.id.cmp(&b.id));
    let unavailable = c.metrics.len() - available.len();
    let mut next = Cursor::default();
    let end;
    let mut offset = 0;
    if task(&p.group) {
        if c.metrics.len() > p.active_limit || !h.diagnostics.contains_key("rotation_candidates") {
            return Err(Fault::Incompatible);
        }
        let mut last = pos.after;
        for d in &c.devices {
            let Anchor::Task { id, .. } = &d.anchor else {
                return Err(Fault::Invalid);
            };
            if *id <= pos.after {
                return Err(Fault::Invalid);
            }
            last = last.max(*id);
        }
        let more = h
            .diagnostics
            .get("omitted_task_candidates")
            .copied()
            .unwrap_or(0)
            > 0;
        if more && last > pos.after {
            next.after = last;
        } else if more && h.diagnostics.contains_key("probe_limit") && pos.skip + PROBES < SCAN {
            // Even a completely inaccessible window must not starve its successor.
            next.after = pos.after;
            next.skip = pos.skip + PROBES;
        }
        end = next.after == 0 && next.skip == 0;
    } else {
        offset = available.partition_point(|m| m.id <= pos.key);
        if offset == available.len() {
            offset = 0;
        }
        end = offset + p.active_limit >= available.len();
        if !end {
            next.key = available[offset + p.active_limit - 1].id.clone();
        }
    }
    let slice = &available[offset..available.len().min(offset + p.active_limit)];
    // A first task delta is Reset. A live event only covers a measured
    // interval. Never synthesize a rate or replay a historical occurrence.
    let paired = slice
        .iter()
        .any(|d| d.kind == Kind::Event || (task(&p.group) && d.name == "cpu"));
    let interval = if paired {
        5 * SECOND
    } else {
        p.cadence_us.recommended
    };
    if slice.iter().any(|d| !d.cadence.supports(interval)) {
        return Err(Fault::Incompatible);
    }
    Ok(Page {
        ids: slice.iter().map(|d| d.id.clone()).collect(),
        next,
        end,
        deferred: available.len() - slice.len(),
        unavailable,
        paired,
    })
}

#[derive(Default)]
struct Progress {
    cursor: Cursor,
    due: u64,
    ordinal: u32,
    passes: u32,
    last: Option<u64>,
    spacing: Option<u64>,
    setup: Option<u64>,
    health: Option<Health>,
    fault: Option<Fault>,
    faults: u32,
    missed: u32,
    interrupted: u32,
    registered: usize,
    selected: usize,
    unsuccessful: usize,
    deferred: usize,
    unavailable: usize,
    stale_us: u64,
}

impl Progress {
    fn advance(&mut self, page: Page) {
        self.cursor = page.next;
        self.ordinal = self.ordinal.saturating_add(1);
        if page.end {
            self.passes = self.passes.saturating_add(1);
        }
    }

    fn observe(&mut self, batch: &Batch) {
        let t = batch.stamp.mono_us;
        self.spacing = self.last.and_then(|last| t.checked_sub(last));
        self.last = Some(t);
        self.selected = batch.samples.len();
        self.unsuccessful = batch
            .samples
            .iter()
            .filter(|s| !matches!(s.quality, Quality::Good | Quality::Wrapped))
            .count();
        self.fault = None;
    }

    fn state(&self, group: &str, now: u64, held: bool, waiting: bool) -> ProviderState {
        let id = format!("windows.{group}");
        let period = if task(group) { 5 } else { 30 } * SECOND;
        let mut result = row(&id, &format!("astral-windows-{group}.exe"), "");
        let age = self.last.map(|t| now.saturating_sub(t));
        let stale = age.is_some_and(|v| v >= self.stale_us);
        let mut h = self.health.clone().unwrap_or(Health {
            state: Capability::Unavailable,
            last_fault: None,
            diagnostics: BTreeMap::new(),
        });
        let omitted = h.diagnostics.get("omitted_series").copied().unwrap_or(0);
        let pending = h
            .diagnostics
            .get("omitted_task_candidates")
            .copied()
            .unwrap_or(0);
        let phase = if held {
            "Paused".to_owned()
        } else if let Some(f) = self.fault {
            format!("Retry · {f:?}")
        } else if waiting {
            "Scheduled interval read".to_owned()
        } else if self.last.is_none() || now >= self.due {
            "Awaiting turn".to_owned()
        } else {
            "Scheduled rotation".to_owned()
        };
        // The timeline records changes of status. Keep the clock in diagnostics.
        let freshness = if age.is_none() {
            "no sample"
        } else if stale {
            "stale"
        } else {
            "recent"
        };
        result.status = format!(
            "{phase} · page {} · {} passes · {}/{} selected · {freshness} · {} without value · {} deferred · {} unavailable · {omitted} omitted · {pending} tasks pending",
            self.ordinal, self.passes, self.selected, self.registered, self.unsuccessful,
            self.deferred, self.unavailable
        );
        if held || stale || self.fault.is_some() {
            h.state = match self.fault {
                Some(Fault::Denied) => Capability::Denied,
                Some(Fault::Unsupported) => Capability::Unsupported,
                Some(Fault::Failed | Fault::Invalid | Fault::Incompatible) => Capability::Failed,
                _ => Capability::Unavailable,
            };
        }
        h.last_fault = self.fault.or(h.last_fault);
        for (key, count) in [
            ("rotation_pages", self.ordinal),
            ("rotation_passes", self.passes),
            ("registered", self.registered as u32),
            ("selected", self.selected as u32),
            ("deferred", self.deferred as u32),
            ("unavailable", self.unavailable as u32),
            ("unsuccessful", self.unsuccessful as u32),
            ("rotation_faults", self.faults),
            ("missed_intervals", self.missed),
            ("interrupted", self.interrupted),
        ] {
            h.diagnostics.insert(key.into(), count);
        }
        if let Some(us) = age {
            h.diagnostics.insert(
                "last_sample_age_ms".into(),
                (us / 1000).min(u32::MAX as u64) as u32,
            );
        }
        result.health = Some(h);
        result.metrics = self.registered;
        result.policy_us = Some(period);
        result.retry_ms = self.fault.map(|_| self.due.saturating_sub(now) / 1000);
        result.setup_us = self.setup;
        result.spacing_us = self.spacing;
        result
    }
}

struct Visit {
    index: usize,
    page: Page,
    due: u64,
}

#[derive(Default)]
pub(super) struct Rotation {
    slots: [Progress; GROUPS.len()],
    turn: usize,
    earliest: u64,
    live: Option<Visit>,
    held: bool,
}

impl Rotation {
    fn choose(&mut self, now: u64) -> Option<usize> {
        if self.held || self.live.is_some() || now < self.earliest {
            return None;
        }
        let i = (0..GROUPS.len())
            .map(|n| (self.turn + n) % GROUPS.len())
            .find(|&n| self.slots[n].due <= now)?;
        self.turn = (i + 1) % GROUPS.len();
        self.earliest = now.saturating_add(SECOND);
        Some(i)
    }
}

fn health_fault(h: &Health) -> Option<Fault> {
    if let Some(fault) = h.last_fault {
        return Some(fault);
    }
    match h.state {
        Capability::Denied => Some(Fault::Denied),
        Capability::Unsupported => Some(Fault::Unsupported),
        Capability::Failed => Some(Fault::Failed),
        Capability::Unavailable | Capability::Gone => Some(Fault::Unavailable),
        Capability::Available if h.diagnostics.get("rediscover").copied().unwrap_or(0) > 0 => {
            Some(Fault::Incompatible)
        }
        Capability::Available => None,
    }
}

impl Fusion {
    pub(super) fn windows_states(&self) -> Vec<ProviderState> {
        let now = metrics::ticks() * 1000;
        GROUPS
            .iter()
            .enumerate()
            .map(|(i, group)| {
                self.windows.slots[i].state(
                    group,
                    now,
                    self.windows.held,
                    self.windows.live.as_ref().is_some_and(|v| v.index == i),
                )
            })
            .collect()
    }

    pub(super) fn windows_stop(&mut self) {
        if let Some(v) = self.windows.live.take() {
            let s = &mut self.windows.slots[v.index];
            s.interrupted = s.interrupted.saturating_add(1);
            self.windows_close(v.index, None);
        }
        if !self.windows.held {
            for group in GROUPS {
                self.projection.forget(&format!("windows.{group}"));
            }
        }
        self.windows.held = true;
    }

    fn windows_failed(&mut self, i: usize, fault: Fault) {
        let slot = &mut self.windows.slots[i];
        slot.fault = Some(fault);
        slot.faults = slot.faults.saturating_add(1);
        slot.due = slot.due.max(self.stamp.mono_us.saturating_add(30 * SECOND));
        self.projection.forget(&format!("windows.{}", GROUPS[i]));
    }

    // Called only for a successfully connected slot. A failed connect may
    // instead signal a conflict with another owner, who must remain untouched.
    fn windows_close(&mut self, i: usize, fault: Option<Fault>) {
        let id = format!("windows.{}", GROUPS[i]);
        let cleanup = self.host.disconnect(&id);
        if let Some(err) = fault.or_else(|| cleanup.err()) {
            self.windows_failed(i, err);
        }
    }

    fn windows_open(&mut self, i: usize, p: &Plan, c: &Conditions) -> Result<(), Fault> {
        self.cancel.check()?;
        let path = self.install.join(&p.worker);
        if !path.is_file() {
            return Err(Fault::Dependency);
        }
        let started = Instant::now();
        let pos = &self.windows.slots[i].cursor;
        let worker = if task(&p.group) {
            Worker::start_with_args(
                &path,
                &[
                    "rotate",
                    &self.stamp.boot,
                    &pos.after.to_string(),
                    &pos.skip.to_string(),
                ],
                TIMEOUT,
            )?
        } else {
            Worker::start_with_boot(&path, &self.stamp.boot, TIMEOUT)?
        };
        // Event occurrence ages need a second read on the same handle.
        // A paired interval is five seconds. New event pages remain 30 s apart.
        let min_period = if p.group == "events" {
            5 * SECOND
        } else {
            p.cadence_us.recommended
        };
        let mut budget = background(min_period, p.active_limit, &[]);
        budget.duration_us = p.lease_us;
        self.host
            .connect(&p.provider, worker, budget, c, &self.cancel)?;
        self.windows.slots[i].setup =
            Some(started.elapsed().as_micros().min(MAX_SAFE_INTEGER as u128) as u64);
        Ok(())
    }

    fn windows_page(&mut self, i: usize, p: &Plan) -> Result<Page, Fault> {
        let Reply::Health(h) = self
            .host
            .manage(&p.provider, Request::Health, &self.cancel)?
        else {
            return Err(Fault::Invalid);
        };
        let c = self.host.hub().discover(&p.provider)?;
        let s = &mut self.windows.slots[i];
        let selected = page(p, c, &s.cursor, &h)?;
        let fault = health_fault(&h);
        s.health = Some(h);
        s.registered = c.metrics.len();
        s.selected = 0;
        s.unsuccessful = 0;
        s.deferred = selected.deferred;
        s.unavailable = selected.unavailable;
        s.stale_us = p.cadence_us.stale;
        if selected.ids.is_empty() || fault.is_some() {
            // The scan itself completed. Do not retry a denied-only window forever.
            s.advance(selected);
            return Err(fault.unwrap_or(Fault::Unavailable));
        }
        Ok(selected)
    }

    fn windows_read(
        &mut self,
        i: usize,
        page: &Page,
        deliver: &mut impl FnMut(Option<metrics::Batch>, Record),
    ) -> Result<(), Fault> {
        let id = format!("windows.{}", GROUPS[i]);
        let cursor = self.host.sample_once(&id, page.ids.clone(), &self.cancel)?;
        // Forward the checked commit before health, shutdown or any further
        // ingestion. A broken Directory must not suppress the Echo handoff.
        let (catalog, batch) = self.host.hub().evidence(cursor).ok_or(Fault::Unavailable)?;
        let projected = self.projection.update(catalog, batch);
        self.windows.slots[i].observe(batch);
        deliver(
            None,
            Record {
                catalog: Arc::new(catalog.clone()),
                batch: batch.clone(),
            },
        );
        let result = projected.and_then(|_| self.host.manage(&id, Request::Health, &self.cancel));
        let mut h = match result {
            Ok(Reply::Health(h)) => h,
            other => {
                // The batch was already committed. Move past this page even
                // if projection or the follow-up health request failed.
                self.windows.slots[i].advance(page.clone());
                return Err(other.err().unwrap_or(Fault::Invalid));
            }
        };
        let slot = &mut self.windows.slots[i];
        // Discovery and sampling have different diagnostics. Keep the page's
        // scan coverage when the provider replaces its per-request counters.
        if let Some(old) = &slot.health {
            for key in [
                "rotation_before",
                "rotation_candidates",
                "omitted_task_candidates",
                "potential_series_omitted",
                "omitted_series",
                "scan_limit",
                "probe_limit",
                "task_limit",
                "task_Denied",
                "task_Gone",
            ] {
                if let Some(&count) = old.diagnostics.get(key) {
                    h.diagnostics.entry(key.into()).or_insert(count);
                }
            }
        }
        let fault = health_fault(&h);
        slot.health = Some(h);
        if let Some(fault) = fault {
            slot.advance(page.clone());
            return Err(fault);
        }
        Ok(())
    }

    pub(super) fn windows_step(
        &mut self,
        c: &Conditions,
        pressure: bool,
        deliver: &mut impl FnMut(Option<metrics::Batch>, Record),
    ) {
        if self.selection.profile != Profile::Windows
            || self.windows_held(c, pressure)
            || self.cancel.check().is_err()
        {
            self.windows_stop();
            return;
        }
        self.windows.held = false;
        let now = self.stamp.mono_us;
        if let Some(live) = self.windows.live.as_ref() {
            if now < live.due {
                return;
            }
            let Some(v) = self.windows.live.take() else {
                return;
            };
            let i = v.index;
            let s = &mut self.windows.slots[i];
            if now >= v.due.saturating_add(5 * SECOND) {
                s.missed = s
                    .missed
                    .saturating_add(((now - v.due) / (5 * SECOND)).min(u32::MAX as u64) as u32);
            }
            let result = self.windows_read(i, &v.page, deliver);
            if result.is_ok() {
                self.windows.slots[i].advance(v.page);
            }
            self.windows.earliest = now.saturating_add(SECOND);
            self.windows_close(i, result.err());
            return;
        }

        let Some(i) = self.windows.choose(now) else {
            return;
        };
        let p = match plan(GROUPS[i]) {
            Ok(p) => p,
            Err(f) => return self.windows_failed(i, f),
        };
        // Only charge a new page. The paired interval read above belongs
        // to the same visit, even when its source is also a manual group.
        if !task(GROUPS[i]) {
            let Some(source) = Source::ALL
                .into_iter()
                .find(|s| s.manual() && s.id() == p.provider)
            else {
                return self.windows_failed(i, Fault::Invalid);
            };
            if let Err(wait) = self.windows_starts.claim(source, Instant::now()) {
                self.windows.slots[i].due = now.saturating_add(wait.as_micros() as u64);
                return;
            }
        }
        if let Err(f) = self.windows_open(i, &p, c) {
            self.windows_failed(i, f);
            return;
        }
        let first = self.windows_page(i, &p).and_then(|page| {
            // Recheck admission and stamp at actual acquisition after discovery.
            self.cancel.check()?;
            self.stamp = self.clock.stamp(metrics::now(), metrics::ticks());
            let conditions = self.current_conditions();
            self.leases(&conditions)?;
            if self.windows_held(&conditions, false) {
                return Err(Fault::Exhausted);
            }
            self.windows.earliest = self.stamp.mono_us.saturating_add(SECOND);
            self.windows.slots[i].due = self.stamp.mono_us.saturating_add(p.cadence_us.recommended);
            self.windows_read(i, &page, deliver)?;
            Ok(page)
        });
        match first {
            Ok(page) if page.paired => {
                self.windows.live = Some(Visit {
                    index: i,
                    page,
                    due: self.stamp.mono_us.saturating_add(5 * SECOND),
                });
            }
            Ok(page) => {
                self.windows.slots[i].advance(page);
                self.windows_close(i, None);
            }
            Err(f) => self.windows_close(i, Some(f)),
        }
    }
}

#[cfg(test)]
mod hosted;

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog(group: &str, n: usize) -> Catalog {
        let p = plan(group).unwrap();
        let device = Device {
            local_id: "fixture".into(),
            label: "fixture".into(),
            state: Capability::Available,
            kind: if task(group) {
                DeviceKind::Process
            } else {
                DeviceKind::System
            },
            anchor: if task(group) {
                Anchor::Task {
                    boot: "fixture".into(),
                    id: 108,
                    creation_ticks: "123".into(),
                }
            } else {
                Anchor::Persistent("fixture".into())
            },
        };
        Catalog {
            provider: p.provider,
            provider_version: "fixture".into(),
            generation: 1,
            modes: vec![Mode::OnDemand],
            dependencies: BTreeMap::new(),
            privileges: BTreeMap::new(),
            conflicts: vec![],
            devices: vec![device],
            metrics: (0..n)
                .map(|i| Descriptor {
                    id: format!("field.{i:03}"),
                    device: "fixture".into(),
                    original_id: "raw".into(),
                    taxonomy: "test".into(),
                    semantics: "fixture".into(),
                    name: if task(group) {
                        "cpu".into()
                    } else {
                        "detail".into()
                    },
                    description: "test".into(),
                    unit: "count".into(),
                    original_unit: "count".into(),
                    source: "fixture".into(),
                    class: Class::Synthetic,
                    kind: Kind::Gauge,
                    state: Capability::Available,
                    verification: Verification::Synthetic,
                    cadence: Cadence {
                        min_us: SECOND,
                        default_us: p.cadence_us.recommended,
                        max_us: 60 * SECOND,
                        stale_us: p.cadence_us.stale,
                    },
                })
                .collect(),
        }
    }

    fn health() -> Health {
        Health {
            state: Capability::Available,
            last_fault: None,
            diagnostics: BTreeMap::new(),
        }
    }

    #[test]
    fn age_is_quiet_between_transitions_and_bad_health_invalidates() {
        let progress = Progress {
            last: Some(SECOND),
            stale_us: 15 * SECOND,
            health: Some(health()),
            ..Progress::default()
        };
        let a = progress.state("process", 2 * SECOND, false, false);
        let b = progress.state("process", 3 * SECOND, false, false);
        assert_eq!(a.status, b.status);
        assert_eq!(b.health.unwrap().diagnostics["last_sample_age_ms"], 2000);
        let stale = progress.state("process", 16 * SECOND, false, false);
        assert!(stale.status.contains("stale"));
        let mut h = health();
        assert_eq!(health_fault(&h), None);
        h.diagnostics.insert("rediscover".into(), 1);
        assert_eq!(health_fault(&h), Some(Fault::Incompatible));
        h.state = Capability::Denied;
        assert_eq!(health_fault(&h), Some(Fault::Denied));
        h.state = Capability::Unavailable;
        assert_eq!(health_fault(&h), Some(Fault::Unavailable));
    }

    #[test]
    fn bounded_manifest_and_due_rotation() {
        let mut r = Rotation::default();
        for (i, group) in GROUPS.iter().enumerate() {
            let p = plan(group).unwrap();
            assert!(p.active_limit <= p.catalog_limit);
            let t = i as u64 * SECOND;
            assert_eq!(r.choose(t), Some(i));
            assert_eq!(r.choose(t), None);
        }
        for group in [
            "gpu",
            "inventory",
            "disk",
            "memory",
            "power",
            "core",
            "network",
        ] {
            assert!(plan(group).is_err());
        }
        r.slots[0].due = 100 * SECOND;
        assert_eq!(r.choose(6 * SECOND), Some(1));
        r.held = true;
        assert_eq!(r.choose(101 * SECOND), None);
    }

    #[test]
    fn bounded_pages_do_not_restart_after_churn() {
        let p = plan("audio").unwrap();
        let mut c = catalog("audio", 66);
        c.metrics[1].state = Capability::Denied;
        c.metrics.reverse();
        let mut s = Progress::default();
        let first = page(&p, &c, &s.cursor, &health()).unwrap();
        assert_eq!(
            (first.ids.len(), first.deferred, first.unavailable),
            (32, 33, 1)
        );
        assert!(!first.ids.contains(&"field.001".to_owned()));
        s.advance(first);
        c.generation += 1;
        c.metrics.retain(|m| m.id != "field.032");
        let next = page(&p, &c, &s.cursor, &health()).unwrap();
        assert_eq!(next.ids[0], "field.033");
        s.advance(next);
        let tail = page(&p, &c, &s.cursor, &health()).unwrap();
        assert_eq!(tail.ids, ["field.065"]);
        s.advance(tail);
        assert_eq!((s.ordinal, s.passes, s.cursor.key.as_str()), (3, 1, ""));
        assert!(page(&p, &catalog("audio", 193), &s.cursor, &health()).is_err());
    }

    #[test]
    fn task_progress_uses_verified_anchors_and_survives_an_inaccessible_window() {
        let p = plan("process").unwrap();
        let mut c = catalog("process", 20);
        let mut h = health();
        let mut s = Progress::default();
        h.diagnostics.insert("rotation_candidates".into(), 2048);
        h.diagnostics.insert("omitted_task_candidates".into(), 2047);
        let first = page(&p, &c, &s.cursor, &h).unwrap();
        assert!(first.paired);
        s.advance(first);
        assert_eq!(s.cursor.after, 108);
        assert!(page(&p, &c, &s.cursor, &h).is_err());
        c.metrics.clear();
        c.devices.clear();
        h.diagnostics.insert("probe_limit".into(), 1);
        s.advance(page(&p, &c, &s.cursor, &h).unwrap());
        assert_eq!((s.cursor.after, s.cursor.skip), (108, 512));
        h.diagnostics.clear();
        h.diagnostics.insert("rotation_candidates".into(), 0);
        s.advance(page(&p, &c, &s.cursor, &h).unwrap());
        assert_eq!((s.cursor.after, s.cursor.skip, s.passes), (0, 0, 1));
    }

    struct Fixture(Catalog);
    impl Provider for Fixture {
        fn handle(&mut self, r: Request, cancel: &Cancellation) -> Response {
            if r == Request::Shutdown {
                return Ok(Reply::Stopped);
            }
            cancel.check()?;
            Ok(match r {
                Request::Initialize => Reply::Ready,
                Request::Discover => Reply::Catalog(self.0.clone()),
                Request::Health => Reply::Health(health()),
                Request::Sample { stamp, ids } => Reply::Batch(Batch {
                    stamp,
                    provider: self.0.provider.clone(),
                    provider_version: "fixture".into(),
                    sequence: 1,
                    generation: self.0.generation,
                    gap: true,
                    samples: ids
                        .into_iter()
                        .map(|id| Sample {
                            id,
                            quality: Quality::Missing,
                            value: None,
                            uncertainty: None,
                            age_us: 0,
                            interval_us: 0,
                        })
                        .collect(),
                }),
                _ => return Err(Fault::Unsupported),
            })
        }
    }

    #[test]
    fn checked_delivery_survives_projection_failure_and_host_reconnect() {
        let mut f = Fusion::new(
            Directory::default(),
            Selection {
                profile: Profile::Windows,
                ..Selection::default()
            },
            Permit::default(),
            32 << 20,
            Cancellation::default(),
        )
        .unwrap();
        let p = plan("display").unwrap();
        let i = GROUPS.iter().position(|g| *g == "display").unwrap();
        let mut delivered = vec![];
        for generation in 1..=2 {
            let c = catalog("display", 3);
            f.host
                .connect(
                    &p.provider,
                    Fixture(c.clone()),
                    background(30 * SECOND, 3, &[]),
                    &Conditions::default(),
                    &f.cancel,
                )
                .unwrap();
            let selected = f.windows_page(i, &p).unwrap();
            if generation == 1 {
                let mut future = c;
                future.generation = 9;
                f.projection
                    .directory
                    .register(future, |_| Ok(None))
                    .unwrap();
            }
            let result = f.windows_read(i, &selected, &mut |raw, record| {
                assert!(raw.is_none());
                delivered.push(record.batch.generation);
            });
            if generation == 1 {
                assert_eq!(result, Err(Fault::Incompatible));
            } else {
                result.unwrap();
            }
            f.windows_close(i, result.err());
        }
        assert_eq!(delivered, [1, 2]);
        let slot = &f.windows.slots[i];
        assert_eq!(slot.unsuccessful, 3);
        let late = slot.state("display", f.stamp.mono_us + slot.stale_us, false, false);
        assert_eq!(late.health.unwrap().state, Capability::Unavailable);
        f.windows_stop();
        assert!(f
            .windows_states()
            .iter()
            .all(|s| s.status.contains("Paused")));
        assert_eq!(f.windows_states().len(), GROUPS.len());
        assert!(f.host.shutdown().is_empty());
    }
}
