use super::*;
use serde_json::Value as Json;
fn string(v: &Json) -> Result<&str, Fault> {
    v.as_str().filter(|s| valid(s)).ok_or(Fault::Invalid)
}
fn unit(ty: &str) -> &'static str {
    match ty {
        "Voltage" => "V",
        "Current" => "A",
        "Clock" => "MHz",
        "Power" => "W",
        "Temperature" => "°C",
        "Load" | "Control" | "Level" | "Humidity" => "%",
        "Frequency" => "Hz",
        "Fan" => "RPM",
        "Flow" => "L/h",
        "Factor" => "1",
        "Data" => "GB",
        "SmallData" => "MB",
        "Throughput" => "B/s",
        "TimeSpan" => "s",
        "Timing" => "ns",
        "Energy" => "mWh",
        "Noise" => "dBA",
        "Conductivity" => "µS/cm",
        _ => "[unknown]",
    }
}
pub(crate) fn libre(json: &Json, boot: &str) -> Result<Snapshot, Fault> {
    let version = string(&json["version"])?;
    if !version.starts_with("0.9.6.") {
        return Err(Fault::Incompatible);
    }
    let mut out = Snapshot::new(Source::Libre, boot, version, "LibreHardwareMonitorLib");
    for row in json["nodes"].as_array().ok_or(Fault::Invalid)? {
        let id = string(&row["id"])?;
        let parent = row["parent"].as_str().ok_or(Fault::Invalid)?;
        if !parent.is_empty() && !out.catalog.devices.iter().any(|d| d.local_id == parent) {
            return Err(Fault::Invalid);
        }
        let hw = string(&row["kind"])?;
        let kind = match hw {
            "Cpu" => DeviceKind::CpuPackage,
            "Battery" => DeviceKind::Battery,
            "Memory" => DeviceKind::Memory,
            _ => DeviceKind::Sensor,
        };
        out.device(id, string(&row["name"])?, kind)?;
        for sensor in row["sensors"].as_array().ok_or(Fault::Invalid)? {
            let original = string(&sensor["id"])?;
            let name = string(&sensor["name"])?;
            let ty = string(&sensor["type"])?;
            let desc = format!("Libre {hw}, parent={parent}, type={ty}, GB and MB are binary");
            let value = match &sensor["value"] {
                Json::Null => Err(Quality::Missing),
                v => v.as_f64().map(Value::Gauge).ok_or(Quality::Invalid),
            };
            out.add(
                id,
                original,
                name,
                unit(ty),
                semantics::libre(hw, original, ty, name),
                &desc,
                Class::Unspecified,
                Kind::Gauge,
                value,
            )?;
        }
    }
    Ok(out)
}
