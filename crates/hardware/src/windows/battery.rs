use super::*;
use windows_sys::Win32::{Devices::DeviceAndDriverInstallation::*, System::Power::*};

fn interfaces(class: &windows_sys::core::GUID) -> Result<Vec<Vec<u16>>, Fault> {
    let mut paths = vec![0u16; 32768];
    if unsafe {
        CM_Get_Device_Interface_ListW(class, null(), paths.as_mut_ptr(), paths.len() as u32, 0)
    } != 0
    {
        return Err(Fault::Failed);
    }
    let mut result = vec![];
    for p in paths.split(|x| *x == 0).take_while(|s| !s.is_empty()) {
        if result.len() >= 128 {
            return Err(Fault::Exhausted);
        }
        result.push(p.iter().copied().chain([0]).collect());
    }
    Ok(result)
}
// Only used with POD input records and all-integer output records below.
fn query_battery<const N: usize>(
    h: &OwnedHandle,
    code: u32,
    input: &[u32],
) -> Result<[u32; N], Fault> {
    let mut result = [0u32; N];
    let mut n = 0;
    unsafe {
        if DeviceIoControl(
            h.as_raw_handle(),
            code,
            input.as_ptr().cast(),
            size_of_val(input) as u32,
            result.as_mut_ptr().cast(),
            size_of_val(&result) as u32,
            &mut n,
            null_mut(),
        ) == 0
        {
            return Err(error(GetLastError()));
        }
    }
    if n as usize != size_of_val(&result) {
        return Err(Fault::Invalid);
    }
    Ok(result)
}
fn read_one(s: &mut Snapshot, path: &[u16]) -> Result<(), Fault> {
    let h = handle(unsafe {
        CreateFileW(
            path.as_ptr(),
            GENERIC_READ,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            0,
            null_mut(),
        )
    })?;
    let [tag] = query_battery(&h, IOCTL_BATTERY_QUERY_TAG, &[0])?;
    if tag == 0 {
        return Err(Fault::Unavailable);
    }
    let info = query_battery::<9>(
        &h,
        IOCTL_BATTERY_QUERY_INFORMATION,
        &[tag, BatteryInformation as u32, 0],
    )?;
    let relative = info[0] & BATTERY_CAPACITY_RELATIVE != 0;
    let energy = if relative { "relative" } else { "mWh" };
    let rate = if relative { "relative/h" } else { "mW" };
    let id = opaque(format!("{path:?}/{tag}").as_bytes());
    s.device(&id, "Windows battery", DeviceKind::Battery)?;
    let status = query_battery::<4>(&h, IOCTL_BATTERY_QUERY_STATUS, &[tag, 0, 0, 0, 0]);
    let temp = query_battery::<1>(
        &h,
        IOCTL_BATTERY_QUERY_INFORMATION,
        &[tag, BatteryTemperature as u32, 0],
    );
    let convert = |res: Result<u32, Fault>| match res {
        Ok(u32::MAX) => Err(Quality::Unavailable),
        Ok(v) => Ok(Value::Gauge(v.into())),
        Err(Fault::Denied) => Err(Quality::Denied),
        Err(Fault::Unsupported) => Err(Quality::Unsupported),
        Err(_) => Err(Quality::Failed),
    };
    for (field, unit, value) in [
        ("DesignedCapacity", energy, convert(Ok(info[3]))),
        ("FullChargedCapacity", energy, convert(Ok(info[4]))),
        (
            "CycleCount",
            "cycles",
            if info[8] == 0 {
                Err(Quality::Unavailable)
            } else {
                convert(Ok(info[8]))
            },
        ),
        ("PowerState", "bitmask", convert(status.map(|r| r[0]))),
        ("Capacity", energy, convert(status.map(|r| r[1]))),
        ("Voltage", "mV", convert(status.map(|r| r[2]))),
        (
            "Rate",
            rate,
            match status.map(|r| r[3] as i32) {
                Ok(i32::MIN) => Err(Quality::Unavailable),
                Ok(v) => Ok(Value::Gauge(v.into())),
                Err(e) => convert(Err(e)),
            },
        ),
        ("BatteryTemperature", "0.1 K", convert(temp.map(|r| r[0]))),
    ] {
        s.add(
            &id,
            field,
            field,
            unit,
            "battery.windows",
            "Windows battery class, signed rate positive while charging",
            Class::DriverReport,
            Kind::Gauge,
            value,
        )?;
    }
    Ok(())
}
pub(super) fn collect(boot: &str, c: &Cancellation) -> Result<Snapshot, Fault> {
    let mut s = Snapshot::new(Source::Platform, boot, "poclass.1", "Windows battery class");
    for (name, class) in [
        ("fan_interfaces", GUID_DEVICE_FAN),
        ("zone_interfaces", GUID_DEVICE_THERMAL_ZONE),
        ("cooling_interfaces", GUID_DEVINTERFACE_THERMAL_COOLING),
        ("energy_interfaces", GUID_DEVICE_ENERGY_METER),
    ] {
        if let Ok(paths) = interfaces(&class) {
            s.diagnostics.insert(name.into(), paths.len() as u32);
        }
    }
    let mut failure = Fault::Unavailable;
    for path in interfaces(&GUID_DEVICE_BATTERY)? {
        c.check()?;
        if let Err(e) = read_one(&mut s, &path) {
            *s.diagnostics.entry(format!("battery_{e:?}")).or_default() += 1;
            failure = e;
        }
    }
    if s.data.is_empty() {
        return Err(failure);
    }
    Ok(s)
}
