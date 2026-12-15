//! Localized catalog and narrow queries. Extends Phase 1's aligned wildcard reader.
use super::*;
use serde_json::{json, Value as Json};
use std::ptr::{null, null_mut};
use windows_sys::Win32::System::Performance::*;
const LIMIT: u32 = 4 * 1024 * 1024;
const FORMAT: u32 = PDH_FMT_DOUBLE | 0x8000; // PDH_FMT_NOCAP100
fn error(code: u32) -> Quality {
    match code {
        PDH_ACCESS_DENIED => Quality::Denied,
        PDH_CSTATUS_NO_COUNTER | PDH_CSTATUS_NO_OBJECT => Quality::Unsupported,
        PDH_CSTATUS_NO_INSTANCE => Quality::Gone,
        PDH_NO_DATA => Quality::Unavailable,
        PDH_INVALID_DATA | PDH_CSTATUS_INVALID_DATA => Quality::Invalid,
        _ => win_error(code),
    }
}
fn strings(buf: &[u16]) -> Result<Vec<String>, u32> {
    let parts = buf
        .split(|c| *c == 0)
        .take_while(|p| !p.is_empty())
        .take(65_537);
    let mut out = Vec::new();
    for part in parts {
        if part.len() > 1024 || out.len() >= 65_536 {
            return Err(PDH_MORE_DATA);
        }
        out.push(String::from_utf16_lossy(part));
    }
    Ok(out)
}
fn enumerate(object: Option<&str>) -> Result<(Vec<String>, Vec<String>), u32> {
    let obj = object.map(wide);
    let (mut a, mut b) = (0u32, 0u32);
    for attempt in 0..4 {
        if a.saturating_add(b) > LIMIT / 2 {
            return Err(PDH_MORE_DATA);
        }
        let mut names = vec![0u16; a as usize];
        let mut instances = vec![0u16; b as usize];
        let first = if a == 0 {
            null_mut()
        } else {
            names.as_mut_ptr()
        };
        let second = if b == 0 {
            null_mut()
        } else {
            instances.as_mut_ptr()
        };
        let code = unsafe {
            match &obj {
                None => PdhEnumObjectsW(
                    null(),
                    null(),
                    first,
                    &mut a,
                    PERF_DETAIL_WIZARD,
                    (attempt == 0) as i32,
                ),
                Some(s) => PdhEnumObjectItemsW(
                    null(),
                    null(),
                    s.as_ptr(),
                    first,
                    &mut a,
                    second,
                    &mut b,
                    PERF_DETAIL_WIZARD,
                    0,
                ),
            }
        };
        if code == 0 {
            return Ok((strings(&names)?, strings(&instances)?));
        }
        if code != PDH_MORE_DATA {
            return Err(code);
        }
        if attempt > 0 {
            a = a.saturating_mul(2);
            b = b.saturating_mul(2)
        }
    }
    Err(PDH_MORE_DATA)
}
struct Spec {
    path: String,
    key: &'static str,
    unit: &'static str,
    rate: bool,
}
fn specs(group: &str) -> Vec<Spec> {
    let mut list = Vec::new();
    let mut add = |obj: &str, counter: &str, key, unit, rate| {
        list.push(Spec {
            path: format!(r"\{obj}\{counter}"),
            key,
            unit,
            rate,
        })
    };
    match group {
        "core" => {
            for (name, key, unit, rate) in [
                ("% Processor Time", "busy", "%", true),
                ("% Privileged Time", "privileged", "%", true),
                ("% DPC Time", "dpc", "%", true),
                ("% Interrupt Time", "interrupt", "%", true),
                ("Processor Frequency", "frequency", "MHz", false),
                ("% Processor Utility", "utility", "%", true),
            ] {
                add("Processor Information(*)", name, key, unit, rate)
            }
            add(
                "Processor(*)",
                "Interrupts/sec",
                "interrupts",
                "interrupts/s",
                true,
            );
            add(
                "System",
                "Context Switches/sec",
                "switches",
                "switches/s",
                true,
            );
            add(
                "System",
                "Processor Queue Length",
                "ready",
                "threads",
                false,
            );
            add("System", "System Up Time", "uptime", "s", false);
            add("System", "Processes", "processes", "processes", false);
            add("System", "Threads", "threads", "threads", false);
            for (name, key, unit) in [
                ("Pages Input/sec", "in", "pages/s"),
                ("Pages Output/sec", "out", "pages/s"),
                ("Page Faults/sec", "faults", "faults/s"),
                ("Page Reads/sec", "reads", "reads/s"),
                ("Page Writes/sec", "writes", "writes/s"),
            ] {
                add("Memory", name, key, unit, true)
            }
            add("Memory", "Compressed Page Size", "compressed", "B", false);
            add("Paging File(*)", "% Usage", "usage", "%", false);
            add("Cache", "Copy Reads/sec", "copies", "reads/s", true);
            add("Energy Meter(*)", "Power", "reported_power", "mW", true);
            add(
                "Thermal Zone Information(*)",
                "High Precision Temperature",
                "zone",
                "0.1 K",
                false,
            );
        }
        "disk" => {
            for obj in ["PhysicalDisk(*)", "LogicalDisk(*)"] {
                for (name, key, unit) in [
                    ("Disk Read Bytes/sec", "read", "B/s"),
                    ("Disk Write Bytes/sec", "write", "B/s"),
                    ("Disk Reads/sec", "reads", "reads/s"),
                    ("Disk Writes/sec", "writes", "writes/s"),
                    ("Avg. Disk sec/Read", "read_latency", "s/read"),
                    ("Avg. Disk sec/Write", "write_latency", "s/write"),
                    ("Avg. Disk Queue Length", "avg_queue", "requests"),
                ] {
                    add(obj, name, key, unit, true)
                }
                add(obj, "Current Disk Queue Length", "queue", "requests", false)
            }
        }
        "gpu" => {
            add(
                "GPU Engine(*)",
                "Utilization Percentage",
                "utilization",
                "%",
                true,
            );
            for obj in ["GPU Adapter Memory(*)", "GPU Process Memory(*)"] {
                add(obj, "Dedicated Usage", "dedicated", "B", false);
                add(obj, "Shared Usage", "shared", "B", false);
                add(obj, "Total Committed", "commit", "B", false);
            }
        }
        _ => {}
    }
    list
}
pub(super) struct Query {
    handle: PDH_HQUERY,
    counters: Vec<(Spec, Result<PDH_HCOUNTER, Quality>)>,
    previous: BTreeSet<String>,
}
// PDH handles have no COM apartment affinity. Only &mut self may collect;
// ownership transfers as one unit and CloseQuery releases all child handles.
unsafe impl Send for Query {}
impl Drop for Query {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.handle);
        }
    }
}
fn name(buf: &[u64], ptr: *const u16) -> Option<String> {
    let start = (ptr as usize).checked_sub(buf.as_ptr() as usize)?;
    let bytes = std::mem::size_of_val(buf);
    if start >= bytes || !start.is_multiple_of(2) {
        return None;
    }
    let words = unsafe {
        std::slice::from_raw_parts(
            buf.as_ptr().cast::<u16>().add(start / 2),
            (bytes - start) / 2,
        )
    };
    String::from_utf16(&words[..words.iter().take(1025).position(|w| *w == 0)?]).ok()
}
fn localized(h: PDH_HCOUNTER) -> Option<(String, String, u32)> {
    let mut size = 0;
    unsafe {
        if PdhGetCounterInfoW(h, false, &mut size, null_mut()) != PDH_MORE_DATA
            || size > LIMIT
            || (size as usize) < size_of::<PDH_COUNTER_INFO_W>()
        {
            return None;
        }
        let mut buf = vec![0u64; (size as usize).div_ceil(8)];
        let p = buf.as_mut_ptr().cast::<PDH_COUNTER_INFO_W>();
        if PdhGetCounterInfoW(h, false, &mut size, p) != 0 {
            return None;
        }
        let fields = (*p).Anonymous.CounterPath;
        Some((
            name(&buf, fields.szObjectName)?,
            name(&buf, fields.szCounterName)?,
            (*p).dwType,
        ))
    }
}
fn formatted(value: PDH_FMT_COUNTERVALUE) -> Reading {
    if value.CStatus > 1 {
        return Err(error(value.CStatus));
    }
    gauge(unsafe { value.Anonymous.doubleValue })
}
fn values(h: PDH_HCOUNTER, wildcard: bool) -> Result<Vec<(String, Reading)>, Quality> {
    unsafe {
        if !wildcard {
            let mut v = PDH_FMT_COUNTERVALUE::default();
            let code = PdhGetFormattedCounterValue(h, FORMAT, null_mut(), &mut v);
            return Ok(vec![(
                String::new(),
                if code == 0 {
                    formatted(v)
                } else {
                    Err(error(code))
                },
            )]);
        }
        let (mut bytes, mut n) = (0, 0);
        let code = PdhGetFormattedCounterArrayW(h, FORMAT, &mut bytes, &mut n, null_mut());
        if code != PDH_MORE_DATA || bytes == 0 || bytes > LIMIT {
            return Err(if bytes > LIMIT {
                Quality::Missing
            } else {
                error(code)
            });
        }
        let mut buffer = vec![0u64; (bytes as usize).div_ceil(8)];
        let ptr = buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        let code = PdhGetFormattedCounterArrayW(h, FORMAT, &mut bytes, &mut n, ptr);
        if code != 0 {
            return Err(error(code));
        }
        if n as usize > MAX_SERIES {
            return Err(Quality::Missing);
        }
        if n as usize > buffer.len() * 8 / size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>() {
            return Err(Quality::Invalid);
        }
        let mut out = Vec::new();
        for item in std::slice::from_raw_parts(ptr, n as usize) {
            let id = name(&buffer, item.szName).ok_or(Quality::Invalid)?;
            out.push((id, formatted(item.FmtValue)));
        }
        Ok(out)
    }
}
fn paths(group: &str, production: bool) -> Result<Vec<Spec>, Fault> {
    let mut list = specs(group);
    if production && group == "core" {
        let defaults = policy::policy(group)?.defaults;
        list.retain(|s| defaults.contains(&s.key));
    }
    if production && group == "gpu" {
        // Leave room for device totals before expanding per-process instances.
        list.sort_by_key(|s| !s.path.contains("GPU Adapter Memory"));
    }
    Ok(list)
}
impl Query {
    pub(super) fn new(group: &str, production: bool) -> Result<Self, Fault> {
        let mut handle = null_mut();
        let code = unsafe { PdhOpenQueryW(null(), 0, &mut handle) };
        if code != 0 {
            return Err(if error(code) == Quality::Denied {
                Fault::Denied
            } else {
                Fault::Failed
            });
        }
        let mut q = Self {
            handle,
            counters: vec![],
            previous: BTreeSet::new(),
        };
        for spec in paths(group, production)? {
            let mut h = null_mut();
            let code =
                unsafe { PdhAddEnglishCounterW(handle, wide(&spec.path).as_ptr(), 0, &mut h) };
            q.counters
                .push((spec, if code == 0 { Ok(h) } else { Err(error(code)) }));
        }
        Ok(q)
    }
    pub(super) fn read(&mut self, f: &mut Frame) -> Result<(), Fault> {
        // A cold formatted wildcard can return NO_DATA even for the instance
        // list. Prime once during discovery. Never publish that short interval.
        if self.previous.is_empty() {
            unsafe {
                PdhCollectQueryData(self.handle);
            }
            for _ in 0..10 {
                f.cancel.check()?;
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
        let before = tasks::file_time();
        let code = unsafe { PdhCollectQueryData(self.handle) };
        let mut seen = BTreeSet::new();
        let mut pids = BTreeMap::new();
        for (spec, counter) in &self.counters {
            f.cancel.check()?;
            let obj = spec.path[1..].split(['(', '\\']).next().unwrap();
            let wildcard = spec.path.contains("(*)");
            let result = counter.and_then(|h| {
                if code != 0 {
                    Err(error(code))
                } else {
                    values(h, wildcard)
                }
            });
            let rows = match result {
                Ok(v) if !v.is_empty() => v,
                other => {
                    let q = other.err().unwrap_or(Quality::Unavailable);
                    if q == Quality::Missing {
                        f.note("array_limit");
                    }
                    if let Some((prefix, suffix)) = spec.path.split_once('*') {
                        let q = if q == Quality::Gone {
                            Quality::Missing
                        } else {
                            q
                        };
                        if !f.discovering {
                            f.failed_arrays.push((prefix.into(), suffix.into(), q));
                            continue;
                        }
                    }
                    vec![("*".into(), Err(q))]
                }
            };
            let mut rows = rows;
            if let Some(pid) = f.pid.filter(|_| f.group == "gpu") {
                rows.retain(|(name, _)| gpu_pid(name).is_none_or(|id| id == pid));
            }
            let n = rows.len();
            if expensive(n, 1) || f.group == "gpu" {
                f.note("expensive_counter");
            }
            for (i, (instance, mut reading)) in rows.into_iter().enumerate() {
                if f.rows.len() >= f.limit {
                    f.note("series_limit");
                    f.omitted(n - i);
                    break;
                }
                if instance.len() > 220 || instance.chars().any(char::is_control) {
                    f.note("invalid_instance");
                    continue;
                }
                let path = spec.path.replace("(*)", &format!("({instance})"));
                let kind = match obj {
                    "Processor" | "Processor Information"
                        if instance.split(',').all(|s| s.parse::<u32>().is_ok()) =>
                    {
                        DeviceKind::LogicalProcessor
                    }
                    "PhysicalDisk" => DeviceKind::Storage,
                    "LogicalDisk" => DeviceKind::Volume,
                    "Energy Meter" | "Thermal Zone Information" => DeviceKind::Sensor,
                    "GPU Adapter Memory" | "GPU Process Memory" | "GPU Engine" => DeviceKind::Gpu,
                    _ => DeviceKind::System,
                };
                let mut key = spec.key.into();
                if let Some(pid) = gpu_pid(&instance) {
                    if f.production
                        && pids.len() >= policy::MAX_TASK_PROBES
                        && !pids.contains_key(&pid)
                    {
                        f.note("probe_limit");
                        f.omitted(1);
                        continue;
                    }
                    match *pids
                        .entry(pid)
                        .or_insert_with(|| tasks::identity(pid, before))
                    {
                        Ok(ticks) => {
                            f.task(pid, ticks, false);
                            key = format!("{}.{:016x}", spec.key, opaque(&path));
                        }
                        Err(q) => {
                            f.note(&format!("gpu_pid_{q:?}"));
                            if f.inaccessible.len() < f.limit {
                                f.inaccessible.insert(pid, q);
                            }
                            continue;
                        }
                    }
                } else {
                    let mut id = format!("pdh.{:016x}", opaque(&format!("{obj}/{instance}")));
                    if kind == DeviceKind::LogicalProcessor
                        && obj == "Processor Information"
                        && instance.contains(',')
                    {
                        id = format!("lp.{}", instance.replace(',', "."));
                    }
                    if matches!(kind, DeviceKind::Volume | DeviceKind::Storage) {
                        let mount = inventory::mount_key(&instance);
                        if kind == DeviceKind::Volume && mount.len() == 17 {
                            id = format!("volume{mount}");
                        } else if mount.len() <= 128 {
                            id.push_str(&mount);
                        } else {
                            id.push_str(&format!(".{:016x}", opaque(&mount)));
                        }
                    }
                    f.device(&id, kind);
                }
                let identity = format!("{}.{}", f.device, key);
                if spec.rate
                    && (f.interval == 0 || !self.previous.contains(&identity))
                    && matches!(reading, Ok(_) | Err(Quality::Invalid))
                {
                    reading = Err(Quality::Reset)
                }
                if matches!(reading, Ok(_) | Err(Quality::Reset)) {
                    seen.insert(identity);
                }
                let source = if spec.rate {
                    "PDH.PdhAddEnglishCounterW/PDH_FMT_DOUBLE (interval)"
                } else {
                    "PDH.PdhAddEnglishCounterW/PDH_FMT_DOUBLE"
                };
                f.source(
                    source,
                    if matches!(kind, DeviceKind::Sensor | DeviceKind::Gpu) {
                        Class::DriverReport
                    } else {
                        Class::OperatingSystem
                    },
                );
                f.put(&key, &path, spec.unit, Kind::Gauge, reading);
            }
        }
        self.previous = seen;
        Ok(())
    }
}
fn gpu_pid(instance: &str) -> Option<u32> {
    instance
        .strip_prefix("pid_")?
        .split('_')
        .next()?
        .parse()
        .ok()
}
fn expensive(instances: usize, counters: usize) -> bool {
    instances >= policy::LARGE_FAMILY
        || instances.max(1).saturating_mul(counters) >= policy::LARGE_EXPANSION
}
/// Private, on-demand PDH metadata. No CollectQueryData and no cartesian expansion.
pub fn explore(cancel: &Cancellation) -> Result<Json, Fault> {
    let mut selected = BTreeMap::new();
    for group in ["core", "disk", "gpu"] {
        let q = Query::new(group, false)?;
        for (spec, h) in &q.counters {
            if let Some((obj, key, t)) = h.ok().and_then(localized) {
                let tier = if group == "gpu" {
                    "expensive"
                } else if spec.path.contains("Energy Meter") || spec.path.contains("Thermal Zone") {
                    "experimental"
                } else {
                    "production"
                };
                selected.insert((obj,key),json!({"policy":tier,"group":group,"english":spec.path,"type":t,"unit":spec.unit,"interval":spec.rate}));
            }
        }
    }
    let (objects, _) = enumerate(None).map_err(|e| {
        if error(e) == Quality::Denied {
            Fault::Denied
        } else {
            Fault::Failed
        }
    })?;
    let mut families = Vec::new();
    let mut total = 0;
    let mut bytes = 0;
    let mut truncated = false;
    for object in objects {
        cancel.check()?;
        let row = match enumerate(Some(&object)) {
            Ok((counters, instances)) => {
                let expansion = instances.len().max(1).saturating_mul(counters.len());
                let high = expensive(instances.len(), counters.len())
                    || counters.iter().any(|name| {
                        selected
                            .get(&(object.clone(), name.clone()))
                            .is_some_and(|s| s["policy"] == "expensive")
                    });
                let items: Vec<_> = counters
                    .into_iter()
                    .map(|counter| {
                        let info = selected
                            .get(&(object.clone(), counter.clone()))
                            .cloned()
                            .unwrap_or_else(|| json!({"policy":"unclassified"}));
                        json!({"name":counter,"selection":info})
                    })
                    .collect();
                json!({"object":object,"counters":items,"instances":instances,"potential_combinations":expansion,"expensive":high})
            }
            Err(PDH_MORE_DATA) => {
                truncated = true;
                json!({"object":object,"policy":"omitted","reason":"enumeration_limit"})
            }
            Err(code) => json!({"object":object,"error":format!("{:?}",error(code)),"status":code,
                "policy":if error(code)==Quality::Denied{"privileged"}else{"unavailable"}}),
        };
        bytes += row.to_string().len() + 1;
        if bytes > MAX_FRAME - 4096 {
            truncated = true;
            break;
        }
        total += row["counters"].as_array().map_or(0, Vec::len);
        families.push(row);
    }
    Ok(
        json!({"source":"PDH/PERF_DETAIL_WIZARD","truncated":truncated,"counter_count":total,"families":families}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scaling_thresholds_are_localization_independent() {
        assert!(expensive(128, 1));
        assert!(expensive(64, 64));
        assert!(!expensive(3, 30));
        assert_eq!(strings(&[1; 1025]), Err(PDH_MORE_DATA));
    }
    #[test]
    fn localized_multisz_and_empty() {
        let data = wide("Prozessor\0磁盘\0");
        assert_eq!(strings(&data).unwrap(), ["Prozessor", "磁盘"]);
        assert!(strings(&[0, 0]).unwrap().is_empty());
    }
    #[test]
    fn rejects_invalid_names_and_status() {
        let b = [u64::MAX; 3];
        assert_eq!(name(&b, b.as_ptr().cast()), None);
        assert_eq!(name(&b, null()), None);
        assert_eq!(error(PDH_ACCESS_DENIED), Quality::Denied);
        assert_eq!(error(PDH_CSTATUS_NO_COUNTER), Quality::Unsupported);
        assert_eq!(error(PDH_CSTATUS_NO_INSTANCE), Quality::Gone);
        let v = PDH_FMT_COUNTERVALUE {
            CStatus: PDH_CSTATUS_INVALID_DATA,
            ..Default::default()
        };
        assert_eq!(formatted(v), Err(Quality::Invalid));
    }
    #[test]
    fn production_core_never_binds_wildcards_or_sensor_extensions() {
        let list = paths("core", true).unwrap();
        assert_eq!(list.len(), 6);
        for s in list {
            assert!(s.path.starts_with(r"\System\") || s.path.starts_with(r"\Memory\"));
            assert!(!s.path.contains('*'));
        }
    }
    #[test]
    fn opt_in_list_is_unique_and_bounded() {
        let paths: BTreeSet<_> = ["core", "disk", "gpu"]
            .into_iter()
            .flat_map(specs)
            .map(|s| s.path)
            .collect();
        assert_eq!(paths.len(), 45);
        assert!(!paths
            .iter()
            .any(|p| p.starts_with(r"\Thread(") || p.starts_with(r"\Process(")));
    }
}
