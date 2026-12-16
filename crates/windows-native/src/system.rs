use super::*;
use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::LocalFree,
    NetworkManagement::IpHelper::*,
    Networking::WinSock::{AF_INET, AF_INET6},
    System::{Power::*, ProcessStatus::*, SystemInformation::*},
};

fn busy(idle: u64, total: u64, previous_idle: u64, previous_total: u64) -> Reading {
    let dt = total
        .checked_sub(previous_total)
        .filter(|v| *v > 0)
        .ok_or(Quality::Reset)?;
    let di = idle
        .checked_sub(previous_idle)
        .filter(|v| *v <= dt)
        .ok_or(Quality::Reset)?;
    gauge(100.0 * (dt - di) as f64 / dt as f64)
}
pub fn cpu_busy(f: &mut Frame) {
    use windows_sys::Win32::{
        Foundation::FILETIME,
        System::Threading::{GetActiveProcessorGroupCount, GetSystemTimes},
    };
    f.device("system", DeviceKind::System);
    f.source("GetSystemTimes", Class::Derived);
    let value = (|| {
        if unsafe { GetActiveProcessorGroupCount() } != 1 {
            return Err(Quality::Unsupported);
        }
        let [mut idle, mut kernel, mut user] = [FILETIME::default(); 3];
        if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 {
            return Err(last_error());
        }
        let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
        let total = ticks(kernel)
            .checked_add(ticks(user))
            .ok_or(Quality::Invalid)?;
        let idle = ticks(idle);
        f.next.insert("idle".into(), idle);
        f.next.insert("total".into(), total);
        if f.interval == 0 {
            return Err(Quality::Reset);
        }
        busy(
            idle,
            total,
            *f.previous.get("idle").ok_or(Quality::Reset)?,
            *f.previous.get("total").ok_or(Quality::Reset)?,
        )
    })();
    f.put(
        "cpu_busy",
        "100 * (1 - delta IdleTime / delta (KernelTime + UserTime))",
        "%",
        Kind::Gauge,
        value,
    )
}
pub fn memory(f: &mut Frame) {
    f.device("memory", DeviceKind::Memory);
    let mut m = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    f.source("GlobalMemoryStatusEx", Class::OperatingSystem);
    let status = if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 {
        Err(last_error())
    } else {
        Ok(())
    };
    f.put(
        "load",
        "dwMemoryLoad",
        "%",
        Kind::Gauge,
        status.and_then(|_| gauge(m.dwMemoryLoad as f64)),
    );
    let mut p = PERFORMANCE_INFORMATION::default();
    let status = if unsafe {
        GetPerformanceInfo(&mut p, size_of::<PERFORMANCE_INFORMATION>() as u32)
    } == 0
    {
        Err(last_error())
    } else if p.PageSize == 0 {
        Err(Quality::Invalid)
    } else {
        Ok(())
    };
    f.source("GetPerformanceInfo", Class::OperatingSystem);
    for (name, pages) in [
        ("CommitTotal", p.CommitTotal),
        ("CommitLimit", p.CommitLimit),
        ("CommitPeak", p.CommitPeak),
        ("PhysicalTotal", p.PhysicalTotal),
        ("PhysicalAvailable", p.PhysicalAvailable),
        ("SystemCache", p.SystemCache),
        ("KernelTotal", p.KernelTotal),
        ("KernelPaged", p.KernelPaged),
        ("KernelNonpaged", p.KernelNonpaged),
    ] {
        f.put(
            name,
            name,
            "pages",
            Kind::Gauge,
            status.and_then(|_| gauge(pages as f64)),
        );
    }
    f.put(
        "page_size",
        "PageSize",
        "B",
        Kind::Gauge,
        status.and_then(|_| gauge(p.PageSize as f64)),
    );
    f.put(
        "handles",
        "HandleCount",
        "handles",
        Kind::Gauge,
        status.and_then(|_| gauge(p.HandleCount as f64)),
    );
    f.source("GetPerformanceInfo", Class::Derived);
    f.put(
        "commit_pressure",
        "100 * CommitTotal / CommitLimit",
        "%",
        Kind::Gauge,
        status.and_then(|_| gauge(100. * p.CommitTotal as f64 / p.CommitLimit as f64)),
    );
}
struct Interfaces(*mut MIB_IF_TABLE2);
impl Drop for Interfaces {
    fn drop(&mut self) {
        unsafe { FreeMibTable(self.0.cast()) }
    }
}
fn interface_id(row: &MIB_IF_ROW2) -> (String, bool) {
    let g = row.InterfaceGuid;
    if g.data1 == 0 && g.data2 == 0 && g.data3 == 0 && g.data4 == [0; 8] {
        (
            format!("if.{:016x}", unsafe { row.InterfaceLuid.Value }),
            false,
        )
    } else {
        let guid = format!(
            "{:08x}{:04x}{:04x}{:02x?}",
            g.data1, g.data2, g.data3, g.data4
        );
        (format!("if.guid.{:016x}", opaque(&guid)), true)
    }
}
pub fn network(f: &mut Frame) -> Result<(), Fault> {
    let mut p = null_mut();
    let code = unsafe { GetIfTable2(&mut p) };
    if code != 0 || p.is_null() {
        return Err(fault(win_error(code)));
    }
    let table = Interfaces(p);
    let n = unsafe { (*table.0).NumEntries as usize };
    // Reserve two sets of 20 protocol aggregates before admitting whole interfaces.
    let admitted = n.min(256).min(f.limit.saturating_sub(40) / 19);
    if n > admitted {
        f.note("interface_limit");
        f.omitted((n - admitted).saturating_mul(19).min(u32::MAX as usize));
    }
    let rows = unsafe { std::slice::from_raw_parts((*table.0).Table.as_ptr(), n.min(256)) };
    // Prefer live links. A changing ifIndex or OS table order must not reorder equal-priority devices.
    let mut ranked: Vec<_> = rows.iter().map(|row| (interface_id(row), row)).collect();
    ranked.sort_unstable_by(|((a, _), x), ((b, _), y)| {
        (x.OperStatus != 1, a).cmp(&(y.OperStatus != 1, b))
    });
    f.source("GetIfTable2/MIB_IF_ROW2", Class::OperatingSystem);
    for ((key, persistent), r) in ranked.into_iter().take(admitted) {
        f.cancel.check()?;
        f.device(&key, DeviceKind::Network);
        if persistent {
            if let Some(d) = f.devices.get_mut(&key) {
                d.anchor = Anchor::Persistent(key);
            }
        }
        for (key, value) in [
            ("OperStatus", r.OperStatus as u32),
            ("MediaConnectState", r.MediaConnectState as u32),
            ("Type", r.Type),
            ("InterfaceIndex", r.InterfaceIndex),
        ] {
            f.put(key, key, "code", Kind::Enumeration, en(value));
        }
        f.number("Mtu", "B", r.Mtu as f64);
        for (key, value) in [
            ("TransmitLinkSpeed", r.TransmitLinkSpeed),
            ("ReceiveLinkSpeed", r.ReceiveLinkSpeed),
        ] {
            f.put(
                key,
                key,
                "bit/s",
                Kind::Gauge,
                if value == u64::MAX {
                    Err(Quality::Unavailable)
                } else {
                    gauge(value as f64)
                },
            );
        }
        for (key, value, unit) in [
            ("InOctets", r.InOctets, "B"),
            ("OutOctets", r.OutOctets, "B"),
            ("InUcastPkts", r.InUcastPkts, "packets"),
            ("OutUcastPkts", r.OutUcastPkts, "packets"),
            ("InNUcastPkts", r.InNUcastPkts, "packets"),
            ("OutNUcastPkts", r.OutNUcastPkts, "packets"),
            ("InDiscards", r.InDiscards, "packets"),
            ("OutDiscards", r.OutDiscards, "packets"),
            ("InErrors", r.InErrors, "errors"),
            ("OutErrors", r.OutErrors, "errors"),
        ] {
            f.put(key, key, unit, cumulative(64), count(value))
        }
        f.rate(
            "rx",
            "delta InOctets / elapsed seconds",
            "B/s",
            r.InOctets,
            1e6,
        );
        f.rate(
            "tx",
            "delta OutOctets / elapsed seconds",
            "B/s",
            r.OutOctets,
            1e6,
        );
    }
    for (af, suffix) in [(AF_INET, "v4"), (AF_INET6, "v6")] {
        f.device(&format!("udp.{suffix}"), DeviceKind::Network);
        f.source("GetUdpStatisticsEx", Class::OperatingSystem);
        let mut udp = MIB_UDPSTATS::default();
        let status = unsafe { GetUdpStatisticsEx(&mut udp, af as u32) };
        let result = if status == 0 {
            Ok(())
        } else {
            Err(win_error(status))
        };
        for (name, value) in [
            ("dwInDatagrams", udp.dwInDatagrams),
            ("dwOutDatagrams", udp.dwOutDatagrams),
            ("dwInErrors", udp.dwInErrors),
            ("dwNoPorts", udp.dwNoPorts),
        ] {
            f.put(
                name,
                name,
                "datagrams",
                cumulative(32),
                result.and_then(|_| count(value.into())),
            );
        }
        f.put(
            "listeners",
            "dwNumAddrs",
            "entries",
            Kind::Gauge,
            result.and_then(|_| gauge(udp.dwNumAddrs as f64)),
        );
        f.device(&format!("tcpip.{suffix}"), DeviceKind::Network);
        f.source("GetTcpStatisticsEx", Class::OperatingSystem);
        let mut s = MIB_TCPSTATS_LH::default();
        let code = unsafe { GetTcpStatisticsEx(&mut s, af as u32) };
        let status = if code == 0 {
            Ok(())
        } else {
            Err(win_error(code))
        };
        f.put(
            "established",
            "dwCurrEstab",
            "connections",
            Kind::Gauge,
            status.and_then(|_| gauge(s.dwCurrEstab as f64)),
        );
        for (k, v) in [
            ("dwActiveOpens", s.dwActiveOpens),
            ("dwPassiveOpens", s.dwPassiveOpens),
            ("dwAttemptFails", s.dwAttemptFails),
            ("dwEstabResets", s.dwEstabResets),
            ("dwInSegs", s.dwInSegs),
            ("dwOutSegs", s.dwOutSegs),
            ("dwRetransSegs", s.dwRetransSegs),
            ("dwInErrs", s.dwInErrs),
            ("dwOutRsts", s.dwOutRsts),
        ] {
            f.put(
                k,
                k,
                "count",
                cumulative(32),
                status.and_then(|_| count(v.into())),
            );
        }
        f.source("GetIpStatisticsEx", Class::OperatingSystem);
        let mut ip = MIB_IPSTATS_LH::default();
        let code = unsafe { GetIpStatisticsEx(&mut ip, af as u32) };
        for (k, v) in [
            ("dwInReceives", ip.dwInReceives),
            ("dwInHdrErrors", ip.dwInHdrErrors),
            ("dwInDiscards", ip.dwInDiscards),
            ("dwOutRequests", ip.dwOutRequests),
            ("dwOutDiscards", ip.dwOutDiscards),
        ] {
            f.put(
                k,
                k,
                "datagrams",
                cumulative(32),
                if code == 0 {
                    count(v.into())
                } else {
                    Err(win_error(code))
                },
            );
        }
    }
    Ok(())
}
pub fn power(f: &mut Frame) {
    f.device("power", DeviceKind::System);
    f.source("GetSystemPowerStatus", Class::OperatingSystem);
    let mut p = SYSTEM_POWER_STATUS::default();
    let ok = if unsafe { GetSystemPowerStatus(&mut p) } == 0 {
        Err(last_error())
    } else {
        Ok(())
    };
    for (key, raw, value, max, unit) in [
        ("ac", "ACLineStatus", p.ACLineStatus, 1, "0/1"),
        (
            "charge",
            "BatteryLifePercent",
            p.BatteryLifePercent,
            100,
            "%",
        ),
        ("flags", "BatteryFlag", p.BatteryFlag, 254, "mask"),
        ("saver", "SystemStatusFlag", p.SystemStatusFlag, 1, "0/1"),
    ] {
        f.put(
            key,
            raw,
            unit,
            Kind::Gauge,
            ok.and_then(|_| {
                if value > max {
                    Err(Quality::Unavailable)
                } else {
                    gauge(value as f64)
                }
            }),
        );
    }
    f.source("PowerGetActiveScheme", Class::OperatingSystem);
    let mut guid = null_mut();
    let code = unsafe { PowerGetActiveScheme(null_mut(), &mut guid) };
    let plan = if code == 0 && !guid.is_null() {
        let g = unsafe { *guid };
        unsafe { LocalFree(guid.cast()) };
        en(format!(
            "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{}",
            g.data1,
            g.data2,
            g.data3,
            g.data4[0],
            g.data4[1],
            g.data4[2..]
                .iter()
                .map(|n| format!("{n:02x}"))
                .collect::<String>()
        ))
    } else {
        Err(win_error(code))
    };
    f.put(
        "plan",
        "active policy GUID",
        "GUID",
        Kind::Enumeration,
        plan,
    );
    f.device("battery.aggregate", DeviceKind::Battery);
    f.source(
        "CallNtPowerInformation/SystemBatteryState",
        Class::FirmwareEstimate,
    );
    let mut b = SYSTEM_BATTERY_STATE::default();
    let code = unsafe {
        CallNtPowerInformation(
            SystemBatteryState,
            std::ptr::null(),
            0,
            (&mut b as *mut SYSTEM_BATTERY_STATE).cast(),
            size_of::<SYSTEM_BATTERY_STATE>() as u32,
        )
    };
    let present = match code {
        0 => Ok(Value::Boolean(b.BatteryPresent)),
        -1073741790 => Err(Quality::Denied),
        _ => Err(Quality::Failed),
    };
    f.put(
        "present",
        "BatteryPresent",
        "bool",
        Kind::Boolean,
        present.clone(),
    );
    let status = present.and(if b.BatteryPresent {
        Ok(())
    } else {
        Err(Quality::Unavailable)
    });
    for (k, v, unit) in [
        ("MaxCapacity", b.MaxCapacity, "mWh"),
        ("RemainingCapacity", b.RemainingCapacity, "mWh"),
        ("EstimatedTime", b.EstimatedTime, "s"),
    ] {
        f.put(
            k,
            k,
            unit,
            Kind::Gauge,
            status.and_then(|_| {
                if v == u32::MAX {
                    Err(Quality::Unavailable)
                } else {
                    gauge(v as f64)
                }
            }),
        );
    }
    for (k, v) in [("Charging", b.Charging), ("Discharging", b.Discharging)] {
        f.put(
            k,
            k,
            "bool",
            Kind::Boolean,
            status.map(|_| Value::Boolean(v)),
        )
    }
    f.put(
        "rate",
        "Rate (signed, negative on discharge)",
        "mW",
        Kind::Gauge,
        status.and_then(|_| {
            if b.Rate == 0x80000000 {
                Err(Quality::Unavailable)
            } else {
                gauge(b.Rate as i32 as f64)
            }
        }),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kernel_time_already_includes_idle_time() {
        assert_eq!(busy(15, 120, 10, 100), Ok(Value::Gauge(75.0)));
        for (idle, total) in [(15, 100), (9, 120), (31, 120), (12, 90)] {
            assert_eq!(busy(idle, total, 10, 100), Err(Quality::Reset));
        }
    }
    #[test]
    fn interface_index_is_never_an_anchor() {
        let mut row = MIB_IF_ROW2::default();
        assert!(!interface_id(&row).1);
        row.InterfaceGuid.data1 = 7;
        let key = interface_id(&row);
        assert!(key.1);
        row.InterfaceIndex = 99;
        assert_eq!(key, interface_id(&row));
        row.InterfaceGuid.data1 = 8;
        assert_ne!(key, interface_id(&row));
    }
}
