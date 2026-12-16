# Native Windows providers for Sentinel v1

This Windows x64 Rust crate implements T1.01–T1.10 as twelve separately selectable sources. See [physical evidence and gaps](../../docs/evidence/windows-native.md). It uses the repository's [Sentinel v1](../sentinel/src/v1.rs), [runtime](../sentinel/src/runtime.rs), [worker](../sentinel/src/worker.rs) and [replay SDK](../sentinel/src/sdk.rs). No service, listener, driver installation, hardware control or monitoring application is required.

Start with the [production manifest](registration.json) and [T10 integration guide](T10.md) for bounded catalogs, policy and T9 replay. The following broad inspection commands are opt-in diagnostics. Keep physical trials on hold during other owners' qualification windows. The outer inspection and cost scripts take the shared Windows mutex `Global\AstralForge.Qualification.v1` before preflight. An existing or denied slot stops the script. The lock does not authorize hardware work.

## Local use

Use PowerShell 7 and Rust MSVC with the Windows SDK. Run commands in this directory. Keep private output under the ignored captures directory. On AERO check ReserveGuard before building, with live headroom on both fixed drives. The build allowance below covers this crate with an existing Rust installation and cached dependencies. Reassess for a different toolchain, caches or target directory.

~~~powershell
powershell.exe -NoProfile -File "$env:LOCALAPPDATA\AeroStorageWatch\ReserveGuard.ps1" -EstimatedCBytes 1610612736 -EstimatedDBytes 0
if ($LASTEXITCODE) { throw 'Storage reserve' }
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
cargo build --locked --release -j 2
.\inspect.ps1
~~~

The script runs one group at a time and prints its new private output directory. Open coverage.json for counts and health, explore.jsonl for each localized object, counter policy and observed instance list, or the individual group JSONL files for versioned catalogs and batches. PDH objects can be singletons with zero named instances. The lists describe discovery, not a guaranteed Cartesian product. The explorer uses Windows' localized enumeration and resolves the allowlist with [PdhAddEnglishCounterW](https://learn.microsoft.com/en-us/windows/win32/api/pdh/nf-pdh-pdhaddenglishcounterw) and counter metadata. Discovery does not sample all counters. Experimental meter and unmapped zone data must stay out of safety decisions. Unclassified entries require semantic review. Access failures are explicit, including the privileged policy for a denied object. Discovery is point-in-time and can load installed performance extensions.

For one source, capture accepts a group, sample count (1–60), optional interval in milliseconds and optional target PID for process, thread or GPU attribution. Wait time is added after each read, with up to 120 seconds of requested sleeps. Use the catalog's cadence limits. The first rate sample is a reset. These examples write only to stdout.

~~~powershell
.\target\release\astral-windows.exe capture core 2 1000
.\target\release\astral-windows.exe capture thread 2 2000 $PID
.\target\release\astral-windows.exe summary memory
~~~

Capture launches a fixed child without a shell, admits one background source through T0 and reads one bounded request at a time. Its two-entry hub has a 32 MiB budget. Worker timeout is 15 seconds per request. Maximum CLI lease is 180 seconds. Each capture uses a conservative invocation-local identity. Do not join separate CLI runs by boot or assume simultaneity. Use a shared boot and run stamp in the application. Summary times an individual leaf directly. Run cost.ps1 separately for quiet-window diagnostics, without builds, benchmarks or conflicting collectors. The script stops only its own observer on detected contention. Its process checks cannot detect every workload or protect other applications. No benchmark, privileged trace or hardware stress is started.

Both scripts assume the AERO checkout and output are on C when applying the installed guard. Budget 512 MiB C for inspection and 16 MiB C for cost, zero D. No automatic upload or retention service. Review and remove only your own unneeded captures. Private data can include process and network instance names, device descriptions, active plan GUID, topology, local paths, PIDs and timestamps. Hashes are local correlation aids, unsuitable for anonymization. Never publish the captures or the private manifest.

For each System log category the count is capped at 64 over 24 hours. The latest record is a historical summary. Only the newest occurrence in a continuous interval can enter the live timeline. Its sample age comes from FILETIME. First samples and gaps never backfill events. Multiple occurrences in one interval can coalesce.

## Host integration

Instantiate WindowsProvider with an allowlisted group and a host-supplied boot epoch in a trusted leaf. The executable accepts serve GROUP BOOT for typed stdio or reads ASTRAL_WINDOWS_GROUP, ASTRAL_WINDOWS_BOOT and optional ASTRAL_WINDOWS_PID from a dedicated child environment. Avoid mutating global environment variables inside a multithreaded application. The standalone capture command configures only its own process before starting threads. Use T0's serve and Worker with a trusted install manifest. Application packaging must bind fixed group and boot configuration before enabling auto-start. Never accept executable paths or management requests from the UI.

Use Initialize, Discover, Sample with explicit IDs, Health, Recover and Shutdown. Unchanged discovery preserves the current generation and intervals. A replacement or explicit recovery starts a fresh generation. Providers validate the host clock, reject duplicate/unknown series, and return only the requested subset. Each acquisition shares one native snapshot within the group. Asking for fewer IDs reduces output, not all acquisition work. Poll groups independently through the T0 scheduler. Stop and rediscover after device changes, resume, PID churn or a rediscover diagnostic. Retain catalogs with batches. Unavailable descriptors that recover require rediscovery before publishing good values. A sample interval is the elapsed host request interval, not evidence of the device's internal refresh rate. Age zero denotes the current host observation, with unknown upstream age. Do not treat repeated values as proof of freshness.

| Group | Default interval | Scope |
|---|---:|---|
| core | 1 s | GetSystemTimes plus diagnostic PDH processor, system, cache, paging, memory, experimental meters and zones |
| memory | 1 s | GlobalMemoryStatusEx, GetPerformanceInfo, pages and page size, commit pressure |
| disk | 1 s | PDH physical and logical instances, rates, latency and queue lengths |
| network | 1 s | IP Helper per-interface cumulative and derived data, TCP, UDP and IP v4/v6 |
| power | 5 s | AC, saver, active scheme, aggregate battery and firmware estimates |
| process, thread | 5 s | Toolhelp32, limited query handles, PSAPI, CPU time and TCP ownership. Broad scans on demand. Use a PID filter for targeted polling |
| gpu | 5 s | On-demand PDH engine and memory instances, process identity when accessible |
| display | 30 s | Active paths, source dimensions, adapter LUIDs, refresh and advanced color |
| audio, events | 30 s | On-demand Core Audio metadata or bounded System log lookback |
| inventory | 300 s | On-demand CPU sets, SMBIOS, CIM hardware, drivers, storage, battery and SetupAPI USB |

T0 allows 8,192 series and 8 MiB per frame. Tasks are kept whole up to the series limit. Use the PID option when diagnostics report task_limit. The thread snapshot and process snapshot can differ. No global sum of GPU engines, overlapping power domains, volumes and disks, or virtual and physical interfaces. CPU percentages use the active logical processor denominator. Parent and audio creator PIDs are snapshot references only. Task identity requires boot, PID or TID and creation FILETIME. TCP attribution counts established connections. Process I/O covers all I/O. [PrivateUsage](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-process_memory_counters_ex) is private committed memory. Counters are exact decimal strings. Deltas use monotonic elapsed time and break across resets, gaps and identity changes.

Use exclusive budget keys pdh.windows.core, pdh.windows.disk and pdh.windows.gpu for the corresponding worker. Coordinate Phase 1 and T3 before enabling these reads. Route equivalent live series through one owner, retain the Phase 1 import bridge and avoid dual polling. T2 owns deeper storage and sensor qualification, T5 owns opt-in network traces, T7 owns history, T8 owns independent qualification and T9 owns UI integration. No shared collector was rewired in T1.

The locked dependencies include Microsoft's windows and windows-sys Rust bindings and Serde JSON. Windows system libraries remain OS supplied. No vendor SDK, restricted artwork or licensed source is bundled. Review locked dependency notices and repository distribution rights before packaging.
