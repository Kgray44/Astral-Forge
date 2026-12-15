use crate::{metrics::*, nvml, pdh::Pdh};
use std::{collections::BTreeMap, ptr::null_mut};
use windows_sys::Win32::{
    NetworkManagement::IpHelper::*,
    System::{Power::*, Registry::*, SystemInformation::*},
};

type Traffic = BTreeMap<u64, (u64, u64)>;

fn include_traffic(row: &MIB_IF_ROW2) -> bool {
    // netioapi.h declares FilterInterface as the second bit of the status byte.
    // NDIS filters can each repeat the adapter's octets. Virtual adapters are
    // still interfaces, so requiring HardwareInterface would be too restrictive.
    const FILTER_INTERFACE: u8 = 1 << 1;
    row.Type != MIB_IF_TYPE_LOOPBACK
        && row.InterfaceAndOperStatusFlags._bitfield & FILTER_INTERFACE == 0
}

fn traffic() -> Option<Traffic> {
    let mut table = null_mut();
    unsafe {
        if GetIfTable2(&mut table) != 0 || table.is_null() {
            return None;
        }
        let mut totals = Traffic::new();
        let rows =
            std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
        for r in rows {
            if include_traffic(r) {
                totals.insert(r.InterfaceLuid.Value, (r.InOctets, r.OutOctets));
            }
        }
        FreeMibTable(table.cast());
        Some(totals)
    }
}
fn delta(old: &Traffic, new: &Traffic, interval: u64) -> Result<(f64, f64), Quality> {
    if old.is_empty() || old.len() != new.len() || interval == 0 {
        return Err(Quality::Reset);
    }
    let mut sum = (0., 0.);
    for (key, (rx, tx)) in new {
        let (r, t) = old.get(key).ok_or(Quality::Reset)?;
        sum.0 += rx.checked_sub(*r).ok_or(Quality::Reset)? as f64;
        sum.1 += tx.checked_sub(*t).ok_or(Quality::Reset)? as f64;
    }
    let factor = 1000. / interval as f64 / 1048576.;
    Ok((sum.0 * factor, sum.1 * factor))
}
fn cpu_name() -> String {
    let mut name = [0u16; 128];
    let mut size = 256;
    let code = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            windows_sys::w!(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0"),
            windows_sys::w!("ProcessorNameString"),
            RRF_RT_REG_SZ,
            null_mut(),
            name.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if code == 0 {
        String::from_utf16_lossy(&name)
            .trim_matches('\0')
            .trim()
            .to_owned()
    } else {
        "Windows processor".into()
    }
}
pub struct Collector {
    clock: Clock,
    pdh: Pdh,
    nv: Result<nvml::Nvml, Quality>,
    nv_enabled: bool,
    prev: Option<Traffic>,
    cpu: String,
}
impl Collector {
    pub fn new() -> Self {
        Self::with_nvml(true)
    }
    pub(crate) fn with_nvml(nv_enabled: bool) -> Self {
        Self {
            clock: Clock::new(),
            pdh: Pdh::new(),
            nv: if nv_enabled {
                nvml::Nvml::load()
            } else {
                // No driver request was made. Reserve Denied for real access failures.
                Err(Quality::Missing)
            },
            nv_enabled,
            prev: None,
            cpu: cpu_name(),
        }
    }
    pub fn sample(&mut self) -> Batch {
        let b = self.clock.next(now(), ticks());
        self.read(b)
    }
    pub(crate) fn read(&mut self, mut b: Batch) -> Batch {
        b.cpu = self.cpu.clone();
        self.pdh.sample(&mut b);
        if self.nv_enabled && b.seq % 30 == 0 && self.nv.is_err() {
            self.nv = nvml::Nvml::load()
        }
        nvml::sample(&mut b, &self.nv);
        if !self.nv_enabled {
            b.gpu = "NVIDIA telemetry inactive".into();
            for metric in b.metrics.values_mut().filter(|m| m.source == "NVIDIA NVML") {
                metric.source = "NVIDIA NVML (inactive)".into();
            }
        }
        if b.seq % 60 == 0 && b.metrics["busy"].value.is_none() {
            self.pdh = Pdh::new()
        }
        for (k, name, device) in [
            ("igpu", "Integrated GPU load", "igpu"),
            ("npu", "Neural engine load", "npu"),
            ("die", "CPU die temperature", "cpu"),
            ("fan", "Fan speed", "cooling"),
        ] {
            b.put(
                k,
                name,
                device,
                match k {
                    "die" => "°C",
                    "fan" => "RPM",
                    _ => "%",
                },
                "No verified adapter",
                Err(Quality::Unsupported),
            )
        }
        let mut m = MEMORYSTATUSEX {
            dwLength: size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        let ok = unsafe { GlobalMemoryStatusEx(&mut m) } != 0 && m.ullTotalPhys > 0;
        for (k, name, unit, v) in [
            (
                "memory",
                "Physical memory in use",
                "%",
                100. * (1. - m.ullAvailPhys as f64 / m.ullTotalPhys as f64),
            ),
            ("total", "Usable", "MiB", m.ullTotalPhys as f64 / 1048576.),
            ("free", "Available", "MiB", m.ullAvailPhys as f64 / 1048576.),
        ] {
            b.put(
                k,
                name,
                "ram",
                unit,
                "GlobalMemoryStatusEx",
                ok.then_some(v).ok_or(Quality::Missing),
            )
        }
        b.derived("memory");
        let mut power = SYSTEM_POWER_STATUS::default();
        let ok = unsafe { GetSystemPowerStatus(&mut power) } != 0;
        b.put(
            "charge",
            "Battery charge",
            "battery",
            "%",
            "GetSystemPowerStatus",
            (ok && power.BatteryLifePercent <= 100)
                .then_some(power.BatteryLifePercent as f64)
                .ok_or(Quality::Missing),
        );
        b.put(
            "ac",
            "AC connected",
            "power",
            "0/1",
            "GetSystemPowerStatus",
            (ok && power.ACLineStatus <= 1)
                .then_some(power.ACLineStatus as f64)
                .ok_or(Quality::Missing),
        );
        let new = traffic();
        let rates = match (&self.prev, &new) {
            (Some(a), Some(c)) if !b.gap => delta(a, c, b.interval),
            (_, None) => Err(Quality::Missing),
            _ => Err(Quality::Reset),
        };
        self.prev = new;
        for (key, name, v) in [
            ("rx", "Receive", rates.map(|p| p.0)),
            ("tx", "Transmit", rates.map(|p| p.1)),
        ] {
            b.put(
                key,
                name,
                "network",
                "MiB/s",
                "GetIfTable2 (excluding loopback and filters)",
                v,
            );
            b.derived(key)
        }
        if ticks().saturating_sub(b.mono) > 2000 {
            b.gap = true;
            for m in b.metrics.values_mut() {
                if m.value.take().is_some() {
                    m.quality = Quality::Stale
                }
            }
        }
        b
    }
}
#[test]
fn exclude_ndis_copies_but_keep_virtual_interfaces() {
    let mut row = MIB_IF_ROW2 {
        Type: 6,
        ..Default::default()
    };
    for (flags, expected) in [(0, true), (1, true), (5, true), (2, false), (7, false)] {
        row.InterfaceAndOperStatusFlags._bitfield = flags;
        assert_eq!(include_traffic(&row), expected);
    }
    row.InterfaceAndOperStatusFlags._bitfield = 0;
    row.Type = MIB_IF_TYPE_LOOPBACK;
    assert!(!include_traffic(&row));
}

#[test]
fn interface_reset() {
    let old = Traffic::from([(1, (10, 20))]);
    assert_eq!(
        delta(&old, &Traffic::from([(1, (9, 20))]), 1000),
        Err(Quality::Reset)
    );
    assert_eq!(
        delta(&old, &Traffic::from([(2, (100, 200))]), 1000),
        Err(Quality::Reset)
    );
    assert_eq!(
        delta(&old, &Traffic::from([(1, (1048586, 20))]), 1000),
        Ok((1., 0.))
    );
}
