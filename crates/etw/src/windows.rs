//! The controller never accepts a logger name, handle, provider or mask from a caller.
//! A single real-time consumer owns the callback context until ProcessTrace returns.
mod access;
pub(crate) mod elevated;
pub(crate) use access::inspect;
mod faults;
mod lease;
use super::*;
use std::{
    mem::size_of,
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
    time::{Duration, Instant},
};
use windows_sys::{
    core::GUID,
    Win32::{
        Foundation::*,
        Security::*,
        System::{
            Com::CoCreateGuid,
            Diagnostics::Etw::*,
            Performance::{QueryPerformanceCounter, QueryPerformanceFrequency},
            SystemInformation::GetSystemTimePreciseAsFileTime,
            Threading::*,
        },
    },
};

const NAME: &str = EXCLUSIVE;
fn name() -> Vec<u16> {
    NAME.encode_utf16().chain([0]).collect()
}
fn number(g: GUID) -> u128 {
    (u128::from(g.data1) << 96)
        | (u128::from(g.data2) << 80)
        | (u128::from(g.data3) << 64)
        | u128::from(u64::from_be_bytes(g.data4))
}
fn check(code: u32) -> Result<(), Fault> {
    match code {
        ERROR_SUCCESS => Ok(()),
        ERROR_ACCESS_DENIED | ERROR_PRIVILEGE_NOT_HELD => Err(Fault::Denied),
        ERROR_ALREADY_EXISTS | ERROR_BUSY => Err(Fault::Conflict),
        ERROR_NOT_SUPPORTED | ERROR_CALL_NOT_IMPLEMENTED => Err(Fault::Unsupported),
        ERROR_NOT_FOUND | ERROR_WMI_GUID_NOT_FOUND => Err(Fault::Unavailable),
        ERROR_WMI_INSTANCE_NOT_FOUND | ERROR_INVALID_HANDLE => Err(Fault::Disconnected),
        ERROR_NO_SYSTEM_RESOURCES | ERROR_NOT_ENOUGH_MEMORY => Err(Fault::Exhausted),
        ERROR_CANCELLED => Err(Fault::Cancelled),
        ERROR_TIMEOUT => Err(Fault::Timeout),
        _ => Err(Fault::Failed),
    }
}

fn providers() -> Result<Vec<u128>, Fault> {
    // TDH's list can grow between calls. Bound the retry and allocation.
    let mut bytes = 0;
    unsafe {
        if TdhEnumerateProviders(null_mut(), &mut bytes) != ERROR_INSUFFICIENT_BUFFER {
            return Err(Fault::Unavailable);
        }
        for _ in 0..2 {
            if !(8..=2_097_152).contains(&bytes) {
                return Err(Fault::Exhausted);
            }
            let mut storage = vec![0u64; bytes.div_ceil(8) as usize];
            let ptr = storage.as_mut_ptr().cast::<PROVIDER_ENUMERATION_INFO>();
            let code = TdhEnumerateProviders(ptr, &mut bytes);
            if code == ERROR_INSUFFICIENT_BUFFER {
                continue;
            }
            check(code)?;
            let count = storage[0] as u32 as usize;
            if count > (storage.len() * 8 - 8) / size_of::<TRACE_PROVIDER_INFO>() {
                return Err(Fault::Failed);
            }
            let entries = std::slice::from_raw_parts(
                storage.as_ptr().add(1).cast::<TRACE_PROVIDER_INFO>(),
                count,
            );
            return Ok(entries.iter().map(|p| number(p.ProviderGuid)).collect());
        }
    }
    Err(Fault::Unavailable)
}

fn member(group: WELL_KNOWN_SID_TYPE) -> Option<bool> {
    let mut sid = [0u32; 20];
    let mut size = 80;
    let mut yes = 0;
    unsafe {
        if CreateWellKnownSid(group, null_mut(), sid.as_mut_ptr().cast(), &mut size) == 0
            || CheckTokenMembership(null_mut(), sid.as_ptr().cast_mut().cast(), &mut yes) == 0
        {
            return None;
        }
    }
    Some(yes != 0)
}

pub(crate) fn discovery(profile: Profile) -> Discovery {
    let list = providers();
    let mut d = Discovery {
        admin: member(WinBuiltinAdministratorsSid),
        performance_log_user: member(WinBuiltinPerfLoggingUsersSid),
        ..Default::default()
    };
    for &src in profile.sources() {
        let state = match &list {
            _ if src.classic() => Capability::Available, // built-in system logger flags, access probed on start
            Ok(ids) if ids.contains(&src.guid()) => Capability::Available,
            Ok(_) => Capability::Unavailable,
            Err(e) => capability(*e),
        };
        d.sources.insert(format!("{:032x}", src.guid()), state);
    }
    d
}

fn qpc() -> Result<u64, Fault> {
    let mut n = 0;
    if unsafe { QueryPerformanceCounter(&mut n) } == 0 || n <= 0 {
        return Err(Fault::Failed);
    }
    Ok(n as u64)
}
fn ticks(t: FILETIME) -> u64 {
    (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)
}
fn utc() -> u64 {
    let mut t = FILETIME::default();
    unsafe { GetSystemTimePreciseAsFileTime(&mut t) };
    ticks(t) / 10 - 11_644_473_600_000_000
}

fn task(id: u32, thread: bool) -> Option<(u32, u64)> {
    if id == 0 {
        return None;
    }
    let [mut created, mut exit, mut kernel, mut user] = [FILETIME::default(); 4];
    unsafe {
        let h = if thread {
            OpenThread(THREAD_QUERY_LIMITED_INFORMATION, 0, id)
        } else {
            OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id)
        };
        if h.is_null() {
            return None;
        }
        let pid = if thread { GetProcessIdOfThread(h) } else { id };
        let ok = if thread {
            GetThreadTimes(h, &mut created, &mut exit, &mut kernel, &mut user)
        } else {
            GetProcessTimes(h, &mut created, &mut exit, &mut kernel, &mut user)
        };
        CloseHandle(h);
        (ok != 0 && pid != 0 && ticks(created) > 0 && ticks(exit) == 0)
            .then_some((pid, ticks(created)))
    }
}

const REGION: usize = 1025;

#[repr(C)]
struct Properties {
    prop: EVENT_TRACE_PROPERTIES,
    strings: [u16; REGION * 2],
}
impl Properties {
    fn new() -> Self {
        let mut slot = Self::inventory();
        slot.prop.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
        slot.prop.LogFileNameOffset = 0;
        slot
    }

    // QueryAllTracesW takes a different input contract from StartTraceW.
    fn inventory() -> Self {
        let mut prop = EVENT_TRACE_PROPERTIES::default();
        prop.Wnode.BufferSize = size_of::<Self>() as u32;
        prop.LoggerNameOffset = size_of::<EVENT_TRACE_PROPERTIES>() as u32;
        prop.LogFileNameOffset = prop.LoggerNameOffset + 2 * REGION as u32;
        Self {
            prop,
            strings: [0; REGION * 2],
        }
    }

    fn logger(&self) -> Result<String, Fault> {
        let start = size_of::<EVENT_TRACE_PROPERTIES>();
        let end = self.prop.Wnode.BufferSize as usize;
        let file = self.prop.LogFileNameOffset as usize;
        if self.prop.LoggerNameOffset as usize != start
            || end <= start
            || end > size_of::<Self>()
            || (file != 0
                && (file <= start
                    || file > start + REGION * 2
                    || !file.is_multiple_of(2)
                    || file > end - 2))
        {
            return Err(Fault::Invalid);
        }
        let bound = if file == 0 { end } else { file };
        let region = &self.strings[..((bound - start) / 2).min(REGION)];
        let n = region.iter().position(|&c| c == 0).ok_or(Fault::Invalid)?;
        let name = String::from_utf16(&region[..n]).map_err(|_| Fault::Invalid)?;
        if name.trim().is_empty() || name.chars().any(|c| c < ' ') {
            return Err(Fault::Invalid);
        }
        Ok(name.trim().to_lowercase())
    }
}

fn inventory_names(slots: &[Properties]) -> Result<(), Fault> {
    if slots.is_empty() {
        return Err(Fault::Invalid);
    }
    let mut names = std::collections::BTreeSet::new();
    for slot in slots {
        let key = slot.logger()?;
        if key.starts_with("af-")
            || key.starts_with(&NAME.to_ascii_lowercase())
            || key.contains("presentmon")
        {
            return Err(Fault::Conflict);
        }
        if !names.insert(key) {
            return Err(Fault::Invalid);
        }
    }
    Ok(())
}

// Only called at idle boundaries. No raw logger or file names leave this check.
pub(crate) fn check_conflicts() -> Result<(), Fault> {
    let mut slots: Vec<_> = (0..64).map(|_| Properties::inventory()).collect();
    let mut ptrs: Vec<_> = slots
        .iter_mut()
        .map(|p| std::ptr::from_mut(p).cast::<EVENT_TRACE_PROPERTIES>())
        .collect();
    let mut count = 0;
    let code = unsafe { QueryAllTracesW(ptrs.as_mut_ptr(), ptrs.len() as u32, &mut count) };
    if code == ERROR_MORE_DATA || count as usize > slots.len() {
        return Err(Fault::Exhausted);
    }
    check(code)?;
    let rows = &slots[..count as usize];
    for (slot, &pointer) in rows.iter().zip(&ptrs) {
        if !std::ptr::eq(&slot.prop, pointer) {
            return Err(Fault::Invalid);
        }
    }
    inventory_names(rows)
}

// Keep the first failure even if Drop succeeds on a later cleanup attempt.
fn status(codes: &mut Codes, operation: &str, code: u32) -> Result<(), Fault> {
    let saved = codes.entry(operation.into()).or_default();
    if *saved == ERROR_SUCCESS {
        *saved = code;
    }
    check(code)
}

fn system_flags(profile: Profile, aggregate: bool) -> u32 {
    let mut flags = EVENT_TRACE_FLAG_NO_SYSCONFIG;
    for source in profile.sources() {
        flags |= match source {
            Source::DiskIo => EVENT_TRACE_FLAG_DISK_IO | EVENT_TRACE_FLAG_DISK_IO_INIT,
            Source::Thread => EVENT_TRACE_FLAG_CSWITCH | EVENT_TRACE_FLAG_DISPATCHER,
            Source::Perf => EVENT_TRACE_FLAG_INTERRUPT | EVENT_TRACE_FLAG_DPC,
            Source::Fault => {
                let faults =
                    EVENT_TRACE_FLAG_MEMORY_PAGE_FAULTS | EVENT_TRACE_FLAG_MEMORY_HARD_FAULTS;
                if aggregate {
                    faults
                } else {
                    faults | EVENT_TRACE_FLAG_VIRTUAL_ALLOC
                }
            }
            Source::Image if !aggregate => EVENT_TRACE_FLAG_IMAGE_LOAD,
            _ => 0,
        };
    }
    flags
}

struct Owned<'a> {
    codes: &'a mut Codes,
    handle: CONTROLTRACE_HANDLE,
    guid: u128,
    active: bool,
}

impl<'a> Owned<'a> {
    fn start(
        c: Config,
        lease: Option<&lease::Lease>,
        codes: &'a mut Codes,
        aggregate: bool,
    ) -> Result<Self, Fault> {
        let mut props = Properties::new();
        let p = &mut props.prop;
        if let Some(l) = lease {
            p.Wnode.Guid = l.guid;
        } else if unsafe { CoCreateGuid(&mut p.Wnode.Guid) } < 0 {
            return Err(Fault::Failed);
        }
        let guid = number(p.Wnode.Guid);
        p.Wnode.ClientContext = 1; // QPC
        p.BufferSize = c.buffer_kib;
        p.MinimumBuffers = 4;
        p.MaximumBuffers = c.buffers;
        p.FlushTimer = 1;
        p.LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
        if c.profile.system() {
            p.LogFileMode |= EVENT_TRACE_SYSTEM_LOGGER_MODE;
            p.EnableFlags = system_flags(c.profile, aggregate);
        }
        let mut handle = CONTROLTRACE_HANDLE::default();
        status(codes, "StartTraceW", unsafe {
            StartTraceW(
                &mut handle,
                name().as_ptr(),
                std::ptr::addr_of_mut!(props).cast(),
            )
        })?;
        let mut owned = Self {
            codes,
            handle,
            guid,
            active: true,
        };
        let actual = owned.query()?;
        if actual.MaximumBuffers.saturating_mul(actual.BufferSize) > 8192 {
            return Err(Fault::Exhausted);
        }
        Ok(owned)
    }
    fn query(&mut self) -> Result<EVENT_TRACE_PROPERTIES, Fault> {
        let mut props = Properties::new();
        status(self.codes, "ControlTraceW.query", unsafe {
            ControlTraceW(
                self.handle,
                null(),
                std::ptr::addr_of_mut!(props).cast(),
                EVENT_TRACE_CONTROL_QUERY,
            )
        })?;
        if number(props.prop.Wnode.Guid) != self.guid {
            return Err(Fault::Conflict);
        }
        Ok(props.prop)
    }
    fn enable(&mut self, source: Source, aggregate: bool) -> Result<(), Fault> {
        self.query()?;
        let (mask, ids) = aggregate::filter(source, aggregate);
        // EVENT_FILTER_EVENT_ID followed by the exact number of USHORTs.
        let mut filter = [0u16; 34];
        filter[0] = 1;
        filter[1] = ids.len() as u16;
        filter[2..2 + ids.len()].copy_from_slice(ids);
        let mut descriptor = EVENT_FILTER_DESCRIPTOR {
            Ptr: filter.as_ptr() as u64,
            Size: 4 + ids.len() as u32 * 2,
            Type: EVENT_FILTER_TYPE_EVENT_ID,
        };
        let params = ENABLE_TRACE_PARAMETERS {
            Version: ENABLE_TRACE_PARAMETERS_VERSION_2,
            EnableFilterDesc: &mut descriptor,
            FilterDescCount: 1,
            EnableProperty: EVENT_ENABLE_PROPERTY_EXCLUDE_INPRIVATE,
            ..Default::default()
        };
        status(self.codes, &format!("EnableTraceEx2.{source:?}"), unsafe {
            EnableTraceEx2(
                self.handle,
                &GUID::from_u128(source.guid()),
                EVENT_CONTROL_CODE_ENABLE_PROVIDER,
                4,
                mask,
                0,
                250,
                &params,
            )
        })
    }
    fn early_flush(
        &mut self,
        cancel: &Cancellation,
        deadline: Instant,
        since: Instant,
    ) -> Result<(), Fault> {
        self.query()?;
        cancel.check()?;
        if Instant::now() >= deadline {
            return Err(Fault::Timeout);
        }
        let mut props = Properties::new();
        self.codes.insert(
            "aggregate.flush_at_us".into(),
            since.elapsed().as_micros() as u32,
        );
        status(self.codes, "ControlTraceW.flush", unsafe {
            ControlTraceW(
                self.handle,
                null(),
                std::ptr::addr_of_mut!(props).cast(),
                EVENT_TRACE_CONTROL_FLUSH,
            )
        })?;
        cancel.check()?;
        if Instant::now() >= deadline {
            return Err(Fault::Timeout);
        }
        Ok(())
    }
    fn stop(&mut self) -> Result<EVENT_TRACE_PROPERTIES, Fault> {
        self.query()?;
        let mut props = Properties::new();
        status(self.codes, "ControlTraceW.stop", unsafe {
            ControlTraceW(
                self.handle,
                null(),
                std::ptr::addr_of_mut!(props).cast(),
                EVENT_TRACE_CONTROL_STOP,
            )
        })?;
        self.active = false;
        Ok(props.prop)
    }
}
impl Drop for Owned<'_> {
    fn drop(&mut self) {
        if self.active {
            let _ = self.stop();
        }
    }
}

struct Consumer {
    traffic: Option<faults::Traffic>,
    aggregate: Option<(Arc<aggregate::Interval>, aggregate::Counts)>,
    ring: Ring,
    clock: Clock,
    full: Arc<AtomicBool>,
}

impl Consumer {
    fn consume(&mut self, r: &EVENT_RECORD) {
        let h = &r.EventHeader;
        let d = h.EventDescriptor;
        let ring = &mut self.ring;
        if let (Some(t), Some((span, _))) = (&mut self.traffic, &self.aggregate) {
            t.arrival(span);
        }
        let Some(&source) = ring
            .config
            .profile
            .sources()
            .iter()
            .find(|s| s.guid() == number(h.ProviderId))
        else {
            if let Some(t) = &mut self.traffic {
                t.other_source = t.other_source.saturating_add(1);
            }
            return;
        };
        let id = if source.classic() {
            u16::from(d.Opcode)
        } else {
            d.Id
        };
        let reduced = self.aggregate.as_ref().is_some_and(|(_, c)| !c.full_faults);
        if !aggregate::filter(source, reduced).1.contains(&id) {
            if let Some(t) = &mut self.traffic {
                t.excluded(source, id, d.Version);
            }
            return;
        }
        if ring.full() {
            ring.loss.dropped = ring.loss.dropped.saturating_add(1);
            return;
        }
        if r.UserData.is_null() || h.TimeStamp <= 0 || (h.TimeStamp as u64) < self.clock.qpc {
            ring.loss.rejected += 1;
            return;
        }
        let cpu = unsafe {
            if u32::from(h.Flags) & EVENT_HEADER_FLAG_PROCESSOR_INDEX != 0 {
                r.BufferContext.Anonymous.ProcessorIndex
            } else {
                u16::from(r.BufferContext.Anonymous.Anonymous.ProcessorNumber)
            }
        };
        let header = decode::Header {
            source,
            id,
            version: d.Version,
            opcode: d.Opcode,
            cpu,
            qpc: h.TimeStamp as u64,
            pid: h.ProcessId,
            tid: h.ThreadId,
            width: if u32::from(h.Flags) & EVENT_HEADER_FLAG_32_BIT_HEADER != 0 {
                4
            } else {
                8
            },
        };
        // ETW owns this slice only for the duration of the callback.
        let bytes = unsafe {
            std::slice::from_raw_parts(r.UserData.cast::<u8>(), usize::from(r.UserDataLength))
        };
        if let Some((span, counts)) = &mut self.aggregate {
            counts.record(header, bytes, ring, span);
            if counts.target {
                self.full.store(true, Ordering::Release);
            }
        } else if let Some(e) = header.decode(bytes) {
            ring.push(e, self.clock)
        } else {
            ring.loss.rejected += 1
        }
    }
}

unsafe extern "system" fn callback(record: *mut EVENT_RECORD) {
    let Some(r) = record.as_ref() else { return };
    let Some(ctx) = r.UserContext.cast::<Consumer>().as_mut() else {
        return;
    };
    // ProcessTrace invokes callbacks synchronously on this one reader thread.
    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ctx.consume(r))).is_err() {
        ctx.ring.loss.rejected = ctx.ring.loss.rejected.saturating_add(1);
        ctx.full.store(true, Ordering::Release);
    }
    ctx.ring.seen = ctx.ring.seen.saturating_add(1);
    if ctx.ring.full() {
        ctx.full.store(true, Ordering::Release)
    }
}

pub(crate) fn guarded_record(
    c: Config,
    cancel: &Cancellation,
    host: &dyn Fn() -> Stamp,
    codes: &mut Codes,
    signal: Option<ReadySignal>,
    proof: Option<&mut diagnostic::FullFaults>,
) -> Result<timeline::Capture, Fault> {
    c.validate()?;
    cancel.check()?;
    access::require_process_identity()?;
    let mut lease = lease::Lease::start(c.duration_ms)?;
    let result = record_with_lease(c, cancel, host, codes, Some(&mut lease), signal, proof);
    let cleanup = lease.finish();
    codes.insert("watchdog.confirmed".into(), u32::from(cleanup.is_ok()));
    cleanup?;
    result
}

#[cfg(test)]
fn record(
    c: Config,
    cancel: &Cancellation,
    host: &dyn Fn() -> Stamp,
    codes: &mut Codes,
) -> Result<timeline::Capture, Fault> {
    record_with_lease(c, cancel, host, codes, None, None, None)
}

pub(crate) fn monitor(ms: u32) -> Result<(), Fault> {
    lease::monitor(ms)
}

// Reserve four polling steps in the short window for scheduling latency.
// A late wake still counts as measured time. Never spin or change OS timers.
fn next_wait(left: Duration, short: bool) -> Option<Duration> {
    let reserve = Duration::from_millis(if short { 20 } else { 2 });
    (left > reserve).then(|| Duration::from_millis(5).min(left - reserve))
}

fn record_with_lease(
    c: Config,
    cancel: &Cancellation,
    host: &dyn Fn() -> Stamp,
    codes: &mut Codes,
    mut lease: Option<&mut lease::Lease>,
    signal: Option<ReadySignal>,
    mut proof: Option<&mut diagnostic::FullFaults>,
) -> Result<timeline::Capture, Fault> {
    c.validate()?;
    cancel.check()?;
    check_conflicts()?;
    let cpus = unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) };
    if cpus == 0 || cpus.saturating_mul(2) > c.buffers {
        return Err(Fault::Exhausted);
    }
    let mut hz = 0;
    if unsafe { QueryPerformanceFrequency(&mut hz) } == 0 || hz <= 0 {
        return Err(Fault::Unavailable);
    }
    let t0 = qpc()?;
    let stamp = host();
    let wall = utc();
    let t1 = qpc()?;
    let mut clock = Clock {
        qpc: t0.midpoint(t1),
        hz: hz as u64,
        uncertainty_us: 0,
    };
    clock.uncertainty_us = clock.micros(t1 - t0).ok_or(Fault::Invalid)? + 1;
    if stamp.utc_us.abs_diff(wall) > 5000 || clock.uncertainty_us > 10_000 {
        return Err(Fault::Invalid);
    }
    validate_stamp(&stamp)?;
    let full = Arc::new(AtomicBool::new(false));
    let saturation = full.clone();
    let (send, recv) = mpsc::sync_channel(1);
    let started = Instant::now();
    let outer = started + Duration::from_millis(c.duration_ms.into());
    let mut deadline = outer;
    cancel.check()?;
    if let Some(worker) = lease.as_deref_mut() {
        worker.check_start()?;
    }
    // Only the internal elevated worker supplies a ready signal. Ordinary
    // Sentinel subscriptions, rolling capture and CLI replay stay unchanged.
    let aggregate = signal.is_some() && aggregate::enabled(c.profile);
    let short = aggregate && c.profile == Profile::Faults;
    let expanded = proof.is_some();
    if expanded && (!short || lease.is_none()) {
        return Err(Fault::Denied);
    }
    let setup_tick = if short { Some(qpc()?) } else { None };
    let interval = aggregate.then(|| Arc::new(aggregate::Interval::default()));
    let reader_interval = interval.clone();
    let mut owned = Owned::start(c, lease.as_deref(), codes, aggregate)?;
    // The controller keeps the consumer handle. Even on a failed stop we
    // close our own handle. Only the reader ever touches the event buffer.
    let reader = thread::Builder::new()
        .name("T5 ETW reader".into())
        .spawn(move || {
            let mut ctx = Consumer {
                traffic: short.then(faults::Traffic::default),
                aggregate: reader_interval
                    .map(|span| (span, aggregate::Counts::for_scope(expanded))),
                clock,
                ring: Ring::new(c),
                full: saturation,
            };
            let mut logger = name();
            let mut input = EVENT_TRACE_LOGFILEW {
                LoggerName: logger.as_mut_ptr(),
                Context: std::ptr::addr_of_mut!(ctx).cast(),
                ..Default::default()
            };
            input.Anonymous1.ProcessTraceMode = PROCESS_TRACE_MODE_REAL_TIME
                | PROCESS_TRACE_MODE_EVENT_RECORD
                | PROCESS_TRACE_MODE_RAW_TIMESTAMP;
            input.Anonymous2.EventRecordCallback = Some(callback);
            let handle = unsafe { OpenTraceW(&mut input) };
            if handle.Value == u64::MAX {
                let code = unsafe { GetLastError() };
                let _ = send.send(Err(code));
                return Err(Fault::Failed);
            }
            if send.send(Ok(handle)).is_err() {
                unsafe { CloseTrace(handle) };
                return Err(Fault::Cancelled);
            }
            let processed = unsafe { ProcessTrace(&handle, 1, null(), null()) };
            Ok((ctx.ring, processed, ctx.aggregate, ctx.traffic))
        })
        .map_err(|_| Fault::Exhausted)?;
    let opened = recv
        .recv_timeout(Duration::from_secs(1))
        .map_err(|_| Fault::Timeout)?;
    status(
        owned.codes,
        "OpenTraceW",
        opened.err().unwrap_or(ERROR_SUCCESS),
    )?;
    let handle = opened.map_err(|_| Fault::Failed)?;
    let mut activation = None;
    let mut setup = (|| {
        for &s in c.profile.sources().iter().filter(|s| !s.classic()) {
            cancel.check()?;
            if Instant::now() >= deadline {
                return Err(Fault::Timeout);
            }
            owned.enable(s, aggregate)?;
        }
        cancel.check()?;
        if let Some(notify) = signal {
            if short {
                let span = interval.as_ref().ok_or(Fault::Invalid)?;
                let watchdog = lease.as_deref_mut().ok_or(Fault::Dependency)?;
                if let Some(control) = proof.as_deref_mut() {
                    faults::switch(&mut owned, control, faults::Phase::Enter, || {
                        watchdog.alive()?;
                        faults::admit(
                            cancel,
                            reader.is_finished(),
                            full.load(Ordering::Acquire),
                            Instant::now(),
                            outer,
                        )
                        .map(|_| ())
                    })?;
                }
                watchdog.alive()?;
                let begin = qpc()?;
                let now = Instant::now();
                deadline = faults::admit(
                    cancel,
                    reader.is_finished(),
                    full.load(Ordering::Acquire),
                    now,
                    outer,
                )?;
                // The interval includes the notification itself. The controller
                // must never see "active" before the event timestamp gate opens.
                activation = Some((begin, now));
                span.begin.store(begin, Ordering::Release);
            }
            notify()?;
        }
        Ok(())
    })();
    // Errors after StartTrace must still reach the common owned stop and drain.
    let (active, since) = if short {
        match activation {
            Some((begin, now)) => (Ok(begin), now),
            None => (Err(Fault::Invalid), started),
        }
    } else {
        let active = qpc();
        let since = Instant::now();
        if let (Some(span), Ok(t)) = (&interval, active) {
            span.begin.store(t, Ordering::Release);
        }
        (active, since)
    };
    let mut flushed = false;
    while setup.is_ok()
        && active.is_ok()
        && Instant::now() < deadline
        && cancel.check().is_ok()
        && !full.load(Ordering::Acquire)
        && !reader.is_finished()
    {
        if let Some(worker) = lease.as_deref_mut() {
            if let Err(fault) = worker.alive() {
                setup = Err(fault);
                break;
            }
        }
        if expanded {
            if let Err(e) = faults::verify_active(&mut owned) {
                setup = Err(e);
                break;
            }
        }
        if aggregate
            && !short
            && !flushed
            && since.elapsed() >= Duration::from_millis(250)
            && !full.load(Ordering::Acquire)
        {
            flushed = true;
            if let Err(e) = owned.early_flush(cancel, deadline, since) {
                setup = Err(e);
                break;
            }
        }
        let left = deadline.saturating_duration_since(Instant::now());
        let Some(wait) = next_wait(left, short) else {
            break;
        };
        thread::sleep(wait);
    }
    let ended = qpc();
    let end_at = Instant::now();
    let early_target = full.load(Ordering::Acquire) && end_at < deadline;
    if let (Some(span), Ok(t)) = (&interval, ended) {
        span.end.store(t, Ordering::Release);
    }
    let early = reader.is_finished();
    // Only a healthy interval can request the closing update. Never short
    // circuit the owned stop, reader drain or CloseTrace on an update error.
    // An incomplete control proof vetoes success while preserving counts.
    if let Some(control) = proof {
        if setup.is_ok() && activation.is_some() && ended.is_ok() && !early {
            let result = faults::switch(&mut owned, control, faults::Phase::Leave, || {
                cancel.check()?;
                if reader.is_finished() {
                    return Err(Fault::Disconnected);
                }
                if Instant::now() >= outer {
                    return Err(Fault::Timeout);
                }
                lease.as_deref_mut().ok_or(Fault::Dependency)?.alive()
            });
            control.leave_fault = result.err();
        }
    }
    let early = early || reader.is_finished();
    let stopped = owned.stop();
    let stop_at = Instant::now();
    // Normal stop flushes partial buffers. CloseTrace before that drain
    // would silently discard precisely the events at the end of the window.
    let drain = stop_at + Duration::from_secs(2);
    while stopped.is_ok() && !reader.is_finished() && Instant::now() < drain {
        thread::sleep(Duration::from_millis(2));
    }
    let timed_out = !reader.is_finished();
    if short {
        let drained = Instant::now();
        owned.codes.extend([
            ("faults.stop_us".into(), faults::micros(stop_at - end_at)),
            ("faults.drain_us".into(), faults::micros(drained - stop_at)),
        ]);
        if activation.is_some() {
            owned
                .codes
                .insert("faults.outer_expired".into(), u32::from(end_at > outer));
        }
    }
    let closed = unsafe { CloseTrace(handle) };
    let closed = status(owned.codes, "CloseTrace", closed);
    let stats = stopped?;
    if timed_out {
        return Err(Fault::Timeout);
    }
    let (mut ring, processed, counts, traffic) = reader.join().map_err(|_| Fault::Failed)??;
    if let Some(t) = traffic {
        t.report(owned.codes);
    }
    let processed = status(owned.codes, "ProcessTrace", processed);
    closed?;
    setup?;
    cancel.check()?;
    processed?;
    if early {
        return Err(Fault::Disconnected);
    }
    ring.loss.events = stats.EventsLost;
    ring.loss.realtime_buffers = stats.RealTimeBuffersLost;
    ring.loss.log_buffers = stats.LogBuffersLost;
    ring.loss.clock_step = wall
        .saturating_add(clock.offset(qpc()?).ok_or(Fault::Invalid)?)
        .abs_diff(utc())
        > 5_000;
    let active = active?;
    let end = ended?;
    if let Some(origin) = setup_tick {
        faults::timing(clock, origin, active, end, owned.codes)?;
    }
    if let Some((span, counts)) = counts {
        owned.codes.insert(
            "aggregate.target_stop".into(),
            u32::from(early_target && counts.target && !ring.full()),
        );
        return Ok(timeline::Capture {
            start: stamp,
            rows: VecDeque::new(),
            summary: counts.finish(ring, &span, clock, owned.codes)?,
        });
    }
    let mut identities = timeline::Identities::default();
    if !ring.loss.incomplete() {
        // Resolve only observed IDs, never enumerate the machine. A lookup
        // taken after capture must predate the event to establish identity.
        for e in &ring.data {
            identities.resolve(e, task);
        }
    }
    timeline::build(ring, clock, stamp, active, end, identities)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires opt-in real-time logger access on a quiet Windows host"]
    fn native_ownership_and_cancellation() {
        let config = Config {
            profile: Profile::MemoryInfo,
            duration_ms: 800,
            ..Config::default()
        };
        let mut codes = Codes::new();
        let mut owner = Owned::start(config, None, &mut codes, false).unwrap();
        assert!(matches!(
            Owned::start(config, None, &mut Codes::new(), false),
            Err(Fault::Conflict)
        ));
        lease::recover(owner.guid ^ 1).unwrap();
        assert!(owner.query().is_ok());
        lease::recover(owner.guid).unwrap();
        assert!(matches!(
            owner.query(),
            Err(Fault::Disconnected) | Err(Fault::Unavailable)
        ));
        owner.active = false;
        let token = Cancellation::default();
        let other = token.clone();
        let cancel = thread::spawn(move || {
            thread::sleep(Duration::from_millis(180));
            other.cancel();
        });
        let result = record(
            config,
            &token,
            &|| Stamp {
                boot: "local".into(),
                run: "cancel".into(),
                mono_us: 0,
                utc_us: utc(),
            },
            &mut Codes::new(),
        );
        cancel.join().unwrap();
        assert!(matches!(result, Err(Fault::Cancelled)));
        Owned::start(config, None, &mut Codes::new(), false)
            .unwrap()
            .stop()
            .unwrap();
    }
    #[test]
    fn only_the_short_window_stops_scheduling_waits_at_twenty_ms() {
        let ms = Duration::from_millis;
        for short in [true, false] {
            let reserve = if short { 20 } else { 2 };
            assert_eq!(next_wait(ms(0), short), None);
            assert_eq!(next_wait(ms(reserve), short), None);
            assert_eq!(next_wait(ms(reserve + 1), short), Some(ms(1)));
            assert_eq!(next_wait(ms(reserve + 5), short), Some(ms(5)));
            assert_eq!(next_wait(ms(100), short), Some(ms(5)));
        }
    }

    #[test]
    fn only_aggregate_faults_drops_the_virtual_allocation_flag() {
        let expected = EVENT_TRACE_FLAG_NO_SYSCONFIG
            | EVENT_TRACE_FLAG_MEMORY_PAGE_FAULTS
            | EVENT_TRACE_FLAG_MEMORY_HARD_FAULTS;
        assert_eq!(system_flags(Profile::Faults, true), expected);
        assert_eq!(
            system_flags(Profile::Faults, false),
            expected | EVENT_TRACE_FLAG_VIRTUAL_ALLOC
        );
        for profile in [
            Profile::FrameContext,
            Profile::Scheduling,
            Profile::DiskRequests,
        ] {
            assert_eq!(system_flags(profile, true), system_flags(profile, false));
        }
        assert_eq!(
            system_flags(Profile::Interrupts, true) ^ system_flags(Profile::Interrupts, false),
            EVENT_TRACE_FLAG_IMAGE_LOAD
        );
    }

    #[test]
    fn filtered_headers_are_partitioned_even_after_saturation() {
        let span = Arc::new(aggregate::Interval::default());
        span.begin.store(100, Ordering::Release);
        span.end.store(160, Ordering::Release);
        let mut reader = Consumer {
            traffic: Some(faults::Traffic::default()),
            aggregate: Some((span.clone(), aggregate::Counts::default())),
            ring: Ring::new(diagnostic::config(Profile::Faults).unwrap()),
            clock: Clock {
                qpc: 1,
                hz: 1_000_000,
                uncertainty_us: 1,
            },
            full: Arc::new(AtomicBool::new(false)),
        };
        reader.ring.seen = 131071;
        let mut event = EVENT_RECORD {
            UserContext: std::ptr::addr_of_mut!(reader).cast(),
            ..Default::default()
        };
        // Process uses Id. Classic PageFault uses Opcode. Null payloads are
        // deliberate, and the same opcodes from another GUID do not count.
        for (source, id, opcode, version) in [
            (Source::Process, 17, 128, 2),
            (Source::Fault, 1, 128, 2),
            (Source::Fault, 1, 129, 2),
            (Source::Fault, 1, 129, 2),
            (Source::Fault, 1, 128, 3),
            (Source::Fault, 1, 129, 0),
            (Source::Fault, 128, 100, 2),
            (Source::Fault, 10, 98, 2),
            (Source::Fault, 11, 99, 3),
            (Source::Disk, 1, 128, 2),
        ] {
            event.EventHeader.ProviderId = GUID::from_u128(source.guid());
            let d = &mut event.EventHeader.EventDescriptor;
            d.Id = id;
            d.Opcode = opcode;
            d.Version = version;
            unsafe { callback(&mut event) };
        }
        let mut codes = Codes::new();
        reader.traffic.unwrap().report(&mut codes);
        assert_eq!(codes["faults.after_end"], 10);
        assert_eq!(codes["faults.other_source"], 1);
        assert_eq!(codes["faults.other_id"], 9);
        assert_eq!(codes["faults.filtered.process"], 1);
        assert_eq!(codes["faults.filtered.page_128_v2"], 1);
        assert_eq!(codes["faults.filtered.page_129_v2"], 2);
        assert_eq!(codes["faults.filtered.page_other"], 5);
        let (_, counts) = reader.aggregate.unwrap();
        let summary = counts
            .finish(reader.ring, &span, reader.clock, &mut codes)
            .unwrap();
        assert!(reader.full.load(Ordering::Acquire));
        assert!(summary.limit_reached);
        assert!(!summary.loss.incomplete());
        assert!(summary.counts.is_empty());
        assert_eq!(codes["aggregate.callbacks"], 131081);
        assert_eq!(codes["aggregate.headers"], 0);
        assert_eq!(codes["aggregate.decoded"], 0);
        assert_eq!(codes["aggregate.target_met"], 0);
    }

    #[test]
    fn full_keeps_setup_and_teardown_traffic_in_the_same_budget() {
        let span = Arc::new(aggregate::Interval::default());
        let mut reader = Consumer {
            traffic: Some(faults::Traffic::default()),
            aggregate: Some((span.clone(), aggregate::Counts::for_scope(true))),
            ring: Ring::new(diagnostic::config(Profile::Faults).unwrap()),
            clock: Clock {
                qpc: 1,
                hz: 1_000_000,
                uncertainty_us: 1,
            },
            full: Arc::new(AtomicBool::new(false)),
        };
        let mut event = EVENT_RECORD {
            UserContext: std::ptr::addr_of_mut!(reader).cast(),
            ..Default::default()
        };
        event.EventHeader.ProviderId = GUID::from_u128(Source::Fault.guid());
        event.EventHeader.EventDescriptor.Version = 2;
        event.EventHeader.EventDescriptor.Opcode = 128;
        unsafe { callback(&mut event) };
        span.begin.store(100, Ordering::Release);
        let mut data = [0u8; 24];
        event.UserData = data.as_mut_ptr().cast();
        event.UserDataLength = data.len() as u16;
        event.EventHeader.TimeStamp = 120;
        event.EventHeader.EventDescriptor.Opcode = 98;
        unsafe { callback(&mut event) };
        span.end.store(180, Ordering::Release);
        // Delayed free, then a filtered boundary burst.
        event.EventHeader.EventDescriptor.Opcode = 99;
        unsafe { callback(&mut event) };
        event.EventHeader.EventDescriptor.Opcode = 129;
        unsafe { callback(&mut event) };
        let mut codes = Codes::new();
        reader.traffic.unwrap().report(&mut codes);
        let (_, counts) = reader.aggregate.unwrap();
        let s = counts
            .finish(reader.ring, &span, reader.clock, &mut codes)
            .unwrap();
        assert_eq!(codes["aggregate.callbacks"], 4);
        assert_eq!(codes["faults.before_begin"], 1);
        assert_eq!(codes["faults.after_end"], 2);
        assert_eq!(codes["faults.filtered.page_128_v2"], 1);
        assert_eq!(codes["faults.filtered.page_129_v2"], 1);
        assert_eq!(s.counts["memory.virtual_alloc"], 1);
        assert_eq!(s.counts["memory.virtual_free"], 1);
        assert!(!s.loss.incomplete());
    }

    #[test]
    fn buffered_faults_and_filtered_callbacks_still_charge_the_raw_limit() {
        let config = diagnostic::config(Profile::Faults).unwrap();
        let span = Arc::new(aggregate::Interval::default());
        let mut reader = Consumer {
            traffic: Some(faults::Traffic::default()),
            aggregate: Some((span.clone(), aggregate::Counts::default())),
            ring: Ring::new(config),
            clock: Clock {
                qpc: 1,
                hz: 1_000_000,
                uncertainty_us: 1,
            },
            full: Arc::new(AtomicBool::new(false)),
        };
        reader.ring.seen = 131069;
        let mut event = EVENT_RECORD {
            UserContext: std::ptr::addr_of_mut!(reader).cast(),
            ..Default::default()
        };
        // Unknown producer during setup, then an excluded opcode.
        unsafe { callback(&mut event) };
        span.begin.store(100, Ordering::Release);
        event.EventHeader.ProviderId = GUID::from_u128(Source::Fault.guid());
        event.EventHeader.EventDescriptor.Opcode = 255;
        unsafe { callback(&mut event) };
        assert!(!reader.full.load(Ordering::Acquire));

        // A buffered event with an in-window timestamp can arrive after end.
        span.end.store(160, Ordering::Release);
        let mut data = [0u8; 16];
        event.EventHeader.EventDescriptor.Opcode = 10;
        event.EventHeader.EventDescriptor.Version = 2;
        event.EventHeader.TimeStamp = 120;
        event.UserData = data.as_mut_ptr().cast();
        event.UserDataLength = data.len() as u16;
        unsafe { callback(&mut event) };
        assert!(reader.full.load(Ordering::Acquire));
        assert_eq!(reader.ring.seen, 131072);
        unsafe { callback(&mut event) };

        let mut codes = Codes::new();
        reader.traffic.unwrap().report(&mut codes);
        let (_, counts) = reader.aggregate.unwrap();
        let summary = counts
            .finish(reader.ring, &span, reader.clock, &mut codes)
            .unwrap();
        assert_eq!(codes["faults.before_begin"], 1);
        assert_eq!(codes["faults.after_end"], 2);
        assert_eq!(codes["faults.other_source"], 1);
        assert_eq!(codes["faults.other_id"], 1);
        assert_eq!(codes["faults.filtered.page_other"], 1);
        assert_eq!(codes["aggregate.callbacks"], 131073);
        assert_eq!(codes["aggregate.headers"], 1);
        assert_eq!(summary.counts["fault.transition"], 1);
        assert_eq!(summary.active_us, 60);
        assert!(summary.limit_reached);
        assert_eq!(summary.loss.dropped, 1);
    }

    #[test]
    fn receipt_keeps_creation_and_cleanup_errors_separate() {
        let mut codes = Codes::new();
        status(&mut codes, "StartTraceW", ERROR_SUCCESS).unwrap();
        assert_eq!(
            status(&mut codes, "EnableTraceEx2.Process", ERROR_ACCESS_DENIED),
            Err(Fault::Denied)
        );
        assert_eq!(
            status(&mut codes, "ControlTraceW.stop", ERROR_PRIVILEGE_NOT_HELD),
            Err(Fault::Denied)
        );
        status(&mut codes, "ControlTraceW.stop", ERROR_SUCCESS).unwrap();
        assert_eq!(codes["StartTraceW"], 0);
        assert_eq!(codes["EnableTraceEx2.Process"], 5);
        assert_eq!(codes["ControlTraceW.stop"], 1314);
    }

    fn inventory_slot(label: &str) -> Properties {
        let mut slot = Properties::inventory();
        assert_eq!(slot.prop.Wnode.Flags, 0);
        assert_eq!(slot.prop.Wnode.BufferSize as usize, size_of::<Properties>());
        assert_eq!(
            slot.prop.LogFileNameOffset,
            slot.prop.LoggerNameOffset + 2 * REGION as u32
        );
        for (c, u) in slot.strings.iter_mut().zip(label.encode_utf16()) {
            *c = u;
        }
        slot
    }

    #[test]
    fn idle_inventory_accepts_only_complete_distinct_nonconflicting_names() {
        for name in [
            "af-example",
            NAME,
            " RzPrEsEnTmOn.Helper",
            "AstralForge.Sentinel.T5-x",
        ] {
            assert_eq!(
                inventory_names(&[inventory_slot(name)]),
                Err(Fault::Conflict)
            );
        }
        let a = inventory_slot("one");
        let b = inventory_slot(" ONE ");
        assert_eq!(inventory_names(&[a, b]), Err(Fault::Invalid));
        assert_eq!(inventory_names(&[]), Err(Fault::Invalid));
        let mut max = inventory_slot(&"a".repeat(1024));
        max.strings[REGION..REGION + 3].copy_from_slice(&[65, 70, 45]);
        inventory_names(&[max]).unwrap();
        for label in ["  ", "a\nb", &"x".repeat(REGION)] {
            assert!(inventory_slot(label).logger().is_err());
        }
        let mut slot = inventory_slot("ok");
        slot.prop.LogFileNameOffset += 2;
        assert!(slot.logger().is_err());
        slot.prop.LogFileNameOffset = 0;
        assert_eq!(slot.logger().unwrap(), "ok");
        slot.strings[..REGION].fill(97);
        assert!(slot.logger().is_err());
        let mut slot = inventory_slot("ok");
        slot.prop.LogFileNameOffset = slot.prop.LoggerNameOffset + 4;
        assert!(slot.logger().is_err());
        slot.prop.LogFileNameOffset += 3;
        assert!(slot.logger().is_err());
        slot.prop.LogFileNameOffset = 0;
        slot.prop.LoggerNameOffset += 2;
        assert!(slot.logger().is_err());
        let mut slot = inventory_slot("ok");
        slot.strings[0] = 0xd800;
        assert!(slot.logger().is_err());
        slot.prop.Wnode.BufferSize = u32::MAX;
        assert!(slot.logger().is_err());
    }

    #[test]
    fn errors_are_actionable() {
        assert_eq!(check(ERROR_ACCESS_DENIED), Err(Fault::Denied));
        assert_eq!(
            check(ERROR_WMI_INSTANCE_NOT_FOUND),
            Err(Fault::Disconnected)
        );
        assert_eq!(check(ERROR_ALREADY_EXISTS), Err(Fault::Conflict));
        assert_eq!(check(ERROR_NO_SYSTEM_RESOURCES), Err(Fault::Exhausted));
    }
}
