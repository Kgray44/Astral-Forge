use super::*;
use windows_sys::Win32::{
    Foundation::{CloseHandle, FILETIME, HANDLE, INVALID_HANDLE_VALUE},
    NetworkManagement::IpHelper::*,
    Networking::WinSock::{AF_INET, AF_INET6},
    System::{
        Diagnostics::ToolHelp::*, ProcessStatus::*,
        SystemInformation::GetSystemTimePreciseAsFileTime, Threading::*,
    },
};
struct Handle(HANDLE);
impl Handle {
    fn open(h: HANDLE) -> Result<Self, Quality> {
        if h.is_null() || h == INVALID_HANDLE_VALUE {
            let q = unsafe { GetLastError() };
            Err(if q == 87 { Quality::Gone } else { win_error(q) })
        } else {
            Ok(Self(h))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
fn ticks(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}
// The coarse clock can lag a just-created thread's FILETIME by a timer tick.
// Keep the pre-snapshot reuse check strict, with no grace period.
pub fn file_time() -> u64 {
    let mut t = FILETIME::default();
    unsafe { GetSystemTimePreciseAsFileTime(&mut t) }
    ticks(t)
}
fn verify(created: u64, exited: u64, before: u64) -> Result<u64, Quality> {
    if created == 0 || created > before || exited != 0 {
        Err(Quality::Gone)
    } else {
        Ok(created)
    }
}
fn times(h: &Handle, thread: bool, before: u64) -> Result<(u64, u64, u64), Quality> {
    let [mut birth, mut exit, mut kernel, mut user] = [FILETIME::default(); 4];
    let ok = unsafe {
        if thread {
            GetThreadTimes(h.0, &mut birth, &mut exit, &mut kernel, &mut user)
        } else {
            GetProcessTimes(h.0, &mut birth, &mut exit, &mut kernel, &mut user)
        }
    };
    if ok == 0 {
        return Err(last_error());
    }
    Ok((
        verify(ticks(birth), ticks(exit), before)?,
        ticks(kernel),
        ticks(user),
    ))
}
pub fn identity(id: u32, before: u64) -> Result<u64, Quality> {
    let h = Handle::open(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id) })?;
    times(&h, false, before).map(|t| t.0)
}
// Only count established connections. Never retain addresses or ports.
fn owners(af: u16) -> Result<BTreeMap<u32, u32>, Quality> {
    let mut bytes = 0;
    let query =
        |p, b| unsafe { GetExtendedTcpTable(p, b, 0, af.into(), TCP_TABLE_OWNER_PID_ALL, 0) };
    let code = query(std::ptr::null_mut(), &mut bytes);
    if code != 122 || !(4..=4 * 1024 * 1024).contains(&bytes) {
        return Err(win_error(code));
    }
    let mut buf = vec![0u32; (bytes as usize).div_ceil(4)];
    let code = query(buf.as_mut_ptr().cast(), &mut bytes);
    if code != 0 {
        return Err(win_error(code));
    }
    let mut out = BTreeMap::new();
    let stride = if af == AF_INET {
        size_of::<MIB_TCPROW_OWNER_PID>()
    } else {
        size_of::<MIB_TCP6ROW_OWNER_PID>()
    } / 4;
    let n = buf[0] as usize;
    if n > (buf.len() - 1) / stride {
        return Err(Quality::Invalid);
    }
    for row in buf[1..].chunks_exact(stride).take(n) {
        let (state, id) = unsafe {
            if af == AF_INET {
                let r = &*row.as_ptr().cast::<MIB_TCPROW_OWNER_PID>();
                (r.dwState, r.dwOwningPid)
            } else {
                let r = &*row.as_ptr().cast::<MIB_TCP6ROW_OWNER_PID>();
                (r.dwState, r.dwOwningPid)
            }
        };
        if state == MIB_TCP_STATE_ESTAB as u32 {
            *out.entry(id).or_default() += 1
        }
    }
    Ok(out)
}
fn cpu(f: &mut Frame, (created, kernel, user): (u64, u64, u64), before: u64, processors: u32) {
    let thread = f.group == "thread";
    f.source(
        if thread {
            "GetThreadTimes"
        } else {
            "GetProcessTimes"
        },
        Class::OperatingSystem,
    );
    f.put(
        "kernel",
        "KernelTime",
        "100 ns",
        cumulative(64),
        count(kernel),
    );
    f.put("user", "UserTime", "100 ns", cumulative(64), count(user));
    if processors > 0 {
        f.rate(
            "cpu",
            "100 * delta(kernel+user) / (elapsed ticks * active LPs)",
            "%",
            kernel + user,
            10. / processors as f64,
        );
    }
    f.class = Class::Derived;
    f.put(
        "lifetime",
        "(snapshot FILETIME - CreationTime) / 10000000",
        "s",
        Kind::Gauge,
        gauge((before - created) as f64 / 1e7),
    );
}
fn process(
    f: &mut Frame,
    h: &Handle,
    p: &PROCESSENTRY32W,
    tcp: &[Result<BTreeMap<u32, u32>, Quality>; 2],
) {
    f.source("Toolhelp32/PROCESSENTRY32W", Class::OperatingSystem);
    f.number("cntThreads", "threads", p.cntThreads as f64);
    f.number("pcPriClassBase", "priority", p.pcPriClassBase as f64);
    f.put(
        "parent",
        "th32ParentProcessID (snapshot only)",
        "PID",
        Kind::Enumeration,
        en(p.th32ParentProcessID),
    );
    f.source("GetProcessHandleCount", Class::OperatingSystem);
    let mut handles = 0;
    let value = if unsafe { GetProcessHandleCount(h.0, &mut handles) } == 0 {
        Err(last_error())
    } else {
        gauge(handles as f64)
    };
    f.put("handles", "HandleCount", "handles", Kind::Gauge, value);
    f.source(
        "K32GetProcessMemoryInfo/PROCESS_MEMORY_COUNTERS_EX",
        Class::OperatingSystem,
    );
    let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
    let ok = if unsafe {
        K32GetProcessMemoryInfo(
            h.0,
            (&mut m as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
            size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        )
    } == 0
    {
        Err(last_error())
    } else {
        Ok(())
    };
    for (name, v) in [
        ("WorkingSetSize", m.WorkingSetSize),
        ("PrivateUsage", m.PrivateUsage),
        ("PeakPagefileUsage", m.PeakPagefileUsage),
    ] {
        f.put(
            name,
            name,
            "B",
            Kind::Gauge,
            ok.and_then(|_| gauge(v as f64)),
        );
    }
    f.put(
        "faults",
        "PageFaultCount",
        "faults",
        cumulative(32),
        ok.and_then(|_| count(m.PageFaultCount.into())),
    );
    f.source("GetProcessIoCounters (all I/O)", Class::OperatingSystem);
    let mut io = IO_COUNTERS::default();
    let ok = if unsafe { GetProcessIoCounters(h.0, &mut io) } == 0 {
        Err(last_error())
    } else {
        Ok(())
    };
    for (key, v, unit) in [
        ("ReadTransferCount", io.ReadTransferCount, "B"),
        ("WriteTransferCount", io.WriteTransferCount, "B"),
        ("OtherTransferCount", io.OtherTransferCount, "B"),
        ("ReadOperationCount", io.ReadOperationCount, "operations"),
        ("WriteOperationCount", io.WriteOperationCount, "operations"),
        ("OtherOperationCount", io.OtherOperationCount, "operations"),
    ] {
        f.put(key, key, unit, cumulative(64), ok.and_then(|_| count(v)));
    }
    f.source(
        "GetExtendedTcpTable/TCP_TABLE_OWNER_PID_ALL",
        Class::OperatingSystem,
    );
    for (k, t) in ["established_v4", "established_v6"].into_iter().zip(tcp) {
        f.put(
            k,
            k,
            "connections",
            Kind::Gauge,
            t.as_ref()
                .map_err(|q| *q)
                .and_then(|m| gauge(*m.get(&p.th32ProcessID).unwrap_or(&0) as f64)),
        );
    }
}
fn window_start<T>(rows: &[T], after: u32, skip: usize, id: impl Fn(&T) -> u32) -> usize {
    rows.partition_point(|row| id(row) <= after)
        .saturating_add(skip)
        .min(rows.len())
}

pub fn collect(f: &mut Frame) -> Result<(), Fault> {
    let before = file_time();
    let threads = f.group == "thread";
    let processors = unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) };
    let snapshot = Handle::open(unsafe {
        CreateToolhelp32Snapshot(
            if threads {
                TH32CS_SNAPTHREAD
            } else {
                TH32CS_SNAPPROCESS
            },
            0,
        )
    })
    .map_err(fault)?;
    let prior = f.prior;
    let mut retained: BTreeMap<_, Vec<_>> = BTreeMap::new();
    let mut known = BTreeSet::new();
    let mut wanted = BTreeSet::new();
    if let Some(c) = prior {
        for m in &c.metrics {
            retained.entry(m.device.as_str()).or_default().push(m);
        }
        let ids: BTreeSet<_> = f.requested.iter().collect();
        for d in &c.devices {
            if let Anchor::Task { id, .. } = d.anchor {
                known.insert(id);
                if retained
                    .get(d.local_id.as_str())
                    .is_some_and(|v| v.iter().any(|m| ids.contains(&m.id)))
                {
                    wanted.insert(id);
                }
            }
        }
    }
    let mut tcp = None;
    let want_tcp = f.discovering
        || f.requested
            .iter()
            .any(|id| id.ends_with(".established_v4") || id.ends_with(".established_v6"));
    // Retain compact snapshot fields only. Never keep image names.
    let mut candidates = Vec::new();
    let mut scanned = 0;
    let mut p = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut t = THREADENTRY32 {
        dwSize: size_of::<THREADENTRY32>() as u32,
        ..Default::default()
    };
    let mut first = true;
    loop {
        f.cancel.check()?;
        let next = unsafe {
            match (threads, first) {
                (true, true) => Thread32First(snapshot.0, &mut t),
                (true, false) => Thread32Next(snapshot.0, &mut t),
                (false, true) => Process32FirstW(snapshot.0, &mut p),
                (false, false) => Process32NextW(snapshot.0, &mut p),
            }
        };
        first = false;
        if next == 0 {
            let code = unsafe { GetLastError() };
            if code != 18 {
                return Err(fault(win_error(code)));
            }
            break;
        }
        if scanned == policy::MAX_TASK_SCAN {
            f.note("scan_limit");
            break;
        }
        scanned += 1;
        let (id, pid, priority) = if threads {
            (t.th32ThreadID, t.th32OwnerProcessID, t.tpBasePri)
        } else {
            (p.th32ProcessID, p.th32ProcessID, p.pcPriClassBase)
        };
        if id == 0 || f.pid.is_some_and(|target| pid != target) {
            continue;
        }
        if !f.discovering && !wanted.contains(&id) {
            // Non-selected peers are expected outside a rotating page.
            if f.rotation.is_none()
                && !known.contains(&id)
                && known.len() * if threads { 6 } else { 20 } < f.limit
            {
                f.diagnostics.insert("rediscover".into(), 1);
            }
            continue;
        }
        candidates.push((
            !known.contains(&id),
            id,
            pid,
            priority,
            p.cntThreads,
            p.th32ParentProcessID,
        ));
    }
    if f.discovering && !f.diagnostics.contains_key("scan_limit") {
        let unseen = known.len() - candidates.iter().filter(|r| !r.0).count();
        if unseen > 0 {
            f.diagnostics.insert("gone_tasks".into(), unseen as u32);
        }
    }
    // Reapply the numeric cursor on discovery only. Samples revalidate the
    // original anchors even if unrelated tasks have entered or left the page.
    if let Some((after, skip)) = f.rotation.filter(|_| f.discovering) {
        candidates.sort_unstable_by_key(|row| row.1);
        let offset = window_start(&candidates, after, skip, |row| row.1);
        f.diagnostics
            .insert("rotation_candidates".into(), candidates.len() as u32);
        f.diagnostics
            .insert("rotation_before".into(), offset as u32);
        candidates.drain(..offset);
    } else {
        // Existing identities get first refusal in ordinary discovery.
        candidates.sort_unstable();
    }
    let width = if threads { 6 } else { 20 };
    let count = candidates.len();
    let probes = if f.production {
        policy::MAX_TASK_PROBES
    } else {
        MAX_SERIES
    };
    for (i, (_, id, pid, priority, thread_count, parent)) in candidates.into_iter().enumerate() {
        f.cancel.check()?;
        if i >= probes || f.rows.len() + width > f.limit {
            f.note(if i >= probes {
                "probe_limit"
            } else {
                "task_limit"
            });
            f.diagnostics
                .insert("omitted_task_candidates".into(), (count - i) as u32);
            f.diagnostics.insert(
                "potential_series_omitted".into(),
                ((count - i) * width) as u32,
            );
            break;
        }
        let h = Handle::open(unsafe {
            if threads {
                OpenThread(THREAD_QUERY_LIMITED_INFORMATION, 0, id)
            } else {
                OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id)
            }
        });
        let result = h.and_then(|h| {
            let fields = times(&h, threads, before)?;
            f.task(id, fields.0, threads);
            let old = retained.get(f.device.as_str());
            if f.discovering && known.contains(&id) && old.is_none() {
                f.note("reused_task_ids");
                f.note("gone_tasks");
            }
            if !f.discovering && old.is_none() {
                // Same numeric ID, different creation time. Never join the new data.
                return Err(Quality::Gone);
            }
            if f.discovering && f.production {
                if let Some(rows) = old.filter(|rows| {
                    rows.len() == width && rows.iter().all(|d| d.state == Capability::Available)
                }) {
                    for m in rows {
                        // Discovery returns descriptors only, never cached readings.
                        f.rows.insert(m.id.clone(), Err(Quality::Reset));
                        f.descriptors.push((*m).clone());
                    }
                    f.note("retained_tasks");
                    return Ok(());
                }
            }
            cpu(f, fields, before, processors);
            if threads {
                f.source("Toolhelp32/THREADENTRY32", Class::OperatingSystem);
                f.number("tpBasePri", "priority", priority as f64);
                f.put(
                    "owner",
                    "th32OwnerProcessID (snapshot only)",
                    "PID",
                    Kind::Enumeration,
                    en(pid),
                );
            } else {
                let p = PROCESSENTRY32W {
                    th32ProcessID: id,
                    pcPriClassBase: priority,
                    cntThreads: thread_count,
                    th32ParentProcessID: parent,
                    ..Default::default()
                };
                let tables = tcp.get_or_insert_with(|| {
                    if want_tcp {
                        [owners(AF_INET), owners(AF_INET6)]
                    } else {
                        [Err(Quality::Unavailable), Err(Quality::Unavailable)]
                    }
                });
                process(f, &h, &p, tables)
            }
            Ok(())
        });
        if let Err(q) = result {
            if f.discovering && known.contains(&id) && q == Quality::Gone {
                f.note("gone_tasks");
            }
            f.note(&format!("task_{q:?}"));
            if f.inaccessible.len() < f.limit {
                f.inaccessible.insert(id, q);
            }
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rotation_survives_churn_and_bounded_denied_windows() {
        let ids = [3, 10, 12, 42];
        assert_eq!(window_start(&ids, 10, 0, |n| *n), 2);
        assert_eq!(window_start(&ids, 11, 0, |n| *n), 2);
        assert_eq!(window_start(&ids, u32::MAX, 0, |n| *n), 4);
        let many: Vec<u32> = (1..=800).collect();
        assert_eq!(window_start(&many, 10, 512, |n| *n), 522);
        assert_eq!(window_start(&ids, 0, 512, |n| *n), ids.len());
    }
    #[test]
    fn excludes_reused_and_exited() {
        assert_eq!(verify(100, 0, 99), Err(Quality::Gone));
        assert_eq!(verify(50, 60, 99), Err(Quality::Gone));
        assert_eq!(verify(50, 0, 99), Ok(50))
    }
}
