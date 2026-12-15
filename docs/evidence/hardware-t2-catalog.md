# HWiNFO 8.48 sensor catalog

AERO X16 · 2026-12-14 · [Qualification and exclusions](hardware-t2.md)

19 SM2 groups, 349 reading identities, 1,396 series. Group headings use short public labels. The two private T0 recordings preserve original group strings. Group keys are local to this catalog. Never bind devices across boots by row order. No raw observations, machine, volume or adapter names are included here.

For each row combine the group key, a colon, the reading key and one of `.current`, `.minimum`, `.maximum`, `.average`. For example, `f0000501.0:01000000.current` selects Tctl/Tdie. History follows the publisher reset window. Empty units are shown as `[no unit]`. SM2 type is numeric. Vendor tags keep rows without a narrower mapping visible. Report tags do not establish physical accuracy or safety approval.

## Radeon 860M · `e0001800.32`

| Reading key | Original name | Unit | SM2 type | Sentinel taxonomy |
|---|---|---|---:|---|
| `01000000` | GPU Temperature | °C | 1 | `gpu.temperature.core.report` |
| `06000000` | GPU Clock | MHz | 6 | `vendor.clock` |
| `06000004` | GPU Memory Clock | MHz | 6 | `vendor.clock` |
| `06000005` | GPU SoC Clock | MHz | 6 | `vendor.clock` |
| `06000009` | GPU VCN Clock | MHz | 6 | `vendor.clock` |
| `07000000` | GPU Utilization | % | 7 | `vendor.usage` |
| `07000001` | GPU D3D Usage | % | 7 | `vendor.usage` |
| `0700001e` | GPU Computing (Compute 0) Usage | % | 7 | `vendor.usage` |
| `08000001` | GPU D3D Memory Dedicated | MB | 8 | `vendor.unknown` |
| `08000002` | GPU D3D Memory Dynamic | MB | 8 | `vendor.unknown` |
| `08000003` | PCIe Link Speed | GT/s | 8 | `vendor.unknown` |
| `08000004` | GPU Memory Usage | MB | 8 | `vendor.unknown` |
| `08000032` | Framerate | FPS | 8 | `vendor.unknown` |

## RTX 5070 Laptop · `e0002000.0`

| Reading key | Original name | Unit | SM2 type | Sentinel taxonomy |
|---|---|---|---:|---|
| `01000000` | GPU Temperature | °C | 1 | `gpu.temperature.core.report` |
| `01000004` | GPU Memory Junction Temperature | °C | 1 | `memory.temperature.junction.report` |
| `01000040` | GPU Thermal Limit | °C | 1 | `gpu.limit.thermal_celsius.report` |
| `02000000` | GPU Core Voltage | V | 2 | `vendor.voltage` |
| `02000003` | GPU FBVDD Input Voltage | V | 2 | `vendor.voltage` |
| `02000004` | GPU Unknown Rail (D7) Voltage | V | 2 | `vendor.voltage` |
| `02000009` | GPU 12VHPWR Voltage | V | 2 | `vendor.voltage` |
| `05000000` | GPU Power | W | 5 | `vendor.power` |
| `05000003` | GPU FBVDD Input Power | W | 5 | `vendor.power` |
| `05000004` | GPU Unknown Rail (D7) Power | W | 5 | `vendor.power` |
| `05000005` | GPU Core (NVVDD) Input Power (sum) | W | 5 | `vendor.power` |
| `05000007` | GPU Misc0 Input Power (sum) | W | 5 | `vendor.power` |
| `05000009` | GPU 12VHPWR Power | W | 5 | `vendor.power` |
| `0500000b` | GPU PCIe +3.3V Input Power (est) | W | 5 | `vendor.power` |
| `0500001b` | GPU Core (NVVDD) Output Power | W | 5 | `vendor.power` |
| `0500001c` | GPU Core (NVVDD) Output Power | W | 5 | `vendor.power` |
| `05000040` | GPU Power Limit (rated) | W | 5 | `vendor.power` |
| `05000041` | GPU Power Limit (max) | W | 5 | `vendor.power` |
| `06000000` | GPU Clock | MHz | 6 | `vendor.clock` |
| `06000004` | GPU Memory Clock | MHz | 6 | `vendor.clock` |
| `06000005` | GPU Video Clock | MHz | 6 | `vendor.clock` |
| `06000006` | GPU Effective Clock | MHz | 6 | `vendor.clock` |
| `06000007` | GPU Crossbar Clock | MHz | 6 | `vendor.clock` |
| `07000000` | GPU Core Load | % | 7 | `vendor.usage` |
| `07000001` | GPU Memory Controller Load | % | 7 | `vendor.usage` |
| `07000002` | GPU Video Engine Load | % | 7 | `vendor.usage` |
| `07000003` | GPU Bus Load | % | 7 | `vendor.usage` |
| `07000008` | GPU Memory Usage | % | 7 | `vendor.usage` |
| `07000009` | GPU D3D Usage | % | 7 | `vendor.usage` |
| `0700000a` | GPU Video Decode 0 Usage | % | 7 | `vendor.usage` |
| `07000014` | GPU Video Encode 0 Usage | % | 7 | `vendor.usage` |
| `07000028` | GPU VR Usage | % | 7 | `vendor.usage` |
| `0800000a` | Performance Limit - Power | Yes/No | 8 | `vendor.unknown` |
| `0800000b` | Performance Limit - Thermal | Yes/No | 8 | `vendor.unknown` |
| `0800000c` | Performance Limit - Reliability Voltage | Yes/No | 8 | `vendor.unknown` |
| `0800000d` | Performance Limit - Max Operating Voltage | Yes/No | 8 | `vendor.unknown` |
| `0800000e` | Performance Limit - Utilization | Yes/No | 8 | `vendor.unknown` |
| `0800000f` | Performance Limit - SLI GPUBoost Sync | Yes/No | 8 | `vendor.unknown` |
| `08000080` | Receiver Errors | [no unit] | 8 | `vendor.unknown` |
| `08000081` | Replay Count | [no unit] | 8 | `vendor.unknown` |
| `08000082` | Replay Rollover Count | [no unit] | 8 | `vendor.unknown` |
| `08000083` | Bad DLLP Count | [no unit] | 8 | `vendor.unknown` |
| `08000084` | Bad TLP Count | [no unit] | 8 | `vendor.unknown` |
| `08000085` | LCRC Error Count | [no unit] | 8 | `vendor.unknown` |
| `08000086` | NAKs Sent Count | [no unit] | 8 | `vendor.unknown` |
| `08000087` | NAKs Received Count | [no unit] | 8 | `vendor.unknown` |
| `08000088` | Recovery Count | [no unit] | 8 | `vendor.unknown` |
| `08000089` | Correctable Error Count | [no unit] | 8 | `vendor.unknown` |
| `0800008a` | Non-Fatal Error Count | [no unit] | 8 | `vendor.unknown` |
| `0800008b` | Fatal Error Count | [no unit] | 8 | `vendor.unknown` |
| `0800008c` | Unsupported Request Count | [no unit] | 8 | `vendor.unknown` |
| `0800008d` | PCIe Lane 0 Errors | [no unit] | 8 | `vendor.unknown` |
| `0800008e` | PCIe Lane 1 Errors | [no unit] | 8 | `vendor.unknown` |
| `0800008f` | PCIe Lane 2 Errors | [no unit] | 8 | `vendor.unknown` |
| `08000090` | PCIe Lane 3 Errors | [no unit] | 8 | `vendor.unknown` |
| `08000091` | PCIe Lane 4 Errors | [no unit] | 8 | `vendor.unknown` |
| `08000092` | PCIe Lane 5 Errors | [no unit] | 8 | `vendor.unknown` |
| `08000093` | PCIe Lane 6 Errors | [no unit] | 8 | `vendor.unknown` |
| `08000094` | PCIe Lane 7 Errors | [no unit] | 8 | `vendor.unknown` |
| `08000095` | PCIe Lane 8 Errors | [no unit] | 8 | `vendor.unknown` |
| `08000096` | PCIe Lane 9 Errors | [no unit] | 8 | `vendor.unknown` |
| `08000097` | PCIe Lane 10 Errors | [no unit] | 8 | `vendor.unknown` |
| `08000098` | PCIe Lane 11 Errors | [no unit] | 8 | `vendor.unknown` |
| `08000099` | PCIe Lane 12 Errors | [no unit] | 8 | `vendor.unknown` |
| `0800009a` | PCIe Lane 13 Errors | [no unit] | 8 | `vendor.unknown` |
| `0800009b` | PCIe Lane 14 Errors | [no unit] | 8 | `vendor.unknown` |
| `0800009c` | PCIe Lane 15 Errors | [no unit] | 8 | `vendor.unknown` |
| `080000fb` | GPU Memory Available | MB | 8 | `vendor.unknown` |
| `080000fc` | GPU Memory Allocated | MB | 8 | `vendor.unknown` |
| `080000fd` | GPU D3D Memory Dedicated | MB | 8 | `vendor.unknown` |
| `080000fe` | GPU D3D Memory Dynamic | MB | 8 | `vendor.unknown` |
| `080000ff` | PCIe Link Speed | GT/s | 8 | `vendor.unknown` |

## AMD NPU · `e0003000.2`

| Reading key | Original name | Unit | SM2 type | Sentinel taxonomy |
|---|---|---|---:|---|
| `02000000` | NPU Core Voltage | V | 2 | `vendor.voltage` |
| `05000002` | NPU Power | W | 5 | `vendor.power` |
| `06000000` | NPU Clock | MHz | 6 | `vendor.clock` |
| `07000001` | NPU D3D Usage | % | 7 | `vendor.usage` |
| `0700001e` | NPU Computing 0 Usage | % | 7 | `vendor.usage` |
| `08000021` | NPU D3D Memory Dynamic | MB | 8 | `vendor.unknown` |

## SMART A · `f0000100.0`

| Reading key | Original name | Unit | SM2 type | Sentinel taxonomy |
|---|---|---|---:|---|
| `01000000` | Drive Temperature | °C | 1 | `vendor.temperature` |
| `01000001` | Drive Temperature 2 | °C | 1 | `vendor.temperature` |
| `01000002` | Drive Temperature 3 | °C | 1 | `vendor.temperature` |
| `07000000` | Drive Remaining Life | % | 7 | `vendor.usage` |
| `07000001` | Drive Available Spare | % | 7 | `vendor.usage` |
| `08000000` | Drive Failure | Yes/No | 8 | `vendor.unknown` |
| `08000001` | Drive Warning | Yes/No | 8 | `vendor.unknown` |
| `08000002` | Total Host Writes | GB | 8 | `vendor.unknown` |
| `08000004` | Total Host Reads | GB | 8 | `vendor.unknown` |

## SMART B · `f0000100.1`

| Reading key | Original name | Unit | SM2 type | Sentinel taxonomy |
|---|---|---|---:|---|
| `01000000` | Drive Temperature | °C | 1 | `vendor.temperature` |
| `07000000` | Drive Remaining Life | % | 7 | `vendor.usage` |
| `07000001` | Drive Available Spare | % | 7 | `vendor.usage` |
| `08000000` | Drive Failure | Yes/No | 8 | `vendor.unknown` |
| `08000001` | Drive Warning | Yes/No | 8 | `vendor.unknown` |
| `08000002` | Total Host Writes | GB | 8 | `vendor.unknown` |
| `08000004` | Total Host Reads | GB | 8 | `vendor.unknown` |

## Drive activity A · `f0000101.0`

| Reading key | Original name | Unit | SM2 type | Sentinel taxonomy |
|---|---|---|---:|---|
| `07000000` | Read Activity | % | 7 | `vendor.usage` |
| `07000001` | Write Activity | % | 7 | `vendor.usage` |
| `07000002` | Total Activity | % | 7 | `vendor.usage` |
| `08000000` | Read Rate | MB/s | 8 | `vendor.unknown` |
| `08000001` | Write Rate | MB/s | 8 | `vendor.unknown` |
| `08000002` | Read Total | MB | 8 | `vendor.unknown` |
| `08000003` | Write Total | MB | 8 | `vendor.unknown` |

## Drive activity B · `f0000101.1`

| Reading key | Original name | Unit | SM2 type | Sentinel taxonomy |
|---|---|---|---:|---|
| `07000000` | Read Activity | % | 7 | `vendor.usage` |
| `07000001` | Write Activity | % | 7 | `vendor.usage` |
| `07000002` | Total Activity | % | 7 | `vendor.usage` |
| `08000000` | Read Rate | MB/s | 8 | `vendor.unknown` |
| `08000001` | Write Rate | MB/s | 8 | `vendor.unknown` |
| `08000002` | Read Total | MB | 8 | `vendor.unknown` |
| `08000003` | Write Total | MB | 8 | `vendor.unknown` |

## Ryzen AI 7 350 · `f0000300.0`

| Reading key | Original name | Unit | SM2 type | Sentinel taxonomy |
|---|---|---|---:|---|
| `02000000` | Zen5 Core 0 VID | V | 2 | `cpu.voltage.vid.requested.report` |
| `02000001` | Zen5c Core 1 VID | V | 2 | `cpu.voltage.vid.requested.report` |
| `02000002` | Zen5 Core 2 VID | V | 2 | `cpu.voltage.vid.requested.report` |
| `02000003` | Zen5c Core 3 VID | V | 2 | `cpu.voltage.vid.requested.report` |
| `02000004` | Zen5 Core 4 VID | V | 2 | `cpu.voltage.vid.requested.report` |
| `02000005` | Zen5c Core 5 VID | V | 2 | `cpu.voltage.vid.requested.report` |
| `02000006` | Zen5 Core 6 VID | V | 2 | `cpu.voltage.vid.requested.report` |
| `02000007` | Zen5c Core 7 VID | V | 2 | `cpu.voltage.vid.requested.report` |
| `06000000` | Zen5 Core 0 Clock (perf #3) | MHz | 6 | `vendor.clock` |
| `06000001` | Zen5c Core 1 Clock (perf #4) | MHz | 6 | `vendor.clock` |
| `06000002` | Zen5 Core 2 Clock (perf #2) | MHz | 6 | `vendor.clock` |
| `06000003` | Zen5c Core 3 Clock (perf #4) | MHz | 6 | `vendor.clock` |
| `06000004` | Zen5 Core 4 Clock (perf #1) | MHz | 6 | `vendor.clock` |
| `06000005` | Zen5c Core 5 Clock (perf #4) | MHz | 6 | `vendor.clock` |
| `06000006` | Zen5 Core 6 Clock (perf #1) | MHz | 6 | `vendor.clock` |
| `06000007` | Zen5c Core 7 Clock (perf #4) | MHz | 6 | `vendor.clock` |
| `06000008` | Bus Clock | MHz | 6 | `vendor.clock` |
| `06000012` | Zen5 Core 0 T0 Effective Clock | MHz | 6 | `cpu.clock.thread_effective.report` |
| `06000013` | Zen5 Core 0 T1 Effective Clock | MHz | 6 | `cpu.clock.thread_effective.report` |
| `06000014` | Zen5c Core 1 T0 Effective Clock | MHz | 6 | `cpu.clock.thread_effective.report` |
| `06000015` | Zen5c Core 1 T1 Effective Clock | MHz | 6 | `cpu.clock.thread_effective.report` |
| `06000016` | Zen5 Core 2 T0 Effective Clock | MHz | 6 | `cpu.clock.thread_effective.report` |
| `06000017` | Zen5 Core 2 T1 Effective Clock | MHz | 6 | `cpu.clock.thread_effective.report` |
| `06000018` | Zen5c Core 3 T0 Effective Clock | MHz | 6 | `cpu.clock.thread_effective.report` |
| `06000019` | Zen5c Core 3 T1 Effective Clock | MHz | 6 | `cpu.clock.thread_effective.report` |
| `0600001a` | Zen5 Core 4 T0 Effective Clock | MHz | 6 | `cpu.clock.thread_effective.report` |
| `0600001b` | Zen5 Core 4 T1 Effective Clock | MHz | 6 | `cpu.clock.thread_effective.report` |
| `0600001c` | Zen5c Core 5 T0 Effective Clock | MHz | 6 | `cpu.clock.thread_effective.report` |
| `0600001d` | Zen5c Core 5 T1 Effective Clock | MHz | 6 | `cpu.clock.thread_effective.report` |
| `0600001e` | Zen5 Core 6 T0 Effective Clock | MHz | 6 | `cpu.clock.thread_effective.report` |
| `0600001f` | Zen5 Core 6 T1 Effective Clock | MHz | 6 | `cpu.clock.thread_effective.report` |
| `06000020` | Zen5c Core 7 T0 Effective Clock | MHz | 6 | `cpu.clock.thread_effective.report` |
| `06000021` | Zen5c Core 7 T1 Effective Clock | MHz | 6 | `cpu.clock.thread_effective.report` |
| `06000022` | Average Effective Clock | MHz | 6 | `cpu.clock.effective_average.report` |
| `07000000` | Zen5 Core 0 T0 Usage | % | 7 | `vendor.usage` |
| `07000001` | Zen5 Core 0 T1 Usage | % | 7 | `vendor.usage` |
| `07000002` | Zen5c Core 1 T0 Usage | % | 7 | `vendor.usage` |
| `07000003` | Zen5c Core 1 T1 Usage | % | 7 | `vendor.usage` |
| `07000004` | Zen5 Core 2 T0 Usage | % | 7 | `vendor.usage` |
| `07000005` | Zen5 Core 2 T1 Usage | % | 7 | `vendor.usage` |
| `07000006` | Zen5c Core 3 T0 Usage | % | 7 | `vendor.usage` |
| `07000007` | Zen5c Core 3 T1 Usage | % | 7 | `vendor.usage` |
| `07000008` | Zen5 Core 4 T0 Usage | % | 7 | `vendor.usage` |
| `07000009` | Zen5 Core 4 T1 Usage | % | 7 | `vendor.usage` |
| `0700000a` | Zen5c Core 5 T0 Usage | % | 7 | `vendor.usage` |
| `0700000b` | Zen5c Core 5 T1 Usage | % | 7 | `vendor.usage` |
| `0700000c` | Zen5 Core 6 T0 Usage | % | 7 | `vendor.usage` |
| `0700000d` | Zen5 Core 6 T1 Usage | % | 7 | `vendor.usage` |
| `0700000e` | Zen5c Core 7 T0 Usage | % | 7 | `vendor.usage` |
| `0700000f` | Zen5c Core 7 T1 Usage | % | 7 | `vendor.usage` |
| `07000010` | Max CPU/Thread Usage | % | 7 | `vendor.usage` |
| `07000011` | Total CPU Usage | % | 7 | `vendor.usage` |
| `07000013` | Zen5 Core 0 T0 Utility | % | 7 | `vendor.usage` |
| `07000014` | Zen5 Core 0 T1 Utility | % | 7 | `vendor.usage` |
| `07000015` | Zen5c Core 1 T0 Utility | % | 7 | `vendor.usage` |
| `07000016` | Zen5c Core 1 T1 Utility | % | 7 | `vendor.usage` |
| `07000017` | Zen5 Core 2 T0 Utility | % | 7 | `vendor.usage` |
| `07000018` | Zen5 Core 2 T1 Utility | % | 7 | `vendor.usage` |
| `07000019` | Zen5c Core 3 T0 Utility | % | 7 | `vendor.usage` |
| `0700001a` | Zen5c Core 3 T1 Utility | % | 7 | `vendor.usage` |
| `0700001b` | Zen5 Core 4 T0 Utility | % | 7 | `vendor.usage` |
| `0700001c` | Zen5 Core 4 T1 Utility | % | 7 | `vendor.usage` |
| `0700001d` | Zen5c Core 5 T0 Utility | % | 7 | `vendor.usage` |
| `0700001e` | Zen5c Core 5 T1 Utility | % | 7 | `vendor.usage` |
| `0700001f` | Zen5 Core 6 T0 Utility | % | 7 | `vendor.usage` |
| `07000020` | Zen5 Core 6 T1 Utility | % | 7 | `vendor.usage` |
| `07000021` | Zen5c Core 7 T0 Utility | % | 7 | `vendor.usage` |
| `07000022` | Zen5c Core 7 T1 Utility | % | 7 | `vendor.usage` |
| `07000023` | Total CPU Utility | % | 7 | `vendor.usage` |
| `08000000` | Zen5 Core 0 Ratio | x | 8 | `vendor.unknown` |
| `08000001` | Zen5c Core 1 Ratio | x | 8 | `vendor.unknown` |
| `08000002` | Zen5 Core 2 Ratio | x | 8 | `vendor.unknown` |
| `08000003` | Zen5c Core 3 Ratio | x | 8 | `vendor.unknown` |
| `08000004` | Zen5 Core 4 Ratio | x | 8 | `vendor.unknown` |
| `08000005` | Zen5c Core 5 Ratio | x | 8 | `vendor.unknown` |
| `08000006` | Zen5 Core 6 Ratio | x | 8 | `vendor.unknown` |
| `08000007` | Zen5c Core 7 Ratio | x | 8 | `vendor.unknown` |

## System · `f0000301.0`

| Reading key | Original name | Unit | SM2 type | Sentinel taxonomy |
|---|---|---|---:|---|
| `08000000` | Virtual Memory Committed | MB | 8 | `vendor.unknown` |
| `08000001` | Virtual Memory Available | MB | 8 | `vendor.unknown` |
| `08000002` | Virtual Memory Load | % | 8 | `vendor.unknown` |
| `08000003` | Physical Memory Used | MB | 8 | `vendor.unknown` |
| `08000004` | Physical Memory Available | MB | 8 | `vendor.unknown` |
| `08000005` | Physical Memory Load | % | 8 | `vendor.unknown` |
| `08000006` | Page File Usage | % | 8 | `vendor.unknown` |
| `08000007` | Page File Total | MB | 8 | `vendor.unknown` |
| `08000008` | Page File Used | MB | 8 | `vendor.unknown` |

## Memory timings · `f0000301.1`

| Reading key | Original name | Unit | SM2 type | Sentinel taxonomy |
|---|---|---|---:|---|
| `06000000` | Memory Clock | MHz | 6 | `vendor.clock` |
| `08000000` | Memory Clock Ratio | x | 8 | `vendor.unknown` |
| `08000001` | Tcas | T | 8 | `vendor.unknown` |
| `08000002` | Trcd | T | 8 | `vendor.unknown` |
| `08000003` | Trp | T | 8 | `vendor.unknown` |
| `08000004` | Tras | T | 8 | `vendor.unknown` |
| `08000005` | Trc | T | 8 | `vendor.unknown` |
| `08000006` | Trfc | T | 8 | `vendor.unknown` |
| `08000007` | Command Rate | T | 8 | `vendor.unknown` |

## CPU residency · `f0000302.0`

| Reading key | Original name | Unit | SM2 type | Sentinel taxonomy |
|---|---|---|---:|---|
| `07000006` | Package C6 Residency | % | 7 | `vendor.usage` |
| `0700000c` | Zen5 Core 0 C0 Residency | % | 7 | `vendor.usage` |
| `0700000e` | Zen5c Core 1 C0 Residency | % | 7 | `vendor.usage` |
| `07000010` | Zen5 Core 2 C0 Residency | % | 7 | `vendor.usage` |
| `07000012` | Zen5c Core 3 C0 Residency | % | 7 | `vendor.usage` |
| `07000014` | Zen5 Core 4 C0 Residency | % | 7 | `vendor.usage` |
| `07000016` | Zen5c Core 5 C0 Residency | % | 7 | `vendor.usage` |
| `07000018` | Zen5 Core 6 C0 Residency | % | 7 | `vendor.usage` |
| `0700001a` | Zen5c Core 7 C0 Residency | % | 7 | `vendor.usage` |
| `0700001c` | Zen5 Core 0 C1 Residency | % | 7 | `vendor.usage` |
| `0700001d` | Zen5c Core 1 C1 Residency | % | 7 | `vendor.usage` |
| `0700001e` | Zen5 Core 2 C1 Residency | % | 7 | `vendor.usage` |
| `0700001f` | Zen5c Core 3 C1 Residency | % | 7 | `vendor.usage` |
| `07000020` | Zen5 Core 4 C1 Residency | % | 7 | `vendor.usage` |
| `07000021` | Zen5c Core 5 C1 Residency | % | 7 | `vendor.usage` |
| `07000022` | Zen5 Core 6 C1 Residency | % | 7 | `vendor.usage` |
| `07000023` | Zen5c Core 7 C1 Residency | % | 7 | `vendor.usage` |
| `07000044` | Zen5 Core 0 C6 Residency | % | 7 | `vendor.usage` |
| `07000045` | Zen5c Core 1 C6 Residency | % | 7 | `vendor.usage` |
| `07000046` | Zen5 Core 2 C6 Residency | % | 7 | `vendor.usage` |
| `07000047` | Zen5c Core 3 C6 Residency | % | 7 | `vendor.usage` |
| `07000048` | Zen5 Core 4 C6 Residency | % | 7 | `vendor.usage` |
| `07000049` | Zen5c Core 5 C6 Residency | % | 7 | `vendor.usage` |
| `0700004a` | Zen5 Core 6 C6 Residency | % | 7 | `vendor.usage` |
| `0700004b` | Zen5c Core 7 C6 Residency | % | 7 | `vendor.usage` |

## CPU Enhanced · `f0000501.0`

| Reading key | Original name | Unit | SM2 type | Sentinel taxonomy |
|---|---|---|---:|---|
| `01000000` | CPU (Tctl/Tdie) | °C | 1 | `cpu.temperature.tctl_tdie.report` |
| `01000004` | CPU Core | °C | 1 | `vendor.temperature` |
| `01000005` | CPU SOC | °C | 1 | `cpu.temperature.soc.report` |
| `01000008` | CPU CCD1 (Tdie) | °C | 1 | `cpu.temperature.ccd_tdie.report` |
| `01000080` | Core0 | °C | 1 | `cpu.temperature.core.report` |
| `01000081` | Core1 | °C | 1 | `cpu.temperature.core.report` |
| `01000082` | Core2 | °C | 1 | `cpu.temperature.core.report` |
| `01000083` | Core3 | °C | 1 | `cpu.temperature.core.report` |
| `01000084` | Core4 | °C | 1 | `cpu.temperature.core.report` |
| `01000085` | Core5 | °C | 1 | `cpu.temperature.core.report` |
| `01000086` | Core6 | °C | 1 | `cpu.temperature.core.report` |
| `01000087` | Core7 | °C | 1 | `cpu.temperature.core.report` |
| `010000e0` | L3 Cache | °C | 1 | `cpu.temperature.l3.report` |
| `010000fa` | CPU VDDCR_VDD VRM (SVI3 TFN) | °C | 1 | `vrm.temperature.vdd.report` |
| `010000fc` | CPU VDDCR_SOC VRM (SVI3 TFN) | °C | 1 | `vrm.temperature.soc.report` |
| `02000000` | CPU VDDCR_VDD Voltage (SVI3 TFN) | V | 2 | `vendor.voltage` |
| `02000001` | CPU VDDCR_SOC Voltage (SVI3 TFN) | V | 2 | `vendor.voltage` |
| `02000003` | CPU VDDCR_SR Voltage (SVI3 TFN) | V | 2 | `vendor.voltage` |
| `04000000` | CPU Core Current (SVI3 TFN) | A | 4 | `vendor.current` |
| `04000001` | SoC Current (SVI3 TFN) | A | 4 | `vendor.current` |
| `04000002` | CPU TDC | A | 4 | `cpu.tdc.report` |
| `04000003` | CPU EDC | A | 4 | `cpu.edc.report` |
| `05000000` | CPU Package Power | W | 5 | `cpu.power.package.report` |
| `05000001` | Core 0 Power | W | 5 | `cpu.power.core.report` |
| `05000002` | Core 1 Power | W | 5 | `cpu.power.core.report` |
| `05000003` | Core 2 Power | W | 5 | `cpu.power.core.report` |
| `05000004` | Core 3 Power | W | 5 | `cpu.power.core.report` |
| `05000005` | Core 4 Power | W | 5 | `cpu.power.core.report` |
| `05000006` | Core 5 Power | W | 5 | `cpu.power.core.report` |
| `05000007` | Core 6 Power | W | 5 | `cpu.power.core.report` |
| `05000008` | Core 7 Power | W | 5 | `cpu.power.core.report` |
| `05000009` | CPU Core Power (SVI3 TFN) | W | 5 | `cpu.power.cores.report` |
| `0500000a` | CPU SoC Power (SVI3 TFN) | W | 5 | `cpu.power.soc.report` |
| `0500000d` | APU STAPM | W | 5 | `apu.stapm.report` |
| `06000000` | Infinity Fabric Clock (FCLK) | MHz | 6 | `cpu.clock.fabric.report` |
| `06000001` | Memory Controller Clock (UCLK) | MHz | 6 | `cpu.clock.memory_controller.report` |
| `06000004` | L3 Cache | MHz | 6 | `vendor.clock` |
| `06000025` | Frequency Limit - Global | MHz | 6 | `cpu.limit.frequency.report` |
| `07000001` | CPU TDC Limit | % | 7 | `cpu.limit.tdc.percent.report` |
| `07000003` | CPU EDC Limit | % | 7 | `cpu.limit.edc.percent.report` |
| `07000005` | CPU PPT FAST Limit | % | 7 | `cpu.limit.ppt_fast.percent.report` |
| `07000006` | CPU PPT SLOW Limit | % | 7 | `cpu.limit.ppt_slow.percent.report` |
| `07000007` | APU STAPM Limit | % | 7 | `apu.limit.stapm.percent.report` |
| `0700000b` | Thermal Limit | % | 7 | `cpu.limit.thermal.percent.report` |
| `07000023` | Energy Performance Preference | % | 7 | `vendor.usage` |
| `08000000` | Thermal Throttling (HTC) | Yes/No | 8 | `cpu.throttling.htc.report` |
| `08000001` | Thermal Throttling (PROCHOT CPU) | Yes/No | 8 | `cpu.throttling.prochot_cpu.report` |
| `08000002` | Thermal Throttling (PROCHOT EXT) | Yes/No | 8 | `cpu.throttling.prochot_ext.report` |
| `08000007` | DRAM Read Bandwidth | GB/s | 8 | `vendor.unknown` |
| `08000008` | DRAM Write Bandwidth | GB/s | 8 | `vendor.unknown` |
| `0800000b` | Average Active Core Count | [no unit] | 8 | `vendor.unknown` |

## Windows hardware errors · `f0000ea0.0`

| Reading key | Original name | Unit | SM2 type | Sentinel taxonomy |
|---|---|---|---:|---|
| `08000000` | Total Errors | [no unit] | 8 | `vendor.unknown` |

## PresentMon · `f0000ff0.0`

| Reading key | Original name | Unit | SM2 type | Sentinel taxonomy |
|---|---|---|---:|---|
| `08000000` | Framerate Presented (avg) | FPS | 8 | `vendor.unknown` |
| `08000001` | Framerate Presented (99%) | FPS | 8 | `vendor.unknown` |
| `08000002` | Framerate Presented (1%) | FPS | 8 | `vendor.unknown` |
| `08000003` | Framerate Presented (0.1%) | FPS | 8 | `vendor.unknown` |
| `08000004` | Framerate Presented (1% low) | FPS | 8 | `vendor.unknown` |
| `08000005` | Framerate Presented (0.1% low) | FPS | 8 | `vendor.unknown` |
| `0800000a` | Framerate Displayed (avg) | FPS | 8 | `vendor.unknown` |
| `0800000b` | Framerate Displayed (99%) | FPS | 8 | `vendor.unknown` |
| `0800000c` | Framerate Displayed (1%) | FPS | 8 | `vendor.unknown` |
| `0800000d` | Framerate Displayed (0.1%) | FPS | 8 | `vendor.unknown` |
| `0800000e` | Framerate Displayed (1% low) | FPS | 8 | `vendor.unknown` |
| `0800000f` | Framerate Displayed (0.1% low) | FPS | 8 | `vendor.unknown` |
| `08000014` | Frame Time Presented (avg) | ms | 8 | `vendor.unknown` |
| `08000015` | Frame Time Presented (99%) | ms | 8 | `vendor.unknown` |
| `08000016` | Frame Time Presented (1%) | ms | 8 | `vendor.unknown` |
| `08000017` | Frame Time Presented (0.1%) | ms | 8 | `vendor.unknown` |
| `08000018` | Frame Time Displayed (1% high) | ms | 8 | `vendor.unknown` |
| `08000019` | Frame Time Displayed (0.1% high) | ms | 8 | `vendor.unknown` |
| `0800001e` | GPU Busy (avg) | ms | 8 | `vendor.unknown` |
| `0800001f` | GPU Wait (avg) | ms | 8 | `vendor.unknown` |
| `08000028` | CPU Busy (avg) | ms | 8 | `vendor.unknown` |
| `08000029` | CPU Wait (avg) | ms | 8 | `vendor.unknown` |
| `08000032` | Animation Error (avg) | ms | 8 | `vendor.unknown` |

## Battery · `f000ba00.0`

| Reading key | Original name | Unit | SM2 type | Sentinel taxonomy |
|---|---|---|---:|---|
| `02000000` | Battery Voltage | V | 2 | `vendor.voltage` |
| `08000000` | Remaining Capacity | Wh | 8 | `vendor.unknown` |
| `08000001` | Charge Level | % | 8 | `vendor.unknown` |
| `08000002` | Charge Rate | W | 8 | `vendor.unknown` |
| `08000003` | Wear Level | % | 8 | `vendor.unknown` |

## Network A · `f000ea00.0`

| Reading key | Original name | Unit | SM2 type | Sentinel taxonomy |
|---|---|---|---:|---|
| `08000000` | Total DL | MB | 8 | `vendor.unknown` |
| `08000001` | Total UP | MB | 8 | `vendor.unknown` |
| `08000002` | Current DL rate | KB/s | 8 | `vendor.unknown` |
| `08000003` | Current UP rate | KB/s | 8 | `vendor.unknown` |

## Network B · `f000ea00.8`

| Reading key | Original name | Unit | SM2 type | Sentinel taxonomy |
|---|---|---|---:|---|
| `08000000` | Total DL | MB | 8 | `vendor.unknown` |
| `08000001` | Total UP | MB | 8 | `vendor.unknown` |
| `08000002` | Current DL rate | KB/s | 8 | `vendor.unknown` |
| `08000003` | Current UP rate | KB/s | 8 | `vendor.unknown` |

## DDR5 DIMM 0 · `f3000005.0`

| Reading key | Original name | Unit | SM2 type | Sentinel taxonomy |
|---|---|---|---:|---|
| `01000000` | SPD Hub Temperature | °C | 1 | `memory.temperature.spd_hub.report` |
| `02000001` | VDD (SWA) Voltage | V | 2 | `vendor.voltage` |
| `02000003` | VDDQ (SWB) Voltage | V | 2 | `vendor.voltage` |
| `02000005` | VPP (SWC) Voltage | V | 2 | `vendor.voltage` |
| `02000007` | 1.8V VOUT Voltage | V | 2 | `vendor.voltage` |
| `02000009` | 1.0V VOUT Voltage | V | 2 | `vendor.voltage` |
| `0200000b` | VIN Voltage | V | 2 | `vendor.voltage` |
| `08000000` | PMIC High Temperature | Yes/No | 8 | `vendor.unknown` |
| `08000001` | PMIC Over Voltage | Yes/No | 8 | `vendor.unknown` |
| `08000002` | PMIC Under Voltage | Yes/No | 8 | `vendor.unknown` |

## DDR5 DIMM 1 · `f3000005.1`

| Reading key | Original name | Unit | SM2 type | Sentinel taxonomy |
|---|---|---|---:|---|
| `01000000` | SPD Hub Temperature | °C | 1 | `memory.temperature.spd_hub.report` |
| `02000001` | VDD (SWA) Voltage | V | 2 | `vendor.voltage` |
| `02000003` | VDDQ (SWB) Voltage | V | 2 | `vendor.voltage` |
| `02000005` | VPP (SWC) Voltage | V | 2 | `vendor.voltage` |
| `02000007` | 1.8V VOUT Voltage | V | 2 | `vendor.voltage` |
| `02000009` | 1.0V VOUT Voltage | V | 2 | `vendor.voltage` |
| `0200000b` | VIN Voltage | V | 2 | `vendor.voltage` |
| `08000000` | PMIC High Temperature | Yes/No | 8 | `vendor.unknown` |
| `08000001` | PMIC Over Voltage | Yes/No | 8 | `vendor.unknown` |
| `08000002` | PMIC Under Voltage | Yes/No | 8 | `vendor.unknown` |
