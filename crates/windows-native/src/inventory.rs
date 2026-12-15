//! Local CIM queries only. Never project serials, command lines or remote paths.
use super::*;
use std::ptr::{null, null_mut};
use windows::{
    core::{BSTR, PCWSTR},
    Win32::System::{Com::*, Variant::*, Wmi::*},
};
use windows_sys::Win32::{
    Devices::DeviceAndDriverInstallation::*,
    Storage::FileSystem::GetVolumeNameForVolumeMountPointW, System::SystemInformation::*,
};

pub fn mount_key(instance: &str) -> String {
    let mut key = String::new();
    for drive in instance.split_whitespace() {
        if drive.len() != 2 || !drive.ends_with(':') || !drive.as_bytes()[0].is_ascii_alphabetic() {
            continue;
        }
        let mut buf = [0; 64];
        if unsafe {
            GetVolumeNameForVolumeMountPointW(
                wide(&format!("{drive}\\")).as_ptr(),
                buf.as_mut_ptr(),
                64,
            )
        } != 0
        {
            key.push_str(&format!(
                ".{:016x}",
                opaque(&String::from_utf16_lossy(&buf))
            ));
        }
    }
    key
}
fn firmware(f: &mut Frame) {
    f.source("GetSystemFirmwareTable/RSMB", Class::DriverReport);
    let len = unsafe { GetSystemFirmwareTable(RSMB, 0, null_mut(), 0) };
    let value = if (8..=4 * 1024 * 1024).contains(&len) {
        let mut buf = vec![0; len as usize];
        if unsafe { GetSystemFirmwareTable(RSMB, 0, buf.as_mut_ptr(), len) } == len {
            en(format!("{}.{}", buf[1], buf[2]))
        } else {
            Err(Quality::Unavailable)
        }
    } else {
        Err(Quality::Unavailable)
    };
    f.put(
        "smbios",
        "SMBIOSMajorVersion.SMBIOSMinorVersion",
        "version",
        Kind::Enumeration,
        value,
    );
}
struct Devices(HDEVINFO);
impl Drop for Devices {
    fn drop(&mut self) {
        unsafe {
            SetupDiDestroyDeviceInfoList(self.0);
        }
    }
}
fn usb(f: &mut Frame) -> Result<(), Fault> {
    f.source("SetupDiGetClassDevsW/USB", Class::OperatingSystem);
    let handle = unsafe {
        SetupDiGetClassDevsW(
            null(),
            windows_sys::w!("USB"),
            null_mut(),
            DIGCF_ALLCLASSES | DIGCF_PRESENT,
        )
    };
    if handle == -1 {
        let err = last_error();
        f.put("usb", "present", "devices", Kind::Gauge, Err(err));
        return Ok(());
    }
    let list = Devices(handle);
    for i in 0..512 {
        f.cancel.check()?;
        let mut data = SP_DEVINFO_DATA {
            cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
            ..Default::default()
        };
        if unsafe { SetupDiEnumDeviceInfo(list.0, i, &mut data) } == 0 {
            let code = unsafe { GetLastError() };
            f.device("system", DeviceKind::System);
            f.put(
                "usb",
                "present",
                "devices",
                Kind::Gauge,
                if code == 259 {
                    gauge(i as f64)
                } else {
                    Err(win_error(code))
                },
            );
            return Ok(());
        }
        let mut buf = [0u16; 512];
        if unsafe { SetupDiGetDeviceInstanceIdW(list.0, &data, buf.as_mut_ptr(), 512, null_mut()) }
            == 0
        {
            f.note("usb_identity");
            continue;
        }
        f.device(
            &format!("usb.{:016x}", opaque(&String::from_utf16_lossy(&buf))),
            DeviceKind::System,
        );
        let mut desc = [0u16; 512];
        let result = if unsafe {
            SetupDiGetDeviceRegistryPropertyW(
                list.0,
                &data,
                SPDRP_DEVICEDESC,
                null_mut(),
                desc.as_mut_ptr().cast(),
                1024,
                null_mut(),
            )
        } == 0
        {
            Err(last_error())
        } else {
            en(String::from_utf16_lossy(
                &desc[..desc.iter().position(|v| *v == 0).unwrap_or(desc.len())],
            ))
        };
        f.put(
            "description",
            "SPDRP_DEVICEDESC",
            "text",
            Kind::Enumeration,
            result,
        );
    }
    f.note("usb_limit");
    Ok(())
}
fn wmi(e: windows::core::Error) -> Quality {
    match e.code().0 as u32 {
        0x80041003 => Quality::Denied,
        0x8004100e | 0x80041010 | 0x80041002 => Quality::Unsupported,
        n => win_error(n),
    }
}
fn property(o: &IWbemClassObject, key: &str) -> Result<String, Quality> {
    let mut v = VARIANT::default();
    unsafe { o.Get(PCWSTR(wide(key).as_ptr()), 0, &mut v, None, None) }.map_err(wmi)?;
    if matches!(v.vt(), VT_EMPTY | VT_NULL) {
        return Err(Quality::Unavailable);
    }
    let s = v.to_string().trim().to_owned();
    if s.is_empty() || s.len() > 300 || s.chars().any(char::is_control) {
        Err(Quality::Invalid)
    } else {
        Ok(s)
    }
}
fn unit(field: &str) -> Option<&'static str> {
    match field {
        "Size" | "SizeRemaining" | "Capacity" | "TotalPhysicalMemory" | "L2CacheSizeBytes" => {
            Some("B")
        }
        "FullChargedCapacity" | "DesignedCapacity" | "FullChargeCapacity" | "DesignCapacity" => {
            Some("mWh")
        }
        "ConfiguredClockSpeed" => Some("MHz"),
        "NumberOfCores" | "NumberOfLogicalProcessors" | "CycleCount" | "MaxNumberOfProcesses" => {
            Some("count")
        }
        _ => None,
    }
}
fn query(
    f: &mut Frame,
    svc: &IWbemServices,
    class: &str,
    fields: &str,
    kind: DeviceKind,
) -> Result<(), Quality> {
    let (table, filter) = class.split_once(' ').unwrap_or((class, ""));
    let projection = fields
        .split(',')
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>()
        .join(",");
    let sql = format!("SELECT {projection} FROM {table} {filter}");
    let items = unsafe {
        svc.ExecQuery(
            &"WQL".into(),
            &sql.into(),
            WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
            None,
        )
    }
    .map_err(wmi)?;
    for n in 0..256 {
        if f.cancel.check().is_err() {
            return Err(Quality::Unavailable);
        }
        let mut row = [None];
        let mut got = 0;
        let code = unsafe { items.Next(2000, &mut row, &mut got) };
        code.ok().map_err(wmi)?;
        if code.0 == WBEM_S_TIMEDOUT.0 {
            return Err(Quality::Unavailable);
        }
        let Some(obj) = row[0].take() else {
            return if n == 0 {
                Err(Quality::Unavailable)
            } else {
                Ok(())
            };
        };
        let mut keys = fields.split(',');
        let identity = keys.next().unwrap();
        let anchor = match table {
            "Win32_ComputerSystem" | "Win32_OperatingSystem" | "Win32_BIOS" => {
                "singleton".to_owned()
            }
            _ => property(&obj, identity)?,
        };
        let root_battery = table.starts_with("Battery");
        let id = format!(
            "{}.{:016x}",
            if root_battery { "battery.wmi" } else { table },
            opaque(&anchor)
        );
        f.device(&id, kind);
        for field in keys {
            let value = property(&obj, field);
            if field == "DriveLetter" {
                let letter = value
                    .and_then(|s| s.parse::<u8>().map_err(|_| Quality::Invalid))
                    .and_then(|v| {
                        if v.is_ascii_alphabetic() {
                            en(char::from(v))
                        } else {
                            Err(Quality::Unavailable)
                        }
                    });
                f.put(field, field, "char16", Kind::Enumeration, letter);
            } else if let Some(unit) = unit(field) {
                let numeric = value.and_then(|s| s.parse::<f64>().map_err(|_| Quality::Invalid));
                f.put(field, field, unit, Kind::Gauge, numeric.and_then(gauge))
            } else {
                f.put(field, field, "text", Kind::Enumeration, value.and_then(en))
            }
        }
    }
    f.note("cim_limit");
    Ok(())
}
fn topology(f: &mut Frame) -> Result<(), Quality> {
    f.source("GetSystemCpuSetInformation", Class::OperatingSystem);
    let mut bytes = 0;
    unsafe {
        GetSystemCpuSetInformation(null_mut(), 0, &mut bytes, null_mut(), 0);
    }
    if !(1..=1024 * 1024).contains(&bytes) {
        return Err(Quality::Unavailable);
    }
    let mut buf = vec![0u64; (bytes as usize).div_ceil(8)];
    if unsafe {
        GetSystemCpuSetInformation(buf.as_mut_ptr().cast(), bytes, &mut bytes, null_mut(), 0)
    } == 0
    {
        return Err(last_error());
    }
    let used = (bytes as usize).min(buf.len() * 8);
    let mut offset = 0;
    while offset < used {
        if used - offset < size_of::<SYSTEM_CPU_SET_INFORMATION>() {
            return Err(Quality::Invalid);
        }
        let row = unsafe {
            buf.as_ptr()
                .cast::<u8>()
                .add(offset)
                .cast::<SYSTEM_CPU_SET_INFORMATION>()
                .read_unaligned()
        };
        let len = row.Size as usize;
        if len < size_of::<SYSTEM_CPU_SET_INFORMATION>() || len > used - offset {
            return Err(Quality::Invalid);
        }
        offset += len;
        if row.Type != CpuSetInformation {
            continue;
        }
        let cpu = unsafe { row.Anonymous.CpuSet };
        f.device(
            &format!("lp.{}.{}", cpu.Group, cpu.LogicalProcessorIndex),
            DeviceKind::LogicalProcessor,
        );
        for (k, v) in [
            ("Id", cpu.Id),
            ("Group", cpu.Group.into()),
            ("CoreIndex", cpu.CoreIndex.into()),
            ("LogicalProcessorIndex", cpu.LogicalProcessorIndex.into()),
            ("LastLevelCacheIndex", cpu.LastLevelCacheIndex.into()),
            ("NumaNodeIndex", cpu.NumaNodeIndex.into()),
            ("EfficiencyClass", cpu.EfficiencyClass.into()),
        ] {
            f.put(k, k, "index", Kind::Enumeration, en(v));
        }
    }
    Ok(())
}
pub fn read(f: &mut Frame) -> Result<(), Fault> {
    firmware(f);
    if let Err(q) = topology(f) {
        f.put("topology", "CpuSet", "records", Kind::Gauge, Err(q))
    }
    f.device("system", DeviceKind::System);
    usb(f)?;
    let _apt = media::Apartment::new()?;
    let locator: IWbemLocator =
        unsafe { CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER) }
            .map_err(|e| fault(wmi(e)))?;
    let empty = BSTR::new();
    use DeviceKind::*;
    for (ns,classes) in [
        (r"ROOT\CIMV2",&[
            ("Win32_ComputerSystem","Model,Manufacturer,Model,TotalPhysicalMemory",System),
            ("Win32_BIOS","Name,SMBIOSBIOSVersion,Manufacturer,ReleaseDate",System),
            ("Win32_BaseBoard","Tag,Product,Manufacturer,Version",System),
            ("Win32_OperatingSystem","BuildNumber,Caption,BuildNumber,OSArchitecture",System),
            ("Win32_Processor","DeviceID,Name,SocketDesignation,NumberOfCores,NumberOfLogicalProcessors,VirtualizationFirmwareEnabled",CpuPackage),
            ("Win32_PhysicalMemory","Tag,DeviceLocator,Capacity,ConfiguredClockSpeed,SMBIOSMemoryType,Manufacturer",Memory),
            ("Win32_Battery","DeviceID,DesignCapacity,FullChargeCapacity,Chemistry",Battery),
            ("Win32_PnPSignedDriver WHERE DeviceClass='DISPLAY' OR DeviceClass='NET' OR DeviceClass='COMPUTEACCELERATOR' OR DeviceClass='MEDIA' OR DeviceClass='DISKDRIVE' OR DeviceName LIKE '%NPU%'","DeviceID,DeviceName,DeviceClass,DriverVersion,DriverDate,IsSigned",System),
        ][..]),
        (r"ROOT\Microsoft\Windows\Storage",&[
            ("MSFT_PhysicalDisk","ObjectId,DeviceId,Model,FirmwareVersion,Size,BusType,MediaType,HealthStatus",Storage),
            ("MSFT_Disk","ObjectId,Number,Model,FirmwareVersion,Size,BusType,HealthStatus",Storage),
            ("MSFT_Partition","ObjectId,DiskNumber,PartitionNumber,DriveLetter,Size",Volume),
            ("MSFT_Volume","ObjectId,DriveLetter,FileSystem,Size,SizeRemaining,HealthStatus",Volume)
        ][..]),
        (r"ROOT\WMI",&[
            ("BatteryFullChargedCapacity","InstanceName,FullChargedCapacity",Battery),
            ("BatteryStaticData","InstanceName,DesignedCapacity",Battery),
            ("BatteryCycleCount","InstanceName,CycleCount",Battery)
        ][..])
    ]{
        f.cancel.check()?;
        let connection=unsafe{locator.ConnectServer(&ns.into(),&empty,&empty,&empty,128,&empty,None)}
            .and_then(|svc|{
                // Local WMI must impersonate the calling token, with no delegation.
                unsafe{CoSetProxyBlanket(&svc,10,0,PCWSTR::null(),RPC_C_AUTHN_LEVEL_CALL,RPC_C_IMP_LEVEL_IMPERSONATE,None,EOAC_NONE)}?;
                Ok(svc)
            }).map_err(wmi);
        for &(class,fields,kind) in classes{
            f.cancel.check()?;
            let table=class.split_whitespace().next().unwrap();
            f.source(&format!("CIM/{ns}/{table}"),if kind==Battery{Class::FirmwareEstimate}else{Class::DriverReport});
            if let Err(q)=connection.as_ref().map_err(|q|*q).and_then(|s|query(f,s,class,fields,kind)){
                f.device("system",System);
                f.put(table,table,"records",Kind::Gauge,Err(q));
            }
        }
    }
    // Join only within a battery instance and one acquisition. Do not use the
    // aggregate power manager MaxCapacity as a design-capacity substitute.
    let ids: Vec<_> = f
        .devices
        .keys()
        .filter(|k| k.starts_with("battery.wmi."))
        .cloned()
        .collect();
    for id in ids {
        f.device(&id, Battery);
        let field = |k: &str| match f.rows.get(&format!("{id}.{k}")) {
            Some(Ok(Value::Gauge(n))) if *n > 0. && *n < u32::MAX as f64 => Ok(*n),
            Some(Err(q)) => Err(*q),
            _ => Err(Quality::Unavailable),
        };
        let health =
            field("DesignedCapacity").and_then(|d| gauge(100. * field("FullChargedCapacity")? / d));
        f.source(
            "ROOT/WMI BatteryFullChargedCapacity + BatteryStaticData",
            Class::Derived,
        );
        f.put(
            "health",
            "100 * FullChargedCapacity / DesignedCapacity",
            "%",
            Kind::Gauge,
            health,
        );
    }
    Ok(())
}
