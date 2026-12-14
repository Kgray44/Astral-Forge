# T2 hardware discovery and operating limits

2026-12-14 · AF-001, AF-007, AF-010, AF-011, AF-012 · Windows x64 · [Run and integrate](../../crates/hardware/README.md)

## Activation follow-up · 2026-12-14 UTC

**Current disposition** — SM2 `Unavailable`. No identified CPU temperature for admission. The earlier provider matrix below records a separate session with the cooling-pad monitor running.

T2 incorporated main `f9ca5c8` after T0 landed. Phase 1 stopped its trial and T8 reserved the next window. T2 held the cooperating qualification and low-level mutexes. MythCool and HwMonitor64 were absent from the process and service checks. No second dedicated monitoring application was found. OEM GCC, GPU Power Gear, Gproc and AMD platform services remained. AMDRyzenMasterDriverV32, cpuz165 and HWiNFO_214 were loaded before launch. HWiNFO_215 was also running on the final check. Loaded drivers alone cannot establish polling or prove exclusive access. T2 made no service or driver configuration changes and left protections, cooling and tuning intact.

Signed HWiNFO64 8.48-5990 ran in full mode with System Summary and Active Clock visible. The local setting `SensorsSM=1` was present. No SM2 mutex or readable map appeared. The passive worker returned Unavailable, with no denial. The operator needs to click **Sensors** on the toolbar, leave **Sensor Status** open and verify **Shared Memory Support** in main Settings. [Tray settings](https://www.hwinfo.com/forum/threads/shared-memory-cannot-be-turned-back-on-free-version-file-not-found.7617/) also work in Sensors-only mode. [Non-Pro sharing](https://www.hwinfo.com/licenses/) stops at 12 hours and requires manual re-enablement. No entitlement inferred from the installed build.

| Domain | Good / series exposed | What was verified |
|---|---:|---|
| HWiNFO across all domains | 0 / 0 discovered | Zero groups and zero reading IDs accessible. Actual catalog size and capabilities unknown |
| CPU | 0 SM2 | No Tctl/Tdie, separate die, core, CCD, SoC, effective clock, package or core power, PPT/TDC/EDC, throttling or electrical/thermal limits validated |
| Motherboard, cooling, memory, platform, GPU and storage | 0 SM2 | No board, DIMM, RPM, GPU hotspot, memory junction or drive mapping. Interface counts below remain inventory only |
| Windows battery class | 7 / 8 | One pack. All seven earlier values repeated. Temperature still unsupported. The new T0 battery tape replayed exactly |
| Native NVMe, earlier capture only | 64 / 78 | Two devices including raw mirrors. No direct drive queries for this follow-up |

Across the two independent native captures there are three devices, 86 series and 71 populated series. No new SM2 measurement was obtained. Neither the inventory nor empty discovery implies unsupported silicon. No cross-provider agreement score is justified. The ACPI high precision temperature is a Windows thermal zone in tenths of kelvin converted by Phase 1. During the initial diagnostic brackets it spanned 76.05–84.05 °C while the NVIDIA driver reported 61–62 °C. An ensuing admission check read 87.05 °C and 62 °C respectively. The zone exceeded the 83 °C start threshold. It remains unidentified. These are different domains, with no CPU series to pair. Keep both safeguards.

### How to interpret a future SM2 catalog

These are tested parser rules. The reference laptop has yet to publish a corresponding row. [A mobile Ryzen catalog example](https://www.hwinfo.com/forum/threads/prometheus-adapter-for-hwinfo-grafana-dashboard.6281/page-11), [CCD naming examples](https://www.hwinfo.com/forum/threads/quick-question-about-a-single-ccx-ryzen.6901/) and [an independent SM2 type enumeration](https://github.com/layer07/HWHash/blob/main/HWHash.cs) inform the fixtures. None guarantees a matching type, location or label on this processor.

| Provider report | Display and interpretation |
|---|---|
| Combined Tctl/Tdie, die average, numbered CCD Tdie, core, SoC | Preserve five separate Celsius quantities. The combined report cannot be split into two measurements. The provider's die average is a distinct current quantity with its own historical average. SoC and CCD rows do not establish a whole-package reading |
| Core and logical-thread effective clocks | Keep thread indices in the original labels. Distinguish thread, core and provider-wide average MHz. No inference from requested clocks |
| Package power, single-core power, core rail and SoC rail | Preserve each W report independently. Overlapping domains preclude summation |
| PPT, TDC and EDC | Preserve W or A reports separately from percentage-of-limit rows. Keep fast and slow PPT limits distinct. No derivation of a configured wattage or amperage from percentages |
| Thermal limit and throttling | A percentage is separate from HTC, CPU PROCHOT and external PROCHOT indicators. Retain the Yes/No unit and provider values. A historical maximum does not imply current throttling. Preserve fractional summary values without converting them to flags |

Use original typed SM2 fields only. A malformed group index, unknown location, unexpected type or mismatched unit leaves the reading vendor-local. Retain the statistic suffix and device identity even when two taxonomy strings match. A matching label never changes safety admission.

### Follow-up verification

The [T10 procedure](../../crates/hardware/README.md#t10-handoff-and-private-qualification) specifies exclusive access, private capture and recovery. Local Windows debug formatting, Clippy with warnings denied, 21 tests and all binaries passed. A synthetic local Windows map exercised missing mutex, good, frozen at the 10 s boundary, map loss with surviving mutex, republish in a new generation, shutdown signature and provider stop. Other tests cover wall clock jitter through the live hub, typed Ryzen rows and fractional throttle history. An expired session and producer exit can both remove the mapping. Physical loss, reconnection, steady acquisition costs and the real 12-hour expiration remain unverified. Never renew sharing programmatically.

The private diagnostic receipts are `captures/pack2020.json` (battery), `captures/quiet2023.json` and `captures/quiet2030.json` (timing). Use the locked debug binaries and separate Phase 1 `lab.watch` pre/post checks with the machine lease, build check, AC, idle, temperature, power, fault, stop and reserve gates. For each start, time a fresh fixed leaf over Sentinel v1 stdio. Initialize, time Discover through decoding its response, sample all IDs on success, query Health and shut down. The leaf has a five-second watchdog. Use at least two seconds between SM2 attempts and five for battery. Three individually admitted absent-map requests took 140, 166 and 155 µs for discovery alone (mean 153.7, sample SD 13.1). From launch through health they took 221.0, 54.6 and 189.2 ms. Leaf peak working sets were 12,812–12,832 KiB. The last observation used 68306f2. The first two preceded the storage exclusion and poll projection changes. All failed at initial SM2 discovery, before any sample. One admitted battery read took 1.464 ms inside the worker, 2.227 ms with catalog IPC, 159.7 ms from launch through health. These are individual diagnostic observations only. A build interrupted the sequence. Later attempts encountered heat, active work or builds. No paired performance qualification or assertion of live SM2 overhead. A follow-up 60 s passive watch checked presence every two seconds and remained Unavailable. T2 released both mutexes at 20:31 UTC and notified T8 and Phase 1. HWiNFO remained open. Recheck external clearance before another session.

## Original discovery session

**Decision.** Use passive HWiNFO sharing when already available. Keep independent Windows storage and battery providers. Leave CPU thermal admission closed on the AERO X16. This machine returned no source-qualified CPU temperature in this session. Neither an ACPI zone nor an iGPU reading identifies a CPU die.

The T2 scope is a Sentinel v1 integration and local diagnostic. Main at intake was `5b12fe8`. The hardware implementation `1b02228` builds on T0 `0713d28`. Phase 1's millisecond batches, UI, PDH and NVML owners remain unchanged. The shipping collector still needs explicit T0 enrollment and owner acceptance.

## Compatibility and observed coverage

| Source or device | Local result | Interpretation and remaining qualification |
|---|---|---|
| Ryzen AI 7 350, family 1Ah model 60h stepping 0 | CPU identity observed via Win32_Processor and Windows processor identifier. No AMD monitoring SDK or uProf session | See AMD investigation below. No thermal headroom, throttling or effective-clock claims |
| HWiNFO64 8.48-5990 | Installed. No active SM2 map, including a 60 s passive watch. No HWiNFO launch | Synthetic legacy and extended records, including native mapping lifetime, validated. Live IDs, alias behavior, per-reading freshness and expiration still need a separate session |
| LibreHardwareMonitorLib | Absent at the approved location. MythCool had a running HwMonitor64 child. No concurrent engine started | Managed tree parser and worker failure paths tested separately. No physical library or driver claim |
| Radeon 860M, RTX 5070 Laptop, AMD NPU, 32 GB DDR5 and board sensors | Reference inventory in [First Light](first-light.md). T2 saw no independent chip, DIMM, board or rail readings | Preserve source-defined readings via SM2. Leave NVML, OS memory and GPU engine polling with existing providers. No NPU or board values inferred |
| Embedded controller and cooling | 1 ACPI thermal zone, 27 thermal cooling interfaces, 9 energy meters, 0 fan interfaces. Win32_Fan and Win32_TemperatureProbe empty, ACPI WMI denied, root/Hardware NumericSensor failed | Interface counts do not establish fan count, RPM, CPU attribution or watts. No verified OEM sensor API. T1 and Phase 1 own zone and energy counters. No direct EC, SMBus, I/O port or model-specific register reader |
| Battery | Windows battery-class tag, information and status queries succeeded, temperature unsupported | 76,088 mWh design, 59,439 mWh full, 59,408 mWh remaining, 17,405 mV, 134 cycles, power state 1 and signed rate 0 mW. WMI also returned 134 cycles and 59,439 mWh full. BatteryStaticData failed. No discharge trial |
| Two NVMe devices | Both Healthy via Get-PhysicalDisk. Both Get-StorageReliabilityCounter calls denied. Standard-user storage property queries returned both SMART logs | Independent of elevated CIM counters. Temperature-property fallback and non-NVMe hardware unverified |
| smartmontools | No smartctl on PATH. Optional offline ATA attribute importer | Preserves vendor strings, raw and normalized fields, thresholds and worst values. Synthetic JSON only. No device scan or live invocation |

The [battery status](https://learn.microsoft.com/en-us/windows/win32/power/battery-status-str) rate is signed. Capacity and rate use relative units when the driver requests them. Unknown sentinels and unsupported measurements remain null. [ACPI zone presence](https://learn.microsoft.com/en-us/windows-hardware/drivers/install/guid-device-thermal-zone) establishes a zone interface only.

### NVMe controller log 02h

Final supervised capture. PhysicalDrive numbers are temporary Windows labels. A hashed device key and boot anchor identify each source locally. Raw device identifiers stay out of evidence. Storage property queries request the 512-byte health page with asynchronous events retained, with zero data access on the device handle. No SMART command passthrough or disk workload. See [Windows protocol queries](https://learn.microsoft.com/en-us/windows/win32/fileio/working-with-nvme-devices) and [health log definitions](https://learn.microsoft.com/windows/win32/api/nvme/ns-nvme-nvme_health_info_log).

| Controller field | PhysicalDrive0 | PhysicalDrive1 |
|---|---:|---:|
| Composite temperature (K) | 309 | 310 |
| Additional sensors (K) | 328, 311 | unsupported |
| Critical warning mask | 0 | 0 |
| Spare / threshold (%) | 100 / 10 | 100 / 10 |
| Firmware life used (%) | 0 | 3 |
| Data units read | 81,173,866 | 292,601,077 |
| Data units written | 28,828,422 | 113,163,380 |
| Controller busy (min) | 1,739 | 4,735 |
| Power cycles | 7,262 | 36,884 |
| Power-on hours | 2,909 | 3,665 |
| Unsafe shutdown counter | 6,559 | 7,904 |
| Media errors | 0 | 0 |
| Error information log entries | 0 | 5,238 |
| Warning / critical temperature exposure (min) | 0 / 0 | 0 / 0 |

The large historical shutdown and error-log counts merit trend review. Controller counters do not identify an OS crash or establish media damage. No error-log contents were queried. Zero exposure does not establish threshold support. Each data unit represents a thousand 512-byte units, subject to NVMe rounding. The decoder also preserves host command totals, transition counts and thermal-management times. T0 v1 limits cumulative counts to 64 bits. The extra raw128 decimal field preserves every bit. Overflow invalidates the numeric projection. Never sum these two representations. Unsupported temperature slots remain null. Across both drives 64 of 78 series were populated, including 20 raw mirrors.

## AMD and sensor identity

AMD identifies [Krackan Point, FP8](https://www.amd.com/en/products/processors/laptop/ryzen/ai-300-series/amd-ryzen-ai-7-350.html). The [Ryzen Master Monitoring SDK](https://www.amd.com/en/developer/ryzen-master-monitoring-sdk.html) 3.1.1.5478 describes Windows 10/11 x64, a broad Ryzen/Threadripper family and one-second maximum polling frequency for GetCPUParameters. The [utility prerequisites](https://docs.amd.com/r/en-US/68886-ryzen-master-user-guide/Prerequisites) are separate from SDK support. Neither establishes this mobile SKU's eligibility. Treat SDK support as unconfirmed, with no automatic installation or load. No driver or BIOS workaround.

| Quantity | Supported investigation path | Local disposition |
|---|---|---|
| CPU thermal, per-core effective frequency, core and package power | [AMD uProf metrics](https://docs.amd.com/r/en-US/57368-uProf-user-guide/Metrics?contentId=S44Q3KhWg06QdhN55P00Hg) list 1Ah 60h–63h. Package temperature references Tctl, frequency is period-effective, power is estimated | Family match. Individual counters and Windows driver access unverified. uProf would require separate approved profiling |
| Temperature, voltage, average core voltage, PPT, TDC, EDC, effective speed, memory and fabric clocks and timings | Documented SDK functions above. Passive typed SM2 rows when exported | Unavailable this session. No mapping from requested VID to physical voltage, clock request to achieved rate or percent of a limit to amperes |
| SoC/core power, current rails, SVI estimates, thermal and power throttling flags | Preserve explicit vendor rows, source locations and units. [ADLX system metrics](https://gpuopen.com/manuals/adlx/adlx-sdk-references/adlx-interfaces/performance-monitoring/iadlxsystemmetrics/) alone do not identify a CPU die temperature | No usable readings here. Do not infer from platform meters, zone flags or GPU limits |

[Mapping rules](../../crates/hardware/src/semantics.rs) distinguish die, package, individual cores, combined Tctl/Tdie, die average, firmware zones, GPU core, hotspot and memory junction. Physical rail voltage, estimates and requests remain separate, as do platform and package power. SM2 classification needs typed data, original group, label and unit. Libre additionally checks hardware and sensor IDs for its AMD combined reading. Only report-level tags are assigned. These rows stay Unspecified for cross-source arbitration. A user alias, matching name, correlated trend or sensor number alone is insufficient. Leave unknown rows provider-local. Summaries have their own IDs and the provider's reset window.

## Provider licenses and version policy

- The installed HWiNFO manual, sections 11–13, describes external sensor access. The [interface forum](https://www.hwinfo.com/forum/forums/shared-memory-interface.13/), [version history](https://www.hwinfo.com/version-history/), [legacy reader](https://github.com/kallex/PromDapterHWiNFO/blob/master/HWiNFODataProvider/HWiNFOProvider.cs) and [extended layout observation](https://github.com/dranben/karen-hud/blob/main/docs/hwinfo-shared-memory.md) informed the parser. The full vendor header was unavailable for independent review. Only SM2 version 2 with tested revision/stride pairs is accepted. Tests cover a 44-byte common prefix, 48-byte extended header, 264/316 and 392/460-byte records, little-endian HWiS, ANSI originals and UTF-8 units. The additional polling word is diagnostic only. No promise of forward compatibility.
- [HWiNFO licensing](https://www.hwinfo.com/licenses/) and [license terms](https://www.hwinfo.com/files/license.pdf) require manual re-enablement after the non-Pro 12-hour sharing period. Never automate renewal. Personal use and commercial use have different rights. Commercial use beyond evaluation needs appropriate Engineer or Corporate rights. No embedding or bundling approval assumed. The [SDK is separately licensed](https://www.hwinfo.com/forum/threads/sdk.10694/). Ship no vendor software, headers or keys.
- [LibreHardwareMonitor 0.9.6](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/releases/tag/v0.9.6) has a [net472 build](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/v0.9.6/LibreHardwareMonitorLib/LibreHardwareMonitorLib.csproj). This worker targets Windows PowerShell 5.1. [Computer](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/v0.9.6/LibreHardwareMonitorLib/Hardware/Computer.cs) opens only selected groups here. [AMD CPU implementation](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/v0.9.6/LibreHardwareMonitorLib/Hardware/Cpu/Amd17Cpu.cs) can depend on privileged driver access including PawnIO. Some sensors may remain absent. No driver provisioning. [Memory group](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/v0.9.6/LibreHardwareMonitorLib/Hardware/Memory/MemoryGroup.cs) can enumerate SMBuses, so it stays disabled along with motherboard, controller, storage, GPU, PSU and network groups. Keep CPU and battery enumeration recursive. If distributing covered files, preserve notices and make covered source and modifications available per [MPL 2.0](https://www.mozilla.org/en-US/MPL/2.0/FAQ/). Review third-party and driver terms separately.
- No AMD binaries or commercial SDK redistribution. Review each applicable agreement before provisioning. [smartctl](https://www.smartmontools.org/static/doxygen/smartctl_8cpp_source.html) is GPL-2.0-or-later. Avoid redistribution and simultaneous polling by importing user-generated data only. No vendor source or binary is included.

## Safety, validation and cost

One T0 governor admits sources before discovery. Libre requires LowLevel approval and external clearance, shares exclusive keys with SM2 and storage, uses named locks, checks the map and known processes and runs a managed child with an 8 s deadline. Other native queries use T0 leaf workers with 6 s deadlines. No privilege prompt or settings change. The process checks cannot prevent a new external engine starting during a read. Never run a competing engine merely to compare values. Compare passive observations only after the host resolves the same device, kind, class, unit, exact semantics, freshness and permitted time skew through T0 selection. No physical equivalence certified here.

SM2 opens the existing mutex, waits at most 50 ms, copies bounded views under ownership and drops the mapping before releasing the lock. Discovery retries do not create mappings. The global poll timestamp cannot prove every sensor was refreshed. Missing mappings after a live session may mean shutdown, disabled sharing or expiration. Frozen polls go stale, future times are rejected beyond the clock allowance and disconnected values become null. A changed catalog or reconnect requires rediscovery. The watch never substitutes a zone or carries a good value across loss. T0 limits frames to 8 MiB and catalogs to 8,192 series (2,048 SM2 readings with four fields each). Oversize and ambiguous duplicate identities fail explicitly.

Cargo 1.99.1 debug, Windows 11 AERO X16, standard user. [Validation commands](../../crates/hardware/README.md). Eighteen tests cover contract records, recorded battery replay, scoped synthetic Windows maps, malformed sections, reordered IDs, resource ceilings, nulls and fault recovery, typed semantics, admission and revocation, process cancellation and cleanup. On the laptop the diagnostic recorded and replayed both real snapshots in separate in-memory hubs. Private final console capture `captures/t2-192847.txt`, SHA-256 `4E83378AEDFCE463BB9B51C0A76F6036E66FC901D74CAADA1859BD71E4DF0C7D`. Earlier smoke `captures/t2-192454.txt` used T0 776730f. No private trace committed.

| Two diagnostic observations, earlier / final | Battery | Storage |
|---|---:|---:|
| Read and catalog validation (ms) | 1.203 / 1.457 | 6.098 / 7.278 |
| Through health response including startup (ms) | 222.213 / 205.272 | 197.797 / 220.560 |
| Child CPU through health request (ms, coarse) | 31 / 46 | 15 / 46 |
| Child peak working set (KiB) | 13,108 / 13,136 | 13,272 / 13,292 |
| Final in-memory replay bytes | 7,016 | 66,671 |

These are diagnostic costs under background activity. CPU and working set exclude the host, end-of-process work and inactive optional engines. No matched performance qualification amid concurrent builds. No stress, cooling calibration, tuning or safety approval. ReserveGuard checked the two 30 GiB floors before writers. Monitoring cannot constrain external applications, cloud tasks or already-running unaware processes.

Three further runs of the debug diagnostic without replay checked for local builds and benchmarks before, during and after each run. Space runs at least 31 seconds apart. A busy third slot was skipped, then repeated after the build cleared. Battery reads took 0.909, 1.121 and 0.861 ms (mean 0.964, sample SD 0.138). Storage took 5.358, 97.137 and 5.574 ms (mean 36.023, sample SD 52.926). Elapsed times including startup through health were 46.618, 53.674 and 40.163 ms for battery and 53.916, 154.478 and 53.057 ms for storage. Local captures are cost-193105-1.txt, cost-193105-2.txt and cost-193224-1.txt. The variation argues for keeping these reads off the rendering path. Three starts cannot establish sustained overhead.

**Open evidence.** Repeat the CPU watch with an owner-prepared exclusive SM2 session and compare original IDs and units against Sensors across two polls, producer exit and manual restart. Separately test an approved Libre setup with competing engines absent. Keep external validation separate from CI. Verify sustained overhead in a quiet window before default enrollment.
