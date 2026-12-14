# Native Windows instrumentation · T1

2026-12-14 · AF-001, AF-010, AF-011, AF-012 · LOCALLY_VERIFIED for the standalone Windows sources, CLI, T0 worker path and discovery on the reference laptop. Source e65047d, incorporating the Sentinel v1 merge to main ec56e67. The [runbook](../../crates/windows-native/README.md) includes the worker boundary, cadence, safety and exact commands. Phase 1 adoption, long-run performance, T8 independent qualification and owner review are open.

## Production discovery addendum

2026-12-14 · source ca3e2c3 on main baseline f9ca5c8 · LOCALLY_VERIFIED for the scoped checks below. Use the [T10 guide](../../crates/windows-native/T10.md) and [manifest](../../crates/windows-native/registration.json) for production. The historical 18,011-series inspection and costs below describe the earlier diagnostic profile. They do not establish production overhead.

On the same Windows host with the cached MSVC debug build, locked offline formatting, Clippy with warnings denied and 26 local tests passed. The isolated core smoke is a separate hosted Windows CI step. Two installed-name workers connected through Sentinel. An initial tick produced no samples. Four opted-in memory lanes continued across unchanged discovery and cleared on Recover. A live thread creation test missed a new thread during one run. After replacing the coarse snapshot clock with [precise FILETIME](https://learn.microsoft.com/en-us/windows/win32/api/sysinfoapi/nf-sysinfoapi-getsystemtimepreciseasfiletime), ten consecutive lifecycle reruns plus the full suite passed. Reuse, numeric reset, changing interface index, denial, wire overflow, partial scans and admission limits also have fixture coverage. The test did not force Windows to recycle an actual PID.

One production catalog call each returned the following sanitized counts. The byte counts include the JSON envelope and exclude the newline. No samples were requested. Counts vary with host activity.

| Source | Admitted | Bytes | Exclusions |
|---|---:|---:|---|
| Network | 629 | 369,035 | 190 interface fields omitted. All ten UDP descriptors available |
| Process | 640 | 416,094 | 103 denied opens and 366 unprobed candidates, at most 7,320 additional fields |
| Thread | 384 | 244,701 | 281 denied opens, 32 gone at probe and 11,230 unprobed candidates, at most 67,380 additional fields |

Two documented additions avoid wildcard expansion. [GetUdpStatisticsEx](https://learn.microsoft.com/en-us/windows/win32/api/iphlpapi/nf-iphlpapi-getudpstatisticsex) supplies IPv4 and IPv6 [UDP totals](https://learn.microsoft.com/en-us/windows/win32/api/udpmib/ns-udpmib-mib_udpstats) and listener-table sizes with no endpoint details. The on-demand test validated ten returned samples against the catalog. [GetSystemTimes](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getsystemtimes) supplies a derived CPU busy fraction. Kernel time already includes idle time. The provider declines multi-group machines, resets on gaps and rejects impossible deltas. The broader PDH explorer remains metadata-only for unclassified families.

Node 24.18.0 ran tests/explorer.mjs against T9 1109928 using its recordings, model, sentinel and directory TypeScript sources. Production memory replay showed 13 descriptors and zero observations for catalog, four observations for baseline. Three synthetic catalogs of 8,192, 8,192 and 1,627 descriptors verified paging, replacement, stale choice rejection and duplicate-generation rejection. The original private inspection files below were then replayed separately after wrapping each existing Reply in Ok in memory. T9 indexed the 12 sources together, 18,011 series over 141 pages, 35,395 observations read independently and 7,525,620 bytes in the largest converted file. No raw captures or identities were exported. This exercises the reader and directory logic. WebView performance, retention and interactive journeys remain with T9 and T8.

Both PowerShell controllers rejected a held shared slot before preflight. No new physical performance windows, low-level sensor trials or traces ran for this addendum. Keep T8 integrated qualification, hardware replacement and desktop acceptance open. No new dependency, privilege or lockfile changes.

## What the machine returned

Windows 11 build 26300, AERO X16 1WH, BIOS FB0A, SMBIOS 3.7, Ryzen AI 7 350, 8 cores and 16 logical processors, two 16 GiB DIMMs and two NVMe SSDs. Signed-driver inventory reported AMD graphics 32.0.32029.2010, NVIDIA RTX 5070 Laptop 32.0.16.2101 and NPU Compute Accelerator 32.0.20102.4480. Rust 1.99.1 MSVC, Windows SDK 26100, windows 0.62.2, windows-sys 0.61.2. Existing caller token, no privilege adjustment, external monitor software, control writes, induced faults, tracing or synthetic hardware load. Dependencies and packaging limits are in the runbook.

One sequential release inspection used the T0 host, background admission and separate stdio workers. One sample per group, two for rate groups at their default requested intervals. Counts describe separate snapshots, including per-instance expansion. The 18,011 descriptors and 17,902 final good values are neither simultaneous nor unique physical quantities. Good means a contract-valid report, not independent sensor calibration.

| T1 | Source | Series | Final good | Observation or gap |
|---|---|---:|---:|---|
| 01, 04, 06 | core | 156 | 155 | Processor Information 108, Processor 17, paging file 2, memory 6, cache 1, system 5, meter 16, thermal zone 1. Compressed Page Size unsupported |
| 02, 06, 07, 09 | inventory | 437 | 428 | 112 CPU-set fields, 200 signed-driver fields, 15 present USB devices. Two null Win32_Battery capacities and seven absent drive letters |
| 03 | process | 6,920 | 6,840 | 346 task anchors. Four disappeared. 135 denied opens in final snapshot |
| 03 | thread | 8,190 | 8,190 | 1,365 anchors at the whole-task limit. 2,250 denied and 32 gone during enumeration. Filter by PID |
| 03 | gpu | 1,245 | 1,245 | 957 engine, 276 process-memory and 12 adapter-memory series. 175 instance rows denied for process attribution |
| 04 | memory | 13 | 13 | Physical and committed pages, kernel/cache, page size, handles, load and commit pressure |
| 05 | network | 809 | 809 | 41 interfaces including virtual and loopback, IPv4 and IPv6 statistics. No address or port payload |
| 06 | power | 12 | 11 | On AC, estimated time remaining unavailable. Active plan GUID retained locally |
| 07 | disk | 64 | 64 | 24 physical and 40 logical PDH series including totals. Separate CIM capacity, partition, filesystem, health and firmware |
| 08 | events | 27 | 9 | Nine successful counts, no matching records in the 24-hour lookback. Nine latest events missing |
| 09 | display | 12 | 12 | One active path, 2560 × 1600, reported 165.001 Hz, 8 bits/channel. HDR unsupported on this path |
| 09 | audio | 126 | 126 | Eleven active render endpoints, ten capture endpoints and 41 enumerated sessions. No audio content acquired |

The [System battery interface](https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-system_battery_state) reports signed rate. Windows reported 0 mW at inspection. ROOT/WMI provided 134 cycles and 59,439 mWh full versus 76,088 mWh design on the same battery. Derived ratio 78.12%. These are firmware estimates. The Win32_Battery omissions remain explicit. No discharge, transition or endurance test. Energy Meter domains overlap. The nearly constant system meter observed in First Light remains unqualified. The ACPI zone is unmapped. Effective clock, calibrated CPU die temperature, fan speed, calibrated platform watts and actual NPU utilization remain open.

## Discovery and limits

T1.10 returned 219 families, 4,080 counter definitions and 14,837 instance entries without truncation. Windows [enumerates names and instances](https://learn.microsoft.com/en-us/windows/win32/api/pdh/nf-pdh-pdhenumobjectitemsw) separately. Of 45 candidate paths, 35 matched production selections, seven expensive GPU paths and two experimental thermal/power paths. The other 4,036 definitions are unclassified and not sampled. One requested compression path was absent. The explorer preserves native names, duplicate instance entries and accessible selection metadata. No non-English installation was tested physically.

| Localized object on this system | Definitions | Instances |
|---|---:|---:|
| Processor / Processor Information | 15 / 29 | 17 / 18 |
| System / Memory / Cache | 17 / 36 / 29 | singleton |
| Process / Thread | 28 / 12 | 477 / 11,411 |
| PhysicalDisk / LogicalDisk | 21 / 23 | 3 / 5 |
| GPU Engine / Adapter Memory / Process Memory | 2 / 3 / 5 | 1,078 / 4 / 110 |
| Network Interface / Paging File | 22 / 2 | 2 / 2 |
| Energy Meter / Thermal Zone Information | 3 / 4 | 16 / 1 |

Process ownership changes between calls. Permission and cap diagnostics are separate from quality counts. No inference of zero for blocked tasks. Limiting discovery to accessible tasks means missing protected processes and their GPU rows. No bytes per connection, ETW, SRUM or thread-level GPU attribution. GPU engine strings and display LUIDs do not establish vendor or display-routing equivalence. Unlettered or remounted disks require rediscovery. PDH instance and CIM object identifiers are source-local, with no inferred durable crosswalk. SMART wear, remount/replacement and storage reliability counters need separate T2 verification.

WHEA-Logger, Kernel-Power 41, EventLog 6008, display recovery, NVMe/AHCI resets, disk retry, Kernel-PnP 219 and bugcheck are bounded lookback queries. At most 64 records per filter, plus the latest record's system fields. The latest record is a historical snapshot. The live event series only admits the newest occurrence inside a continuous host interval and uses creation FILETIME to calculate sample age. Multiple matches in one interval can coalesce. Deduplicate on provider, record and creation time across reads. No assertion of complete event history or validation of a real fault payload. No microphone stream, remote endpoints, message bodies, window titles or personal files read. Device labels and raw PDH names are private.

## Short observer costs

Release cost.ps1 at 7c07ebf, before separating live and historical events, ran three passes then two more. Accepted 53 of 60 windows. Seven were excluded when other work appeared. The harness checks for common local build, collector and benchmark processes before, during and after a window. Short-lived and unrecognized work can escape detection. Private accepted.jsonl files are under cost-d9826888-c59e-400b-9a65-c16ce96c0ad3 and cost-f20c2839-d9ac-4696-8bfc-7184a7bb83b7 in captures. Earlier development runs are excluded.

Elapsed columns are mean ± sample SD in milliseconds. Discovery includes initialization and the PDH warm-up. Final read is the last direct leaf call. CPU is mean process CPU milliseconds after discovery across all samples in a window including contract checks, with roughly 15.6 ms timer granularity. A zero is below resolution. Peak working set is the largest observed per-process high water mark including discovery. Rate groups used two reads with a one-second wait for core/network/disk or two seconds for process/thread/GPU. Others used one read.

| Group | Windows | Discovery ms | Final read ms | CPU ms | Peak MiB |
|---|---:|---:|---:|---:|---:|
| Core | 5 | 445.58 ± 30.14 | 18.42 ± 9.09 | 25.00 | 19.3 |
| Memory | 5 | 0.40 ± 0.04 | 0.15 ± 0.05 | 0 | 12.8 |
| Network | 5 | 3.36 ± 0.90 | 1.80 ± 0.20 | 9.38 | 14.6 |
| Disk | 4 | 389.89 ± 21.78 | 1.17 ± 0.34 | 3.91 | 19.2 |
| Power | 5 | 0.75 ± 0.18 | 0.15 ± 0.05 | 0 | 13.1 |
| Process | 5 | 49.83 ± 3.98 | 32.06 ± 3.87 | 90.62 | 28.8 |
| Thread | 3 | 60.07 ± 6.41 | 49.73 ± 8.53 | 104.17 | 30.7 |
| GPU | 4 | 374.22 ± 22.16 | 5.20 ± 0.32 | 11.72 | 22.9 |
| Events | 5 | 385.90 ± 53.81 | 375.87 ± 24.12 | 0 | 13.4 |
| Display | 5 | 0.16 ± 0.01 | 0.11 ± 0.17 | 0 | 12.8 |
| Audio | 5 | 22.96 ± 2.31 | 19.25 ± 2.02 | 12.50 | 16.9 |
| Inventory | 2 | 2160.96 ± 46.02 | 2197.13 ± 25.86 | 15.62 | 19.7 |

Keep inventory and event lookbacks off the fast path. These short diagnostics exclude supervisor, IPC, OS service CPU, storage and UI costs. They do not establish a whole-app CPU percentage, absence of GPU wakes, sustained efficiency or performance under a matched workload.

## Validation

Rustfmt, Clippy with warnings denied, locked release build and 13 tests passed. Tests exercise localized multi-strings, invalid buffers and status, finite values, missing and decreasing counters, identity reuse, historical event exclusion, cancellation, unknown/duplicate requests, clock gaps, denied/unsupported/gone and subsequent recovery, recorded live memory replay through Tape and Hub, stale expiry, incompatible generations and corrupt recordings. The access and lifecycle fixtures are synthetic. Live captures exercised actual permissions, task churn, capped enumeration and successful worker shutdown. Physical unplug, device reset, driver crash, AC transition, sleep/resume, high-load accuracy, external OLED, tray and home network remain untested.

The private inspection directory under crates/windows-native/captures is windows-eea1b121-eea6-4b5f-bc77-03ac720d2836. coverage.json SHA-256 is 15F3F1137A5CB3C3F8FC4D1CBB07BDD3A6455D8F7FAAC1E8DEA4A9E3433D6A67. Only this sanitized receipt enters Git. The machine-readable local inventory is reproducible with inspect.ps1. ReserveGuard checked both drives before bounded writers. This monitoring rule cannot enforce a quota on other applications, cloud tasks or already-running processes.
