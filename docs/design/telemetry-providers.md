# Universal telemetry — provider and metric coverage catalog

All entries are planned candidates, not supported-hardware claims. Workers must verify current official documentation, API versions, license and redistribution rights, privilege, compatibility, safe acquisition cost and actual exposed metrics. Prefer documented native APIs; avoid repetitive CLI spawning where native API exists. Enumerate unknown vendor metrics without pretending to know their semantics.

| Provider / interface | Candidate coverage | Activation / owner |
|---|---|---|
| Windows PDH / PerfMon | CPU/core, memory, paging, process/thread, disks, GPU engines, network, energy/thermal zones; localized discovery | standard T1; Phase 1 polling single-owner |
| WMI/CIM/SMBIOS/SetupAPI | inventory, firmware, drivers, device topology | slow/change T1 |
| PSAPI / native process APIs | CPU time, working set, private/commit, handles, faults, I/O, lifecycle | T1; PID reuse protection |
| IP Helper / TCP statistics | link state, bytes, packets, errors, discards, retransmissions, connections | T1; redact identifiers |
| Windows power/battery APIs | AC, capacity, charge/discharge, schemes, energy | T1 |
| Storage IOCTLs | physical disk/volume identity, capacity, health | T1/T2 shared resolver |
| WHEA / Event Log | hardware errors, driver resets, shutdown/reliability | T1 |
| DisplayConfig / Core Audio / USB | active paths, mode, HDR, audio endpoints/sessions, peripheral topology | T1/T3 coordinated |
| HWiNFO | dynamic sensor tree, CPU die/core, effective clocks, PPT/TDC/EDC, GPU hotspot, VRM, fans, DIMM, EC, battery, SSD | T2 optional user-installed shared-memory reader; verify session expiry/license |
| LibreHardwareMonitor | alternate hardware/sensor tree | T2 isolated if needed; check driver and overlapping polling |
| Ryzen Master Monitoring SDK | supported CPU power, clocks, voltage/current, limits, fabric/memory | T2; mobile compatibility unknown |
| smartmontools / NVMe SMART | wear, spare, warnings, data units, errors, busy time, temperatures, unsafe shutdowns | T2 slow optional |
| NVIDIA NVML | utilization, VRAM, clocks, power/energy, thermal, P-state/limits, PCIe, encoder/decoder, process/reliability | T3; Phase 1 single-owner |
| NVIDIA NVAPI | additional documented driver, thermal, display and performance data | T3 |
| AMD ADLX / ADL | Radeon activity, clocks, power, temperature, memory | T3 |
| Intel IGCL | Intel GPU capability and telemetry | T3; fixture until hardware available |
| DXGI / D3DKMT | budgets, adapters, engine attribution, residency where exposed | T3; avoid double counting |
| AMD NPU / Windows accelerator interfaces | driver, device, activity and workload metrics where exposed | T3; separate app inference timing |
| PresentMon SDK/service | present/display cadence, CPU/GPU busy/wait, latency, dropped/generated frames, mode, swapchain | T4; coordinated ETW |
| Windows ETW | scheduling, process/thread, disk/file, network, DPC/ISR, memory, graphics, audio glitches, power events | T5 opt-in bounded traces; no unrelated session termination |
| AMD μProf | cycles, instructions, IPC/CPI, cache, branch, bandwidth, stalls, energy | T6 on demand |
| NVIDIA CUPTI / Nsight workflows | CUDA kernels, transfers, occupancy, compute and counters | T6 on demand; workload-specific permissions |
| Intel PCM / Windows hardware counters | architecture-specific PMU events and multiplexing | T6 on demand |
| Microsoft PIX | supported DirectX diagnostic workflows | T6 on demand |
| SRUM | historical resource/energy summaries where supported and privacy-safe | T1/T7 feasibility only |
| Astral Forge self-metrics | CPU/RAM, queues, drops, latency, storage, UI cadence and power impact | T0/T7/T9 |

## Coverage model
Inventory metric families even when unsupported: CPU, GPU, NPU, RAM, VRAM, storage, network, battery, platform power, cooling, motherboard, PCIe, USB, display, audio, processes, kernel, reliability, security configuration (read-only), graphics, application responsiveness, AI workload metrics and observer overhead. Distinguish static inventory, gauges, counters, events and on-demand diagnostics. Track uncovered families and reasons. On hybrid systems map rendering vs display-driving adapter, memory sharing and sleep states; no assumption from driver-reported display modes. CPU die temperature, iGPU/NPU attribution and SSD health remain open reference-machine gaps per First Light evidence.

## Starting official documentation entry points
These are investigation entry points, not claims of validated integration or current license terms:
- https://www.hwinfo.com/ ; https://www.hwinfo.com/licenses/
- https://github.com/LibreHardwareMonitor/LibreHardwareMonitor
- https://learn.microsoft.com/en-us/windows/win32/perfctrs/performance-counters-portal
- https://learn.microsoft.com/en-us/windows/win32/etw/about-event-tracing
- https://developer.nvidia.com/management-library-nvml ; https://developer.nvidia.com/nvapi ; https://developer.nvidia.com/cupti
- https://gpuopen.com/adlx/ ; https://www.amd.com/en/developer/ryzen-master-monitoring-sdk.html ; https://www.amd.com/en/developer/uprof.html
- https://github.com/GameTechDev/PresentMon ; https://www.smartmontools.org/
- https://github.com/intel/pcm ; https://devblogs.microsoft.com/pix/
