# First Light • portable AC baseline

2026-12-14, Windows laptop, local engineering verification. Starting main `cc290a3`. Source is the Phase 0 implementation in this change. Covers discovery and feasibility for AF-001/004/005/007/009/010/011/012/014 only. No control enrollment, profiles, games, API calls, private traces or vendor files in Git.

## Capability matrix

| Area | Observed read path and result | Limit or control disposition |
|---|---|---|
| Platform | GIGABYTE AERO X16 1WH, BIOS FB0A, Windows 11 Home build 26300. Ryzen AI 7 350 with Radeon 860M, 8 cores / 16 threads. 2 × 16 GiB DDR5 configured 5600, 31,866 MiB usable | CIM inventory. PowerGear, GPROC and AMD PMF services running. Current OEM mode, fan RPM, ambient, adapter rating unknown. No verified OEM actuator |
| Power | GetActiveScheme showed a custom gaming scheme. BatteryStatus online, charge and discharge rates zero, 59,439 mWh remaining and full charge, 100%. GetSystemPowerStatus via psutil | BatteryStaticData failed. Design capacity unknown. Windows scheme selection is a reversible OS capability, outside this read-only prototype. No battery trials |
| CPU / thermals | PDH Processor Information, Thermal Zone Information and Energy Meter. Local counter help confirms tenths K and mW. Zone TZ01 varied, passive limit 100%, no zone throttle flags during completed probes | ACPI WMI temperature access denied. Zone mapping and CPU die temperature unknown. Reported 2000 MHz counter does not establish effective clock. System meter near-constant 63.84 W is suspect. No energy-efficiency claims |
| Discrete GPU | RTX 5070 Laptop, NVIDIA 621.01 / 32.0.16.2101, NVML 8151 MiB, utilization, graphics clock, VRAM, power, temperature, clock mask. SMI target 87 °C, NVML GPU max threshold 89 °C | Snapshot ceiling power 68.12 W, ordinary power limit query N/A. No fixed TGP inference. Unknown mask bit 1024 left uninterpreted. No clock, voltage or power writes |
| Integrated / neural | AMD graphics 32.0.32029.2010, NPU Compute Accelerator 32.0.20102.4480. PDH GPU Engine, adapter and process memory sets enumerated. GPU and NPU energy channels returned zero | Generic GPU channel unassigned. iGPU and NPU engine utilization unavailable here. No inference runtime qualification |
| Storage | C Kingston OM8PGP41024Q-A0 1.024 TB, D WD_BLACK SN7100 2 TB. Both NVMe, Healthy per Get-PhysicalDisk. psutil aggregate byte deltas | Reliability counters denied for both, wear and temperatures unavailable. Disposable filesystem tests only |
| Display | EnumDisplayDevices active desktop on NVIDIA at 2560 × 1600, 165 Hz. One active embedded DisplayPort path via WMI | AMD controller also reported a mode, not an attached second panel. External OLED absent |
| Network | Realtek 8852CE Wi-Fi 6E up at 144.4 Mbps link speed, Realtek PCIe GbE disconnected. Aggregate OS byte counters | Link speed is not throughput. No network identifiers or traffic tests. Home router and tray absent per owner, automatic identity and tray operation unknown |
| Events | logman enumerated DxgKrnl, Kernel-Process and Kernel-Processor-Power. System event query accessible | Provider presence only. No ETW session, presentation rate or process attribution claimed |

## Controlled probes

Python 3.12.10, dependency versions in requirements.txt. Local raw `captures/lab-1797272672569182200.jsonl`, SHA-256 `B7D0E9C1731B5CBD4736E7359CACB562BBECEA6E9EB6150BE59F6308D1859640`. Run `python probe/report.py <local-file>`. Three passes in table order, 33 completed cases. Timing is mean ± sample SD of per-pass medians in ms, p95 is mean within-pass p95. Rates include deliberate sleeps. Sensor columns are pooled means for CPU busy and CPU/APU/board watts, then maximum zone/GPU °C over the worker windows including startup. Power domains overlap. No subtraction or causal attribution.

| Work unit | ms | p95 | units/s | CPU % | W CPU/APU/GPU | °C zone/GPU |
|---|---:|---:|---:|---:|---|---|
| C 8 MiB write + flush¹ | 7.53 ± 0.59 | — | — | 18.9 | 13.7 / 25.0 / 12.9 | 78.1 / 58 |
| D 8 MiB write + flush¹ | 6.20 ± 0.15 | — | — | 13.9 | 11.9 / 23.2 / 12.9 | 77.1 / 58 |
| Compile, execute and check 128 generated functions | 1.281 ± .172 | 1.845 | 24.04 | 13.8 | 9.1 / 20.3 / 14.8 | 73.1 / 57 |
| Compile + concurrent 1 MiB SHA-256 | 1.413 ± .048 | 2.077 | 23.93 | 15.2 | 9.3 / 20.5 / 13.2 | 71.1 / 57 |
| No added load, 2 s | — | — | — | 16.5 | 11.6 / 22.8 / 13.4 | 76.1 / 57 |
| 1 MiB SHA-256 | .530 ± .057 | 1.217 | 24.40 | 15.5 | 9.8 / 21.0 / 12.9 | 75.1 / 57 |
| Two concurrent hashes, one pair | .830 ± .175 | 1.320 | 24.26 | 13.9 | 10.2 / 21.4 / 12.7 | 73.1 / 57 |
| Four-hash bursts, per hash | .492 ± .080 | .634 | 59.42 | 19.6 | 12.2 / 23.6 / 13.4 | 76.1 / 57 |
| Allocate, copy and compare 1 MiB | .325 ± .055 | .453 | 24.62 | 21.1 | 13.8 / 25.3 / 12.8 | 78.1 / 57 |
| 512² gradient raster + pixel check | .344 ± .007 | .467 | 24.62 | 28.0 | 15.9 / 27.3 / 13.3 | 82.1 / 58 |
| 65,536 integer outputs + sentinel read | .314 ± .011 | .436 | 24.62 | 19.5 | 14.8 / 26.1 / 12.9 | 81.1 / 58 |

¹ Single batch per pass after a 1 MiB warmup. C writes 1067 ± 82 MiB/s, cached verified reads 2976 ± 477. D writes 1290 ± 31, reads 3459 ± 264. Small filesystem path only. No sustained NAND or uncached claim.

One warmup then 24 groups, 40 ms rests (65 ms for bursts). Actual RTX OpenGL renderer checked. Timings include dispatch and correctness checks. No presented frames, no peak bandwidth, no equilibrium. User idle does not imply system idle. Unrelated work remained active, notably during raster. Short pulses, sensor lag and variance preclude optimization conclusions. Earlier incomplete files retained separately for input return, an OpenGL context thread error, worker timeout and absence of a quiet window. Fixed thread affinity and moved C scratch to captures before the complete run.

## Guardrails

Authorized low-duty probes only. Admission required 5 s input idle, AC, at least 6 GiB available RAM, CPU ≤35%, GPU ≤30%, zone below 83 °C, GPU below 69 °C, no known limit flags or recent WHEA/display reset. Session cap 190 s, independent parent checks about every 400 ms during each below-normal worker, 6 s and 512 MiB RSS aborts. Stop on power, stale/invalid required data, hardware events, reserve, input, contention, zone ≥88 °C, GPU ≥74 °C or within 14 °C of reported max, APU ≥43 W or GPU ≥40 W. Conservative session cutoffs chosen from observed excursions, NVML margin and passive limit signals. They are not OEM safety ratings. CPU sensor uncertainty excludes high-duty tests. Sub-sample events and a stuck upstream sensor returning valid data can escape detection.

ReserveGuard checked both drives before writers. Lab allocation estimates 128 MiB C / 64 MiB D include 27 MiB payload writes per drive. Private scratch uses delete-on-close. Only task-owned processes stopped. No machine setting to restore. The 30 GiB per-drive floor is monitored, not a quota on external applications, cloud tasks or existing processes.

## Observer and UI

Local cost-1797273021483569200.jsonl, three 6 s windows per mode, sleeping harness and collector alternated, then UI order reversed on pass two. Live batch target 1 Hz. CPU seconds normalized over 16 logical processors, mean ± sample SD. RSS sums the test process tree including shared pages and Playwright. NVML board watts include other work. UI trials used isolated headless Chromium at 1440 × 900 without video recording.

| Mode | CPU % | End RSS MiB | GPU W |
|---|---:|---:|---:|
| Sleeping initialized harness | .021 ± .009 | 64.5 | — |
| Collector, no UI | .027 ± .009 | 64.5 | 12.83 |
| Spatial | 2.889 ± .225 | 704.8 | 15.74 |
| Flat | 1.433 ± .292 | 693.3 | 13.01 |
| Background tab | .335 ± .038 | 703.9 | 12.68 |

First spatial version averaged 10.57 ± .23% CPU and 29.03 W board power (cost-1797272849821572600.jsonl). The revised scene caps independent WebGL requests and moves particles by transform. Visible browser callbacks averaged 165 Hz with p95 interval 6.2 ms, including a measurement loop. This is neither presented FPS nor globe redraw rate. Chromium reported document.hidden false in the background. Loss of focus removed the canvas in all three repeats. Native minimize, power on battery, game impact and long-run behavior remain unverified. Short collector measurements are near timer resolution. The separate final canvas sizing correction was visually retested after these cost trials.

React Bits Pro authenticated registry, private production build and live hardware feed verified. Playwright 1.59.0 exercised keyboard selection, navigation, search, spatial/flat modes, motion pause, reduced motion, 390 px layout, 2× device scale, stale feed and recovery. Reviewed dark theme, text and focus visually. Separate labeled missing-sensor fixture and public fallback passed display checks. Safety tests use injected inputs. No hardware fault or power transition was induced.

Private output/playwright contains core.png, atlas.png, signals.png, narrow.png, dpi.png and the final page@1a08f69ed46311bc5b608d00c12269e5.webm. During this separate recording the zone reached 90 °C with background work present. No synthetic probes ran during recording. Do not attribute this to a specific component or infer thermal headroom. Owner acceptance pending.
