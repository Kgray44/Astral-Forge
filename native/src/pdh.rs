use crate::metrics::{Batch, Quality, Reading};
use std::{
    collections::BTreeMap,
    ptr::{null, null_mut},
};
use windows_sys::Win32::Storage::FileSystem::GetVolumeNameForVolumeMountPointW;
use windows_sys::Win32::System::{Performance::*, SystemInformation::*};

// A Windows disk ordinal can be reused. Include a pseudonym for the mounted
// volume set in device identity; never retain the volume GUIDs themselves.
fn disk_identity(instance: &str, run: u64) -> (String, String) {
    let mut letters = Vec::new();
    let mut hash = 14695981039346656037u64;
    for letter in instance.split_whitespace().skip(1) {
        if letter.len() != 2
            || !letter.ends_with(':')
            || !letter.as_bytes()[0].is_ascii_alphabetic()
        {
            continue;
        }
        let root: Vec<_> = format!("{letter}\\").encode_utf16().chain([0]).collect();
        let mut buf = [0u16; 64];
        if unsafe { GetVolumeNameForVolumeMountPointW(root.as_ptr(), buf.as_mut_ptr(), 64) } != 0 {
            for c in buf {
                hash = (hash ^ c as u64).wrapping_mul(1099511628211)
            }
            letters.push(letter);
        }
    }
    if letters.is_empty() {
        (format!("run{run}"), String::new())
    } else {
        (format!("{hash:016x}"), letters.join(" "))
    }
}

fn error(code: u32) -> Quality {
    match code {
        PDH_ACCESS_DENIED | 5 => Quality::Denied,
        PDH_CSTATUS_NO_COUNTER | PDH_CSTATUS_NO_OBJECT => Quality::Unsupported,
        _ => Quality::Missing,
    }
}
type Values = BTreeMap<String, Reading>;
struct Query(PDH_HQUERY);
impl Drop for Query {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                PdhCloseQuery(self.0);
            }
        }
    }
}
pub struct Pdh {
    query: Query,
    counters: Vec<Result<PDH_HCOUNTER, Quality>>,
    cores: BTreeMap<String, usize>,
}
const PATHS: [&str; 9] = [
    r"\Processor Information(*)\% Processor Time",
    r"\Processor Information(*)\Processor Frequency",
    r"\Energy Meter(*)\Power",
    r"\Thermal Zone Information(*)\High Precision Temperature",
    r"\Thermal Zone Information(*)\% Passive Limit",
    r"\Thermal Zone Information(*)\Throttle Reasons",
    r"\PhysicalDisk(*)\Disk Read Bytes/sec",
    r"\PhysicalDisk(*)\Disk Write Bytes/sec",
    r"\PhysicalDisk(*)\Current Disk Queue Length",
];
fn topology() -> BTreeMap<String, usize> {
    let mut map = BTreeMap::new();
    let mut bytes = 0;
    unsafe {
        GetLogicalProcessorInformation(null_mut(), &mut bytes);
        if bytes == 0 || bytes > 1024 * 1024 {
            return map;
        }
        let mut info = vec![
            SYSTEM_LOGICAL_PROCESSOR_INFORMATION::default();
            bytes as usize / size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION>()
        ];
        if GetLogicalProcessorInformation(info.as_mut_ptr(), &mut bytes) != 0 {
            for (idx, core) in info
                .iter()
                .filter(|r| r.Relationship == RelationProcessorCore)
                .enumerate()
            {
                for bit in 0..usize::BITS {
                    if core.ProcessorMask & (1usize << bit) != 0 {
                        map.insert(format!("0,{bit}"), idx);
                    }
                }
            }
        }
    }
    map
}
fn values(h: PDH_HCOUNTER) -> Result<Values, Quality> {
    let (mut bytes, mut count) = (0, 0);
    unsafe {
        let result =
            PdhGetFormattedCounterArrayW(h, PDH_FMT_DOUBLE, &mut bytes, &mut count, null_mut());
        if result != PDH_MORE_DATA || bytes > 1024 * 1024 || bytes == 0 {
            return Err(error(result));
        }
        // The array and its UTF-16 names share one PDH-owned layout in our aligned buffer.
        let mut buffer = vec![0u64; (bytes as usize).div_ceil(8)];
        let ptr = buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        let result = PdhGetFormattedCounterArrayW(h, PDH_FMT_DOUBLE, &mut bytes, &mut count, ptr);
        if result != 0
            || count as usize > buffer.len() * 8 / size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()
        {
            return Err(error(result));
        }
        let mut out = Values::new();
        for item in std::slice::from_raw_parts(ptr, count as usize) {
            let start = item.szName as usize;
            let end = buffer.as_ptr() as usize + buffer.len() * 8;
            if start < ptr as usize || start >= end || start % 2 != 0 {
                continue;
            }
            let name = std::slice::from_raw_parts(item.szName, ((end - start) / 2).min(256));
            let name = String::from_utf16_lossy(
                &name[..name.iter().position(|x| *x == 0).unwrap_or(name.len())],
            );
            let v = item.FmtValue;
            out.insert(
                name,
                if v.CStatus <= 1 {
                    Ok(v.Anonymous.doubleValue)
                } else {
                    Err(error(v.CStatus))
                },
            );
        }
        Ok(out)
    }
}
impl Pdh {
    pub fn new() -> Self {
        let mut query = Query(null_mut());
        let status = unsafe { PdhOpenQueryW(null(), 0, &mut query.0) };
        let counters = PATHS
            .iter()
            .map(|path| {
                if status != 0 {
                    return Err(error(status));
                }
                let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
                let mut counter = null_mut();
                let code =
                    unsafe { PdhAddEnglishCounterW(query.0, wide.as_ptr(), 0, &mut counter) };
                if code == 0 {
                    Ok(counter)
                } else {
                    Err(error(code))
                }
            })
            .collect();
        if status == 0 {
            unsafe {
                PdhCollectQueryData(query.0);
            }
        }
        Self {
            query,
            counters,
            cores: topology(),
        }
    }
    pub fn sample(&self, b: &mut Batch) {
        let code = if self.query.0.is_null() {
            PDH_CSTATUS_NO_OBJECT
        } else {
            unsafe { PdhCollectQueryData(self.query.0) }
        };
        let rows: Vec<_> = self
            .counters
            .iter()
            .map(|c| {
                c.and_then(|h| {
                    if code == 0 {
                        values(h)
                    } else {
                        Err(error(code))
                    }
                })
            })
            .collect();
        let get = |i: usize, key: &str| -> Reading {
            let row = rows[i].as_ref().map_err(|q| *q)?;
            row.iter()
                .find(|(n, _)| n.eq_ignore_ascii_case(key))
                .map(|(_, v)| *v)
                .unwrap_or(Err(Quality::Missing))
        };
        let rate = |v: Reading| {
            if b.gap && v.is_ok() {
                Err(Quality::Reset)
            } else {
                v
            }
        };
        let first = b.gap;
        let busy = rate(get(0, "_Total"));
        let src = "Windows PDH";
        b.put("busy", "Processor time", "cpu", "%", src, busy);
        b.put(
            "mhz",
            "Reported frequency",
            "cpu",
            "MHz",
            src,
            get(1, "_Total"),
        );
        if let Ok(cpu) = &rows[0] {
            for (id, &load) in cpu.iter().take(512) {
                if !id.split(',').all(|n| n.parse::<usize>().is_ok()) {
                    continue;
                }
                let label = self
                    .cores
                    .get(id)
                    .map(|i| format!("Core {i}"))
                    .unwrap_or("Processor".into());
                b.put(
                    &format!("lp.{id}"),
                    &format!("{label} · LP {id}"),
                    "cpu",
                    "%",
                    src,
                    if first { Err(Quality::Reset) } else { load },
                );
            }
        }
        for (id, instance, device) in [
            ("cpuW", "CPU", "cpu"),
            ("apuW", "Apu", "cpu"),
            ("systemW", "System", "unverified"),
            ("npuW", "NPU", "npu"),
            ("igpuW", "GPU", "unassigned"),
        ] {
            let key = format!("{instance} Power");
            b.put(id, &key, device, "W", src, get(2, &key).map(|v| v / 1000.));
        }
        let zone = rows[3]
            .as_ref()
            .ok()
            .filter(|v| v.len() == 1)
            .and_then(|v| v.keys().next())
            .map(String::as_str)
            .unwrap_or("");
        for (i, id, label, unit) in [
            (3, "zone", "Unmapped zone", "°C"),
            (4, "limit", "Passive limit", "%"),
            (5, "throttle", "Throttle flags", "mask"),
        ] {
            let device = format!("zone.{}", zone.rsplit('\\').next().unwrap_or(""));
            b.put(
                id,
                label,
                &device,
                unit,
                src,
                get(i, zone).map(|v| if i == 3 { v / 10. - 273.15 } else { v }),
            );
        }
        let mut identities = BTreeMap::new();
        let run = b.run;
        for (i, key, name) in [
            (6, "read", "Read"),
            (7, "write", "Write"),
            (8, "queue", "Queue depth"),
        ] {
            let mut disk = |id: &str, instance: &str| {
                let unit = if i == 8 { "requests" } else { "MiB/s" };
                let mut value = get(i, instance);
                if i != 8 {
                    value = if first && value.is_ok() {
                        Err(Quality::Reset)
                    } else {
                        value.map(|v| v / 1048576.)
                    }
                }
                let metric = if id == "storage" {
                    key.into()
                } else {
                    format!("{id}.{key}")
                };
                if id == "storage" {
                    b.put(&metric, name, id, unit, src, value);
                } else {
                    let (tag, volumes) = identities
                        .entry(instance.to_string())
                        .or_insert_with(|| disk_identity(instance, run));
                    b.put(
                        &metric,
                        &format!("{name} {volumes}"),
                        &format!("{id}.{tag}"),
                        unit,
                        src,
                        value,
                    );
                }
            };
            disk("storage", "_Total");
            if let Ok(devices) = &rows[i] {
                for instance in devices.keys().take(64) {
                    if let Some(n) = instance
                        .split_whitespace()
                        .next()
                        .and_then(|s| s.parse::<u32>().ok())
                    {
                        disk(&format!("disk.{n}"), instance);
                    }
                }
            }
        }
    }
}
#[test]
fn denied_and_unsupported() {
    assert_eq!(error(PDH_ACCESS_DENIED), Quality::Denied);
    assert_eq!(error(PDH_CSTATUS_NO_OBJECT), Quality::Unsupported);
}
