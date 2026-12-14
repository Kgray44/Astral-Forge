//! Replay and native capture share all ordering, attribution and analysis.
#![cfg_attr(not(any(test, windows)), allow(dead_code))]
use super::{
    decode::{Data, Event},
    *,
};
use std::collections::{BTreeMap, HashMap};

type Fields = BTreeMap<String, String>;

#[derive(Default, Debug, Serialize)]
pub struct Summary {
    pub retained: u32,
    pub loss: Loss,
    pub active_us: u64,
    pub triggered: bool,
    pub limit_reached: bool,
    pub counts: BTreeMap<&'static str, u32>,
    pub derived_per_second: BTreeMap<&'static str, f64>,
    pub derived_bytes_per_second: BTreeMap<&'static str, f64>,
    pub derived_latency_us: BTreeMap<&'static str, Distribution>,
    pub peak_observed_disk_requests: Option<usize>,
    pub unmatched_disk_starts: usize,
    pub ambiguous_disk_keys: usize,
    pub peak_observed_file_requests: Option<usize>,
    pub unmatched_file_starts: usize,
    pub ambiguous_file_keys: usize,
    pub task_anchored: u32,
}
#[derive(Debug, Serialize)]
pub struct Distribution {
    pub n: usize,
    pub p50: u64,
    pub p95: u64,
    pub p99: u64,
    pub max: u64,
}

pub(crate) struct Row {
    pub mono_us: u64,
    pub fields: Fields,
    pub gap: bool,
}
pub(crate) struct Capture {
    pub start: Stamp,
    pub rows: VecDeque<Row>,
    pub summary: Summary,
}
#[derive(Default)]
pub(crate) struct Identities {
    processes: HashMap<u32, Option<u64>>,
    threads: HashMap<u32, Option<(u32, u64)>>,
}

impl Identities {
    pub fn resolve(&mut self, e: &Event, lookup: impl Fn(u32, bool) -> Option<(u32, u64)>) {
        let mut pid = e.pid;
        if e.tid != 0 && self.threads.len() < 512 {
            let t = self
                .threads
                .entry(e.tid)
                .or_insert_with(|| lookup(e.tid, true));
            if pid == 0 {
                if let Some((p, _)) = t {
                    pid = *p
                }
            }
        }
        if pid != 0 && self.processes.len() < 512 {
            self.processes
                .entry(pid)
                .or_insert_with(|| lookup(pid, false).map(|(_, created)| created));
        }
    }
}

#[derive(Default)]
struct Tasks {
    known: Identities,
    owners: HashMap<u32, u32>,
    processes: HashMap<u32, u64>,
    ready: HashMap<u32, u64>,
    running: HashMap<u16, (u32, u64)>,
    last_cpu: HashMap<u32, u16>,
}

fn put(f: &mut Fields, k: &str, v: impl ToString) {
    f.insert(k.into(), v.to_string());
}

impl Tasks {
    fn reset_thread(&mut self, id: u32) {
        self.owners.remove(&id);
        self.last_cpu.remove(&id);
        self.ready.remove(&id);
        self.running.retain(|_, (tid, _)| *tid != id);
    }

    fn label(&mut self, e: &Event, earliest: u64, continuous: bool, f: &mut Fields) {
        let mut pid = e.pid;
        if let Data::Process { created } = e.data {
            put(f, "process_creation_ticks", created);
            if continuous {
                if e.id == 1 {
                    self.processes.insert(pid, created);
                } else {
                    self.processes.remove(&pid);
                }
                let ended = self
                    .owners
                    .iter()
                    .filter_map(|(t, p)| (*p == pid).then_some(*t))
                    .collect::<Vec<_>>();
                for t in ended {
                    self.reset_thread(t);
                }
            }
        }
        if e.tid != 0 {
            put(f, "tid", e.tid);
            if continuous {
                if matches!(e.data, Data::Thread) {
                    self.reset_thread(e.tid);
                    if e.id == 3 {
                        self.owners.insert(e.tid, pid);
                    }
                }
                if let Some(&owner) = self.owners.get(&e.tid) {
                    if pid == 0 {
                        pid = owner
                    }
                }
                if let Some(Some((p, created))) = self.known.threads.get(&e.tid) {
                    if *created <= earliest && (pid == 0 || pid == *p) {
                        pid = *p;
                        put(f, "thread_creation_ticks", created);
                    }
                }
            }
        }
        if pid != 0 {
            put(f, "pid", pid);
            if !matches!(e.data, Data::Process { .. }) && continuous {
                if let Some(created) = self.processes.get(&pid).copied().or_else(|| {
                    self.known
                        .processes
                        .get(&pid)
                        .copied()
                        .flatten()
                        .filter(|n| *n <= earliest)
                }) {
                    put(f, "process_creation_ticks", created);
                }
            }
        }
    }

    fn switch(&mut self, e: &Event, old: u32, clock: Clock, f: &mut Fields) {
        put(f, "old_tid", old);
        if let Some((t, begin)) = self.running.remove(&e.cpu) {
            if t == old && old != 0 {
                if let Some(duration) = clock.micros(e.qpc - begin) {
                    put(f, "derived_old_execution_us", duration);
                }
            }
        }
        if e.tid != 0 {
            self.running.insert(e.cpu, (e.tid, e.qpc));
            if let Some(last) = self.last_cpu.insert(e.tid, e.cpu) {
                put(f, "derived_migrated", last != e.cpu);
            }
            if let Some(ready) = self.ready.remove(&e.tid) {
                if let Some(delay) = clock.micros(e.qpc - ready) {
                    put(f, "derived_ready_delay_us", delay);
                }
            }
        }
    }
}

#[derive(Default)]
struct Analysis {
    tasks: Tasks,
    disk: HashMap<u64, Option<(u64, u16)>>,
    files: HashMap<u64, Option<(u64, &'static str)>>,
    drivers: BTreeMap<u64, (u64, [u8; 48])>,
    durations: BTreeMap<&'static str, Vec<u64>>,
    bytes: BTreeMap<&'static str, u64>,
    summary: Summary,
}

impl Analysis {
    fn latency(&mut self, kind: &'static str, us: u64, f: &mut Fields) {
        self.durations.entry(kind).or_default().push(us);
        put(f, "derived_duration_us", us);
    }

    fn event(&mut self, e: &Event, clock: Clock, continuous: bool, f: &mut Fields) -> &'static str {
        match e.data {
            Data::Process { .. } => {
                if e.id == 1 {
                    "process.start"
                } else {
                    "process.stop"
                }
            }
            Data::Thread => {
                if e.id == 3 {
                    "thread.start"
                } else {
                    "thread.stop"
                }
            }
            Data::Ready => {
                if continuous && e.tid != 0 {
                    self.tasks.ready.entry(e.tid).or_insert(e.qpc);
                }
                "cpu.ready"
            }
            Data::Switch { old } => {
                if continuous {
                    self.tasks.switch(e, old, clock, f)
                } else {
                    put(f, "old_tid", old)
                }
                "cpu.switch"
            }
            Data::DiskStart { key } => {
                if continuous && key != 0 {
                    if self.disk.insert(key, Some((e.qpc, e.id))).is_some() {
                        self.disk.insert(key, None);
                        self.summary.ambiguous_disk_keys += 1;
                    }
                    let peak = self.summary.peak_observed_disk_requests.get_or_insert(0);
                    *peak = (*peak).max(self.disk.len());
                    put(f, "derived_outstanding_keys", self.disk.len());
                }
                if e.id == 12 {
                    "disk.read_init"
                } else {
                    "disk.write_init"
                }
            }
            Data::DiskDone {
                disk, bytes, ticks, ..
            }
            | Data::Disk { disk, bytes, ticks } => {
                if let Data::DiskDone { key, .. } = e.data {
                    if let Some(Some((begin, id))) = self.disk.remove(&key) {
                        if id == e.id + 2 {
                            put(f, "derived_begin_qpc", begin);
                            if let Some(us) = clock.micros(e.qpc - begin) {
                                put(f, "derived_init_to_complete_us", us);
                            }
                        }
                    }
                }
                let k = if e.id == 10 {
                    "disk.read"
                } else {
                    "disk.write"
                };
                put(f, "disk_number", disk);
                put(f, "bytes", bytes);
                put(f, "response_ticks", ticks);
                *self.bytes.entry(k).or_default() += u64::from(bytes);
                if let Some(us) = clock.micros(ticks).filter(|_| ticks <= e.qpc) {
                    self.latency(k, us, f)
                }
                k
            }
            Data::File { key, bytes } => {
                let kind = if e.id == 15 {
                    "file.read"
                } else {
                    "file.write"
                };
                put(f, "requested_bytes", bytes);
                if continuous && key != 0 {
                    let slot = self.files.entry(key);
                    match slot {
                        std::collections::hash_map::Entry::Vacant(v) => {
                            v.insert(Some((e.qpc, kind)));
                        }
                        std::collections::hash_map::Entry::Occupied(mut v) => {
                            v.insert(None);
                            self.summary.ambiguous_file_keys += 1;
                        }
                    }
                    let depth = self.files.len();
                    let peak = self.summary.peak_observed_file_requests.get_or_insert(0);
                    *peak = (*peak).max(depth);
                    put(f, "derived_outstanding_keys", depth);
                }
                kind
            }
            Data::End { key, status } => {
                put(f, "ntstatus", status);
                if let Some(Some((begin, kind))) = self.files.remove(&key) {
                    put(f, "derived_request", kind);
                    put(f, "derived_begin_qpc", begin);
                    if let Some(us) = clock.micros(e.qpc - begin) {
                        self.latency(kind, us, f);
                    }
                }
                "file.end"
            }
            Data::Net { size, send } => {
                let kind = match e.id {
                    10 | 26 => "tcp.send",
                    11 | 27 => "tcp.receive",
                    12 | 28 => "tcp.connect",
                    13 | 29 => "tcp.disconnect",
                    14 | 30 => "tcp.retransmit",
                    15 | 31 => "tcp.accept",
                    16 | 32 => "tcp.reconnect",
                    42 | 58 => "udp.send",
                    _ => "udp.receive",
                };
                if let Some((a, b)) = send {
                    put(f, "startime", a);
                    put(f, "endtime", b);
                }
                put(f, "size", size);
                if matches!(e.id, 10 | 11 | 26 | 27 | 42 | 43 | 58 | 59) {
                    *self.bytes.entry(kind).or_default() += u64::from(size);
                }
                kind
            }
            Data::Interrupt { entry, routine } => {
                let k = match e.id {
                    67 => "isr",
                    66 => "dpc.thread",
                    69 => "dpc.timer",
                    _ => "dpc",
                };
                put(f, "entry_qpc", entry);
                if let Some(us) = e
                    .qpc
                    .checked_sub(entry)
                    .filter(|_| entry > 0)
                    .and_then(|n| clock.micros(n))
                {
                    self.latency(k, us, f)
                }
                if let Some((_, (end, name))) = self.drivers.range(..=routine).next_back() {
                    if routine < *end {
                        if let Ok(s) = std::str::from_utf8(name) {
                            put(f, "derived_driver", s.trim_end_matches('\0'));
                        }
                    }
                }
                k
            }
            Data::Module { base, len, name } => {
                if continuous {
                    self.drivers.remove(&base);
                    if e.id != 2 && name[0] != 0 && base > 0 && len > 0 {
                        if let Some(end) = base.checked_add(len) {
                            self.drivers.insert(base, (end, name));
                        }
                    }
                }
                "image.mapping"
            }
            Data::Pages { free, zero, commit } => {
                put(f, "free_pages", free);
                put(f, "zero_pages", zero);
                put(f, "commit_pages", commit);
                "memory.info"
            }
            Data::Swap => match e.id {
                4 => "memory.swap_out_start",
                5 => "memory.swap_out_end",
                6 => "memory.swap_in_start",
                _ => "memory.swap_in_end",
            },
            Data::Allocation {
                requested,
                duration,
                allocated,
            } => {
                put(f, "requested_bytes", requested);
                put(f, "duration_us", duration);
                if let Some(bytes) = allocated {
                    put(f, "allocated_bytes", bytes);
                }
                if e.id == 10 {
                    "memory.mdl_alloc"
                } else {
                    "memory.contiguous_alloc"
                }
            }
            Data::Free { bytes } => {
                put(f, "released_bytes", bytes);
                if e.id == 14 {
                    "memory.contiguous_free"
                } else {
                    "memory.mdl_free"
                }
            }
            Data::Virtual { bytes } => {
                put(f, "region_bytes", bytes);
                if e.id == 98 {
                    "memory.virtual_alloc"
                } else {
                    "memory.virtual_free"
                }
            }
            Data::Page => match e.id {
                10 => "fault.transition",
                11 => "fault.demand_zero",
                12 => "fault.copy_on_write",
                13 => "fault.guard",
                14 => "fault.hard",
                _ => "fault.access_violation",
            },
            Data::Hard { entry, bytes } => {
                put(f, "entry_qpc", entry);
                put(f, "bytes", bytes);
                if let Some(us) = e
                    .qpc
                    .checked_sub(entry)
                    .filter(|_| entry > 0)
                    .and_then(|v| clock.micros(v))
                {
                    self.latency("paging.read", us, f)
                }
                "paging.read"
            }
        }
    }

    fn finish(mut self) -> Summary {
        self.summary.unmatched_disk_starts = self.disk.len();
        self.summary.unmatched_file_starts = self.files.len();
        let s = &mut self.summary;
        let seconds = s.active_us as f64 / 1e6;
        if !s.loss.incomplete() && s.loss.rotated == 0 && !s.limit_reached && seconds > 0.0 {
            for (&k, &n) in &s.counts {
                s.derived_per_second.insert(k, f64::from(n) / seconds);
            }
            for (k, n) in self.bytes {
                s.derived_bytes_per_second.insert(k, n as f64 / seconds);
            }
        }
        for (k, mut v) in self.durations {
            v.sort_unstable();
            let n = v.len();
            let rank = |p: usize| v[(p * n).div_ceil(100) - 1];
            s.derived_latency_us.insert(
                k,
                Distribution {
                    n,
                    p50: rank(50),
                    p95: rank(95),
                    p99: rank(99),
                    max: v[n - 1],
                },
            );
        }
        self.summary
    }
}

#[cfg(any(windows, test))]
pub(crate) fn build(
    mut ring: Ring,
    clock: Clock,
    start: Stamp,
    active: u64,
    end: u64,
    known: Identities,
) -> Result<Capture, Fault> {
    validate_stamp(&start)?;
    let active_us = clock
        .micros(end.checked_sub(active).ok_or(Fault::Invalid)?)
        .ok_or(Fault::Invalid)?;
    if clock.qpc > active || active_us > 60_000_000 {
        return Err(Fault::Invalid);
    }
    let mut state = Analysis::default();
    state.tasks.known = known;
    state.summary.active_us = active_us;
    state.summary.limit_reached = ring.full();
    state.summary.triggered = ring.after.is_some();
    state.summary.loss = ring.loss;
    let mut rows = VecDeque::with_capacity(ring.data.len() + 1);
    ring.data.make_contiguous().sort_by_key(|e| e.qpc);
    let continuous = !ring.loss.incomplete();
    if !continuous || ring.loss.rotated != 0 {
        let mut fields = Fields::new();
        put(&mut fields, "kind", "trace.gap");
        put(&mut fields, "scope", "capture");
        for (k, n) in [
            ("events_lost", ring.loss.events),
            ("buffers_lost", ring.loss.realtime_buffers),
            ("log_buffers_lost", ring.loss.log_buffers),
            ("dropped", ring.loss.dropped),
            ("rejected", ring.loss.rejected),
            ("rotated", ring.loss.rotated),
        ] {
            put(&mut fields, k, n);
        }
        put(&mut fields, "clock_step", ring.loss.clock_step);
        rows.push_back(Row {
            mono_us: start.mono_us,
            fields,
            gap: true,
        });
    }
    for e in ring.data {
        if e.qpc < active && matches!(e.data, Data::Module { .. }) {
            state.event(&e, clock, continuous, &mut Fields::new());
        }
        if e.qpc < active || e.qpc > end {
            continue;
        }
        let delta = clock.offset(e.qpc).ok_or(Fault::Invalid)?;
        let mono_us = start
            .mono_us
            .checked_add(delta)
            .filter(|v| *v <= MAX_SAFE_INTEGER)
            .ok_or(Fault::Invalid)?;
        let earliest = start
            .utc_us
            .saturating_add(delta)
            .saturating_sub(clock.uncertainty_us + 10_000)
            .saturating_add(11_644_473_600_000_000)
            .saturating_mul(10);
        let mut fields = Fields::new();
        put(&mut fields, "guid", format!("{:032x}", e.source.guid()));
        put(
            &mut fields,
            "event_id",
            if e.source.classic() { 0 } else { e.id },
        );
        put(&mut fields, "opcode", e.opcode);
        put(&mut fields, "version", e.version);
        put(&mut fields, "processor", e.cpu);
        put(&mut fields, "qpc", e.qpc);
        put(&mut fields, "qpc_hz", clock.hz);
        put(&mut fields, "alignment_us", clock.uncertainty_us);
        if !continuous {
            put(&mut fields, "partial", true);
        }
        state.tasks.label(&e, earliest, continuous, &mut fields);
        if fields.contains_key("process_creation_ticks") {
            state.summary.task_anchored += 1;
        }
        let kind = state.event(&e, clock, continuous, &mut fields);
        put(&mut fields, "kind", kind);
        *state.summary.counts.entry(kind).or_default() += 1;
        state.summary.retained += 1;
        rows.push_back(Row {
            mono_us,
            fields,
            gap: rows.is_empty(),
        });
    }
    Ok(Capture {
        start,
        rows,
        summary: state.finish(),
    })
}

/// One frame and one nearby system event. Same-task attribution requires
/// matching creation FILETIMEs, even when the numeric IDs are identical.
#[derive(Debug, Serialize)]
pub struct Coincidence {
    pub delta_us: i64,
    pub gpu_busy_ms: Option<f64>,
    pub same_process: Option<bool>,
    pub frame_sequence: u64,
    pub event_sequence: u64,
}

/// Join only on the native counter. PresentMon CSV arrival can be delayed.
/// A positive offset means the system event followed CPUStartQPC.
pub fn correlate(
    frame_catalog: &Catalog,
    frame: &Batch,
    event: &Batch,
    radius_us: u64,
) -> Result<Option<Coincidence>, Fault> {
    if frame.provider != "graphics.presentmon"
        || event.provider != NAME
        || frame.provider != frame_catalog.provider
        || frame.provider_version != frame_catalog.provider_version
        || frame.generation != frame_catalog.generation
        || frame.stamp.boot != event.stamp.boot
        || frame.stamp.run != event.stamp.run
    {
        return Err(Fault::Incompatible);
    }
    validate_stamp(&frame.stamp)?;
    validate_stamp(&event.stamp)?;
    if radius_us > 1_000_000 || frame.samples.len() > MAX_SERIES {
        return Err(Fault::Invalid);
    }
    let good = |s: &&Sample| s.quality == Quality::Good;
    let sample = frame
        .samples
        .iter()
        .filter(good)
        .find(|s| s.id == "CPUStartQPC")
        .ok_or(Fault::Unavailable)?;
    let Some(Value::Enumeration(q)) = &sample.value else {
        return Err(Fault::Invalid);
    };
    let frame_qpc = q
        .parse::<u64>()
        .ok()
        .filter(|t| *t > 0)
        .ok_or(Fault::Invalid)?;
    let [row] = event.samples.as_slice() else {
        return Err(Fault::Invalid);
    };
    if row.id != EVENT || row.quality != Quality::Good {
        return Err(Fault::Unavailable);
    }
    let Some(Value::Event(fields)) = &row.value else {
        return Err(Fault::Invalid);
    };
    if fields.contains_key("partial") || fields.get("kind").is_none_or(|k| k == "trace.gap") {
        return Ok(None);
    }
    let number = |key: &str| fields.get(key)?.parse::<u64>().ok();
    let hz = number("qpc_hz").filter(|n| *n > 0).ok_or(Fault::Invalid)?;
    let diff = i128::from(number("qpc").ok_or(Fault::Invalid)?) - i128::from(frame_qpc);
    if diff.unsigned_abs() * 1_000_000 > u128::from(radius_us) * u128::from(hz) {
        return Ok(None);
    }
    let gpu_busy_ms = frame
        .samples
        .iter()
        .filter(good)
        .find_map(|s| match (&*s.id, &s.value) {
            ("MsGPUBusy" | "GPUBusy", Some(Value::Gauge(n))) if n.is_finite() && *n >= 0.0 => {
                Some(*n)
            }
            _ => None,
        });
    let device = frame_catalog
        .metrics
        .iter()
        .find(|d| d.id == sample.id)
        .ok_or(Fault::Incompatible)?;
    let anchor = &frame_catalog
        .devices
        .iter()
        .find(|d| d.local_id == device.device)
        .ok_or(Fault::Incompatible)?
        .anchor;
    let Anchor::Task {
        boot,
        id,
        creation_ticks,
    } = anchor
    else {
        return Err(Fault::Incompatible);
    };
    if boot != &frame.stamp.boot || creation_ticks.parse::<u64>().unwrap_or(0) == 0 {
        return Err(Fault::Incompatible);
    }
    let same_process = number("pid")
        .zip(fields.get("process_creation_ticks"))
        .map(|(pid, c)| pid == u64::from(*id) && c == creation_ticks);
    Ok(Some(Coincidence {
        delta_us: (diff * 1_000_000 / i128::from(hz)) as i64,
        gpu_busy_ms,
        same_process,
        frame_sequence: frame.sequence,
        event_sequence: event.sequence,
    }))
}
