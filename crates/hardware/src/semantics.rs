//! Provider reports are separate from validated physical locations.
pub const DISTINCT: &[&str] = &[
    "cpu.temperature.die",
    "cpu.temperature.package",
    "cpu.temperature.core",
    "cpu.temperature.tctl_tdie.report",
    "cpu.temperature.die_average.report",
    "acpi.temperature.zone",
    "gpu.temperature.core",
    "gpu.temperature.hotspot",
    "memory.temperature.junction",
    "electrical.voltage.physical",
    "electrical.voltage.firmware_estimate",
    "cpu.voltage.vid.requested",
    "cpu.clock.requested",
    "cpu.clock.effective",
    "cpu.power.package",
    "platform.power.total",
];
pub(crate) fn sm2(ty: usize, group: &str, name: &str, unit: &str) -> &'static str {
    // Only the original provider group and typed original label are considered.
    // No portable reading-ID guarantee. These remain non-comparable provider claims.
    let cpu = group.starts_with("CPU [#") && group.contains("]: ");
    let gpu = group.starts_with("GPU [#") && group.contains("]: ");
    let amd = cpu && group.contains("]: AMD Ryzen") && group.ends_with(": Enhanced");
    match (ty, unit, name) {
        (1, "°C", "CPU (Tctl/Tdie)") if amd => return "cpu.temperature.tctl_tdie.report",
        (1, "°C", "CPU Die (average)") if amd => return "cpu.temperature.die_average.report",
        (1, "°C", "CPU Package") if cpu => return "cpu.temperature.package.report",
        (1, "°C", "GPU Temperature") if gpu => return "gpu.temperature.core.report",
        (1, "°C", "GPU Hot Spot Temperature") if gpu => return "gpu.temperature.hotspot.report",
        (1, "°C", "GPU Memory Junction Temperature") if gpu => {
            return "memory.temperature.junction.report"
        }
        (5, "W", "CPU Package Power") if cpu => return "cpu.power.package.report",
        (5, "W", "CPU Core Power (SVI3 TFN)") if amd => return "cpu.power.cores.report",
        (5, "W", "CPU SoC Power (SVI3 TFN)") if amd => return "cpu.power.soc.report",
        (5, "W", "CPU PPT") if amd => return "cpu.ppt.report",
        (4, "A", "CPU TDC") if amd => return "cpu.tdc.report",
        (4, "A", "CPU EDC") if amd => return "cpu.edc.report",
        (6, "MHz", "Average Effective Clock") if cpu => {
            return "cpu.clock.effective_average.report"
        }
        (6, "MHz", "Infinity Fabric Clock (FCLK)") if amd => return "cpu.clock.fabric.report",
        (6, "MHz", "Memory Controller Clock (UCLK)") if amd => {
            return "cpu.clock.memory_controller.report"
        }
        (1, "°C", s) if cpu && core_field(s, "") => return "cpu.temperature.core.report",
        (6, "MHz", s) if cpu && core_field(s, " Effective Clock") => {
            return "cpu.clock.effective.report"
        }
        (2, "V", s) if cpu && core_field(s, " VID") => return "cpu.voltage.vid.requested.report",
        _ => (),
    }
    match ty {
        1 => "vendor.temperature",
        2 => "vendor.voltage",
        3 => "vendor.fan",
        4 => "vendor.current",
        5 => "vendor.power",
        6 => "vendor.clock",
        7 => "vendor.usage",
        _ => "vendor.unknown",
    }
}
fn core_field(name: &str, suffix: &str) -> bool {
    name.strip_prefix("Core ")
        .and_then(|s| s.strip_suffix(suffix))
        .is_some_and(|i| i.parse::<u16>().is_ok())
}
pub(crate) fn libre(hardware: &str, id: &str, ty: &str, name: &str) -> &'static str {
    if hardware == "Cpu"
        && id.starts_with("/amdcpu/")
        && ty == "Temperature"
        && id.ends_with("/temperature/2")
        && name == "Core (Tctl/Tdie)"
    {
        "cpu.temperature.tctl_tdie.report"
    } else {
        "vendor.libre"
    }
}
