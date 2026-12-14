//! Explicitly requested, ordinary read-only OS comparison. No names or process IDs retained.
use crate::{replay, summarize};
use astral_sentinel::{
    reference::Reference,
    schedule::{Clock, SystemClock},
    sdk::{Session, Tape},
    v1::*,
};
use serde_json::{json, Value as Json};
use std::{
    mem::size_of,
    os::windows::io::{FromRawHandle, OwnedHandle},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_NO_MORE_FILES, INVALID_HANDLE_VALUE},
    System::Diagnostics::ToolHelp::*,
};

fn counts() -> Result<[i64; 3], Fault> {
    // SAFETY: own the valid snapshot through the entire iteration. The API receives
    // a writable initialized entry of the exact documented size. No pointers escape.
    unsafe {
        let h = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if h == INVALID_HANDLE_VALUE {
            return Err(Fault::Unavailable);
        }
        let _snapshot = OwnedHandle::from_raw_handle(h);
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(h, &mut entry) == 0 {
            return Err(Fault::Unavailable);
        }
        let mut threads = 0;
        let mut idle = 0;
        for processes in 1..=65536 {
            threads += i64::from(entry.cntThreads);
            if entry.th32ProcessID == 0 {
                idle += i64::from(entry.cntThreads);
            }
            if Process32NextW(h, &mut entry) == 0 {
                return if GetLastError() == ERROR_NO_MORE_FILES {
                    Ok([processes, threads, idle])
                } else {
                    Err(Fault::Failed)
                };
            }
        }
    }
    Err(Fault::Exhausted)
}

pub fn observe() -> Result<Json, Fault> {
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| Fault::Failed)?
        .as_nanos()
        .to_string();
    let clock = SystemClock::new(id.clone(), id);
    let token = Cancellation::default();
    let mut source = Session::new(Reference);
    let result = (|| {
        if source.handle(Request::Initialize, &token)? != Reply::Ready {
            return Err(Fault::Invalid);
        }
        let Reply::Catalog(cat) = source.handle(Request::Discover, &token)? else {
            return Err(Fault::Invalid);
        };
        let mut tape = Tape::new("t8-os", cat.clone())?;
        let ids = ["ProcessCount", "ThreadCount", "HandleCount"]
            .map(String::from)
            .to_vec();
        let mut pairs = vec![];
        let mut original = vec![];
        for i in 0..5 {
            if i > 0 {
                std::thread::sleep(Duration::from_secs(1));
            }
            let start = clock.now()?;
            let before = counts()?;
            let request = Request::Sample {
                ids: ids.clone(),
                stamp: clock.now()?,
            };
            let Reply::Batch(b) = source.handle(request, &token)? else {
                return Err(Fault::Invalid);
            };
            let after = counts()?;
            let span = clock.now()?.elapsed(&start)?;
            let mut delta = vec![];
            for (j, id) in ids.iter().enumerate() {
                let s = b
                    .samples
                    .iter()
                    .find(|s| s.id == *id)
                    .ok_or(Fault::Invalid)?;
                let Some(Value::Gauge(value)) = s.value else {
                    return Err(Fault::Invalid);
                };
                if s.quality != Quality::Good
                    || !(0.0..=u32::MAX as f64).contains(&value)
                    || value.fract() != 0.0
                {
                    return Err(Fault::Invalid);
                }
                if j < 2 {
                    delta.push([value as i64 - before[j], value as i64 - after[j]]);
                }
            }
            pairs.push(json!({"span_us":span,"process_delta":delta[0],"thread_delta":delta[1],"idle_threads":[before[2],after[2]]}));
            tape.record("t8-os", &cat, &b)?;
            original.push(b);
        }
        tape.finish("t8-os")?;
        let hub = replay(&tape.encode()?)?;
        if hub.subscribe(0, 8)?.batches != original {
            return Err(Fault::Failed);
        }
        Ok(
            json!({"replay":summarize(&hub)?,"psapi_minus_toolhelp_before_after":pairs,
            "uncertainty":"unbounded churn and shared OS origin","provider_version":cat.provider_version}),
        )
    })();
    if source.handle(Request::Shutdown, &token)? != Reply::Stopped {
        return Err(Fault::Failed);
    }
    result
}

#[derive(Default)]
pub struct Resources {
    pub cpu_ticks: u64,
    pub handles: u32,
    pub rss: usize,
    pub written: u64,
}

pub fn snapshot() -> Result<Resources, Fault> {
    use windows_sys::Win32::System::{ProcessStatus::*, Threading::*};
    let mut io = IO_COUNTERS::default();
    let mut handles = 0;
    let mut memory = PROCESS_MEMORY_COUNTERS::default();
    let [mut created, mut ended, mut kernel, mut user] = Default::default();
    // SAFETY: GetCurrentProcess returns a borrowed pseudo-handle. All outputs are
    // local writable values with ABI types and lengths matching the calls.
    unsafe {
        let h = GetCurrentProcess();
        if GetProcessTimes(h, &mut created, &mut ended, &mut kernel, &mut user) == 0
            || GetProcessHandleCount(h, &mut handles) == 0
            || GetProcessIoCounters(h, &mut io) == 0
            || GetProcessMemoryInfo(h, &mut memory, size_of::<PROCESS_MEMORY_COUNTERS>() as u32)
                == 0
        {
            return Err(Fault::Unavailable);
        }
    }
    let ticks = [kernel, user]
        .iter()
        .map(|t| (u64::from(t.dwHighDateTime) << 32) + u64::from(t.dwLowDateTime))
        .sum();
    Ok(Resources {
        cpu_ticks: ticks,
        handles,
        rss: memory.WorkingSetSize,
        written: io.WriteTransferCount,
    })
}

/// Short leak screen for the synthetic lab process. No file writes or sensor polling.
pub fn stability() -> Result<Json, Fault> {
    use crate::{exercise, MODES};
    use std::time::Instant;
    let start = Instant::now();
    let token = Cancellation::default();
    let mut rows = vec![];
    let mut expected = std::collections::BTreeMap::new();
    for pass in 0..=3 {
        for i in 0..MODES.len() {
            if start.elapsed() > Duration::from_secs(25) {
                return Err(Fault::Timeout);
            }
            let name = MODES[if pass % 2 == 0 {
                i
            } else {
                MODES.len() - 1 - i
            }]
            .0;
            let before = snapshot()?;
            let then = Instant::now();
            let result = exercise(name, &token)?;
            let wall = then.elapsed().as_micros();
            let after = snapshot()?;
            if pass == 0 {
                expected.insert(name, result);
            } else {
                if expected.get(name) != Some(&result) {
                    return Err(Fault::Failed);
                }
                rows.push(json!({"repeat":pass,"mode":name,"wall_us":wall,
                    "process_cpu_100ns":after.cpu_ticks-before.cpu_ticks,
                    "write_transfer_bytes":after.written-before.written,
                    "rss_bytes":after.rss,"handles":after.handles,
                    "handle_delta":i64::from(after.handles)-i64::from(before.handles)}));
            }
            std::thread::sleep(Duration::from_millis(75));
        }
    }
    Ok(json!({"subject":"synthetic lab only","runs":rows}))
}
