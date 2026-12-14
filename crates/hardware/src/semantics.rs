//! Provider reports are separate from validated physical locations.
pub const DISTINCT: &[&str] = &[
    "cpu.temperature.die",
    "cpu.temperature.package",
    "cpu.temperature.core",
    "cpu.temperature.tctl_tdie.report",
    "cpu.temperature.die_average.report",
    "cpu.temperature.ccd_tdie.report",
    "cpu.temperature.soc.report",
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
    let model = |prefix| {
        group
            .strip_prefix(prefix)
            .and_then(|rest| rest.split_once("]: "))
            .filter(|(i, name)| index(i) && !name.trim().is_empty())
            .map(|(_, name)| name)
    };
    let processor = model("CPU [#");
    let cpu = processor.is_some();
    let gpu = ["GPU [#", "iGPU [#", "dGPU [#"]
        .into_iter()
        .any(|prefix| model(prefix).is_some());
    let amd = processor.is_some_and(|s| s.starts_with("AMD Ryzen ") && s.ends_with(": Enhanced"));
    // The AI 7 350 uses both Zen5 and Zen5c. Strip only for lookup, never
    // from the original name or identity. Keep the core and SMT indices.
    let clock_name = if processor.is_some_and(|s| s.starts_with("AMD Ryzen ")) {
        name.strip_prefix("Zen5 ")
            .or_else(|| name.strip_prefix("Zen5c "))
            .unwrap_or(name)
    } else {
        name
    };
    match (ty, unit, name) {
        (1, "°C", "CPU (Tctl/Tdie)") if amd => return "cpu.temperature.tctl_tdie.report",
        (1, "°C", "CPU Die (average)") if amd => return "cpu.temperature.die_average.report",
        (1, "°C", "CPU SOC") if amd => return "cpu.temperature.soc.report",
        (1, "°C", s) if amd && s.strip_prefix("Core").is_some_and(index) => {
            return "cpu.temperature.core.report"
        }
        (1, "°C", "L3 Cache") if amd => return "cpu.temperature.l3.report",
        (1, "°C", "CPU VDDCR_VDD VRM (SVI3 TFN)") if amd => return "vrm.temperature.vdd.report",
        (1, "°C", "CPU VDDCR_SOC VRM (SVI3 TFN)") if amd => return "vrm.temperature.soc.report",
        (1, "°C", "SPD Hub Temperature") if model("DDR5 DIMM [#").is_some() => {
            return "memory.temperature.spd_hub.report"
        }
        (1, "°C", s)
            if amd
                && s.strip_prefix("CPU CCD")
                    .and_then(|i| i.strip_suffix(" (Tdie)"))
                    .is_some_and(index) =>
        {
            return "cpu.temperature.ccd_tdie.report"
        }
        (1, "°C", "CPU Package") if cpu => return "cpu.temperature.package.report",
        (1, "°C", "GPU Temperature") if gpu => return "gpu.temperature.core.report",
        (1, "°C", "GPU Thermal Limit") if gpu => return "gpu.limit.thermal_celsius.report",
        (1, "°C", "GPU Hot Spot Temperature") if gpu => return "gpu.temperature.hotspot.report",
        (1, "°C", "GPU Memory Junction Temperature") if gpu => {
            return "memory.temperature.junction.report"
        }
        (5, "W", "CPU Package Power") if cpu => return "cpu.power.package.report",
        (5, "W", s) if amd && core_field(s, " Power") => return "cpu.power.core.report",
        (5, "W", "CPU Core Power (SVI3 TFN)") if amd => return "cpu.power.cores.report",
        (5, "W", "CPU SoC Power (SVI3 TFN)") if amd => return "cpu.power.soc.report",
        (5, "W", "CPU PPT") if amd => return "cpu.ppt.report",
        (5, "W", "APU STAPM") if amd => return "apu.stapm.report",
        (7, "%", "APU STAPM Limit") if amd => return "apu.limit.stapm.percent.report",
        (6, "MHz", "Frequency Limit - Global") if amd => return "cpu.limit.frequency.report",
        (4, "A", "CPU TDC") if amd => return "cpu.tdc.report",
        (4, "A", "CPU EDC") if amd => return "cpu.edc.report",
        (7, "%", "CPU PPT Limit") if amd => return "cpu.limit.ppt.percent.report",
        (7, "%", "CPU PPT FAST Limit") if amd => return "cpu.limit.ppt_fast.percent.report",
        (7, "%", "CPU PPT SLOW Limit") if amd => return "cpu.limit.ppt_slow.percent.report",
        (7, "%", "CPU TDC Limit") if amd => return "cpu.limit.tdc.percent.report",
        (7, "%", "CPU EDC Limit") if amd => return "cpu.limit.edc.percent.report",
        (7, "%", "Thermal Limit") if amd => return "cpu.limit.thermal.percent.report",
        (8, "Yes/No", "Thermal Throttling (HTC)") if amd => return "cpu.throttling.htc.report",
        (8, "Yes/No", "Thermal Throttling (PROCHOT CPU)") if amd => {
            return "cpu.throttling.prochot_cpu.report"
        }
        (8, "Yes/No", "Thermal Throttling (PROCHOT EXT)") if amd => {
            return "cpu.throttling.prochot_ext.report"
        }
        (6, "MHz", "Average Effective Clock") if cpu => {
            return "cpu.clock.effective_average.report"
        }
        (6, "MHz", "Infinity Fabric Clock (FCLK)") if amd => return "cpu.clock.fabric.report",
        (6, "MHz", "Memory Controller Clock (UCLK)") if amd => {
            return "cpu.clock.memory_controller.report"
        }
        (1, "°C", s) if cpu && core_field(s, "") => return "cpu.temperature.core.report",
        (6, "MHz", _)
            if cpu
                && clock_name
                    .strip_suffix(" Effective Clock")
                    .and_then(|v| v.split_once(" T"))
                    .is_some_and(|(core, thread)| core_field(core, "") && index(thread)) =>
        {
            return "cpu.clock.thread_effective.report"
        }
        (6, "MHz", s) if cpu && core_field(s, " Effective Clock") => {
            return "cpu.clock.effective.report"
        }
        (2, "V", _) if cpu && core_field(clock_name, " VID") => {
            return "cpu.voltage.vid.requested.report"
        }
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
fn index(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii_digit()) && s.parse::<u16>().is_ok()
}
fn core_field(name: &str, suffix: &str) -> bool {
    name.strip_prefix("Core ")
        .and_then(|s| s.strip_suffix(suffix))
        .is_some_and(index)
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
