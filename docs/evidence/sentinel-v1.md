# Sentinel v1 · T0 verification

2026-12-14 · LOCALLY_VERIFIED for the shared library and reference read path. Base `5b12fe8`, first contract `d1cc021`, implementation `776730f`, runtime under final measurement [0713d28](https://github.com/Kgray44/Astral-Forge/commit/0713d28d10777f25bd17bc8cbcdfbc17323f8ac2). The measurement harness gained bounded retries and a pair count after that commit. [Integration guide](../design/sentinel-v1.md) · [PR #2](https://github.com/Kgray44/Astral-Forge/pull/2).

## What ran

Windows build 26300, 16 logical processors, Rust and Cargo 1.99.1. Locked offline dependencies. Debug profile with debug information and incremental compilation disabled. Windows and Ubuntu [hosted checks](https://github.com/Kgray44/Astral-Forge/actions/runs/49372371331) passed at 0713d28. The separate [contract run](https://github.com/Kgray44/Astral-Forge/actions/runs/49368111784) passed before the runtime was published.

| Scope | Result | Limits |
|---|---|---|
| T0.01–02 | Wire version rejection, cancellation, exact u64 decimal counts, seven metric kinds, histogram validation, quality and null rules, invalid values and units, widths 1–64 | Validate physical meaning and source conversions in each adapter |
| T0.03–04 | Synthetic identity across device classes, boot, task reuse, aliases, disappearance, generation replacement, evidence links and dependency failure | Resolver consumes authoritative opaque anchors. No device serial collection or physical hotplug trial |
| T0.05 | Two independent clocks, jitter, adaptive rate, sequence and wall gaps, age expiration, order, queue saturation, ring eviction and consumer loss | No system sleep or clock changes induced |
| T0.06 | Real child processes exercised initialization, exit, delayed response, deadline, mid-call cancellation, restart and clean stop. Synthetic access denial left the other provider usable | Trusted leaf worker only. No kernel hang, hardware driver failure or hostile plugin trials |
| T0.07 | Same-name exclusions, preferred-source conflict, fallback, source switch and original sequence preserved | Synthetic values. No physical sensor equivalence inferred |
| T0.08 | Three batches of 4,096 deterministic series. Two retained, one eviction reported. Replayed sanitized Windows fixture and rejected damaged and incompatible recordings | Bounded correctness simulation. No sustained throughput claim |
| T0.09 | Simulated denied high-rate access, ETW, profiling, workloads, low-level access, disk pressure, joint reservations, expiry and revocation | No traces, stress, elevated operation, power changes or tuning |
| T0.10 | Discovery, health, live data, history, subscriptions, event windows, recording and native batch import | Phase 1 fixture follows the schema checked on branch revision `bfea0cb`. No application database, Tauri IPC or UI changes |

The Rust suite ran 24 tests plus the separate process isolation harness. Formatting, strict Clippy, the fixture and original recording replay commands, roadmap parsing, local documentation links and the three First Light safety tests passed. The isolated checkout used the existing Python dependencies from the configured laptop checkout for the safety tests. The reference worker test uses real OS data on Windows and checks unsupported responses off Windows. CI establishes build and protocol compatibility. Independent integrated qualification remains with T8.

## Read-only reference adapter

The only live API used for T0 signals was Microsoft [GetPerformanceInfo](https://learn.microsoft.com/en-us/windows/win32/api/psapi/nf-psapi-getperformanceinfo), through the PSAPI wrapper in windows-sys 0.61.2. [PERFORMANCE_INFORMATION](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-performance_information) provides ProcessCount, ThreadCount and HandleCount. All three are instantaneous system-wide OS gauges in counts. No per-process attribution, names or paths. Standard-user path, no elevation requested. Availability is probed at discovery. Access failures and unsupported systems have explicit states.

Five initial 1 Hz snapshots returned 15 good values and replayed exactly. That functional check occurred during other work and is excluded from cost results. The [test fixture](../../crates/sentinel/tests/fixtures/psapi-process-count.json) retains one aggregate series with 457, 460, 475, 466 and 465 processes. The run and boot are generic fixture labels. The first monotonic time was subtracted from each reading, UTC was replaced with the same relative time and the other signals were removed. These timestamps cannot be used for external correlation.

No CPU die, GPU, NPU, battery, disk, network, external OLED, tray, router or vendor driver measurements were qualified here. ACPI zones remain unmapped. Hardware-specific adapters, device discovery and equivalence checks belong to their provider owners.

## Short observation cost

Three idle and three sampling windows, each about 4.5 seconds. Order was idle, sample, sample, idle, idle, sample. Each active process collected five three-series batches at 1 Hz, then encoded and replayed the recording. The idle process initialized the empty runtime and slept for four seconds. The harness polled the example process every 200 ms. Memory and handles are sampled maxima. CPU is the last sampled cumulative process time before exit and excludes work between that sample and termination. The timer for each acquisition covers the host tick through ingestion. It excludes encoding the tape, replay and writing stdout.

| Observation | Idle | Sampling |
|---|---:|---:|
| Sampled peak working set, MiB, mean ± sample SD | 12.152 ± 0.010 | 12.855 ± 0.021 |
| Sampled CPU time, ms, mean ± sample SD | 20.83 ± 9.02 | 26.04 ± 9.02 |
| Sampled peak handles, each run | 148 | 148 |
| Output bytes per recording | 0 | 4,445 |

Across 15 batches the acquisition median was 502 µs, range 328–678 µs and mean 494 ± 98 µs. CPU time moved in 15.625 ms increments. These short observations cannot establish a CPU percentage improvement, passive power, long-term memory use, UI impact or performance qualification. The harness checked common build and benchmark processes before and after each window and sampled for overlapping builds. It cannot detect all concurrent activity. It stopped incomplete attempts and retained only clean windows in the reported set. Two complete pairs came from the first set below. After the time limit the final pair ran separately. Earlier exploratory attempts are excluded.

Private files under the task worktree's ignored `.private/sentinel-t0` are local only. SHA-256 receipts follow.

| Relative file | SHA-256 |
|---|---|
| observation-1797275608.json | `CFA018E6F9DC03303FABA81262F4387BA4D3F8B68A895CB8C9113D74DFB6ED73` |
| cost-1797276443/cost.jsonl | `CA149DBA913380AEB08098FFE18B6BB6CDC6850ECB0EAD454DBAFFF1DF26DF1D` |
| cost-1797276566/cost.jsonl | `9E4EF4A47C065EB12580C9A9AD2D18A138908822E75C90547118E72537E7F90D` |

Windows PowerShell ReserveGuard checked separate 30 GiB floors for C and D. Estimates were 768 MiB on C for focused offline builds, 128 MiB for small worktree, source and Git operations and 16 MiB for a cost set, zero on D. A cancelled CIM check stopped a build before compilation. The guard passed again before retry. These checks monitor planned allocations. They cannot enforce a quota or stop external applications, cloud tasks or already-running processes.

## Dependency boundary

No vendor SDK, PSAPI DLL, driver, licensed asset or private capture is bundled. Cargo metadata on the locked tree reports MIT or Apache-2.0 for serde, serde_json, windows-sys and most supporting crates. memchr offers Unlicense or MIT, zmij uses MIT, and unicode-ident also requires Unicode-3.0. Preserve applicable notices at distribution and review the final product dependency set. The crate is marked publish=false. No third-party software was installed on the laptop.
