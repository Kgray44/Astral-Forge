# T5 · ETW diagnostic evidence

2026-12-14 · AF-001, AF-010, AF-011 and AF-013 · [Operator guide](../../crates/etw/README.md)

Initial implementation and recording at `41a497b` on Sentinel v1 `0713d28`. Final standalone session preflight and cost harness at `a6d1878`. Branch `codex/events-t5` uses [T0 #2](https://github.com/Kgray44/Astral-Forge/pull/2). [T5 #10](https://github.com/Kgray44/Astral-Forge/pull/10) covers the isolated adapter. Phase 1 and the shared roadmap in #4 have separate owners.

## What the tests establish

| Scope | Evidence |
| --- | --- |
| T5.01 and T5.09 | LOCALLY_VERIFIED for bounded Windows real-time memory tracing, owned stop, denial, conflict, cancellation, forced controller exit, recovery and restart. A live 900 ms Memory capture with a 1 μs trigger retained five events and reported triggered. Synthetic saturation tests exercised pre-trigger rotation and backpressure. |
| T5.02–05 | IMPLEMENTED with synthetic scheduling, thread reuse, I/O, TCP and interrupt observations. Access DENIED for the relevant providers on this token. No claim of live scheduler, disk, network, DPC, ISR or driver attribution accuracy. |
| T5.06 | LOCALLY_VERIFIED for observed memory information and contiguous allocation/free records. No induced pressure. Swap, paging, page-fault and other allocator coverage needs a matching event and authorized trace. |
| T5.07–08 | Sentinel Hub and recorded Tape replay passed. A synthetic Runtime case checks admission, exact occurrence time and lease revocation. Synthetic T4 CPUStartQPC, GPU busy, run mismatch, radius and creation-time checks passed. The shared ETW budget rejects a second session. No PresentMon or game launched. |
| T5.10 | Process overhead is scoped to the trials below. Expensive trace qualification, physical frame impact, power, dGPU sleep, driver matching, T8 acceptance and integration with the Phase 1 host remain open. |

Environment was the AERO X16, Windows x64 build 26300, 16 logical processors, AC, Rust 1.99.1 MSVC and Cargo 1.99.1. The non-elevated token reported Performance Log Users membership. Inventory came from TDH, installed manifests and token checks. These are Windows OS reports. No vendor sensor software, privileged service, hardware controls or performance workload was installed or started.

The CLI captured Kernel-Memory information (event 1 v1), contiguous allocations and frees. A 1,100 ms diagnostic returned six events including two memory snapshots and four allocation/free records. No rejected records or reported ETW or application drops. The [four-event recording](../../crates/etw/fixtures/memory-info.json) came from a separate 2,100 ms MemoryInfo run. Boot and run are aliases. QPC and UTC bases were shifted by constants, token details removed and verification set to Recorded. Relative timestamps, page counts, CPU indices, alignment and sequence are retained. The replay test checks all four commit counts and timestamp agreement to one microsecond. No raw buffer or private trace is in Git.

The Windows controller returned Denied during EnableTraceEx2 for Kernel-Process, Kernel-File, Kernel-Disk and Kernel-Network. Scheduling, DiskRequests, Faults, Interrupts and FrameContext were denied at system session startup. The final access sweep used 350 ms requests and checked the session list after each attempt. A separate test confirmed that a mismatched recovery nonce did nothing, competing StartTrace was refused, and cancellation allowed immediate reuse. In a second test a 4,500 ms MemoryInfo controller was deliberately interrupted after a competing request returned Conflict. Only that test process was stopped. The T5 name was absent at the next check after 600 ms, and a 1,200 ms restart emitted a two-event Tape. This tests controller loss while the watchdog survives. No shutdown guarantee if both processes are forcibly removed.

## Observer cost

The [sampler](../../crates/etw/examples/overhead.py) ran the optimized CLI with a 1,200 ms sleep baseline or a 1,200 ms observation, three repetitions per mode with rotated order. No generated hardware load. Only the CLI and its helper are counted. CPU is lifetime kernel plus user time from GetProcessTimes. Sampled maxima sum simultaneous working sets and handle counts at roughly 120 ms intervals. Elapsed time includes launch, discovery, shutdown and polling delay. Shared pages may be counted twice. Requested ETW pool ceiling was 4 MiB, outside the process RSS. There were no file-backed traces. Output bytes are stdout summary size, not a disk-write measurement.

| Mode | Elapsed ms | CPU ms | Peak sampled RSS bytes | Peak handles | Output bytes | Enabled μs | Events |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| idle | 1250 | 46.875 | 12652544 | 143 | 0 | — | — |
| memoryinfo | 1407 | 156.25 | 32808960 | 338 | 766 | 1201614 | 2 |
| memory | 1406 | 109.375 | 32833536 | 338 | 897 | 1203989 | 6 |
| memory | 1391 | 93.75 | 32829440 | 338 | 900 | 1199535 | 6 |
| idle | 1281 | 62.5 | 12656640 | 143 | 0 | — | — |
| memoryinfo | 1437 | 171.875 | 32849920 | 338 | 765 | 1201274 | 2 |
| memoryinfo | 1421 | 109.375 | 32845824 | 338 | 766 | 1202329 | 2 |
| memory | 1390 | 156.25 | 32882688 | 338 | 905 | 1203967 | 9 |
| idle | 1265 | 31.25 | 12656640 | 143 | 0 | — | — |

CPU as a fraction of 16 logical processors, mean ± sample standard deviation, was 0.23% ± 0.08 percentage points idle, 0.64% ± 0.14 MemoryInfo and 0.54% ± 0.15 Memory. The calculation is 100 × CPU ms / (16 × elapsed ms) per run. The spread, 15.625 ms CPU accounting steps and short windows do not establish a reliable ranking or steady-state CPU overhead. All six captures returned records without reported losses. Maximum sampled RSS was 12.07 MiB idle, 31.33 MiB MemoryInfo and 31.36 MiB Memory. The host measurement script, OS producer cost outside these processes, energy, storage traffic and effect on other applications are unmeasured.

Several attempts were deferred or discarded due to concurrent activity. An earlier sampler included non-CLI children and raced process exit. Those runs were excluded. The final series monitored builds and other trials before, during and after each sample, waited through contention and kept only completed observations. Sampling cannot detect all short-lived work. No other worker was stopped. Storage admission used Windows PowerShell ReserveGuard on both drives, up to 512 MiB on C and zero on D for each build, 16 MiB on C and zero on D for sampling. The 30 GiB per-drive reserve is a monitoring rule. It cannot enforce quotas on external applications, cloud tasks or previously started writers.

Release binary SHA-256 for these trials was `8afeac1b373f3539e2c3b6f5f0d2743f5a8af71d16db8cb15298e9b56c0b14eb`. Fixture SHA-256 was `9307673cc38d2146d2af396dcaec800e59cb6da555d7cb1a32b52352afe88513`. The table contains all accepted raw process measurements. Unredacted events were never written to disk.

## Reproduce

From `crates/etw` after the [reserve check](../../crates/etw/README.md#first-capture), run the following commands.

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
cargo build --locked --release
.\target\release\astral-etw.exe discover MemoryInfo
```

The suite runs 14 automated tests on Windows. The separate native test requires a quiet authorized Windows session. Do not run it in CI. It briefly owns the T5 name. Use `cargo test --locked --lib native_ownership_and_cancellation -- --ignored`. Verify the T5 name was free beforehand and absent afterward. Use `python -B examples/overhead.py` for the local comparison if the AERO guard and psutil are already available. Do not launch other builds or trials during it.

## Boundaries and sources

The native adapter uses Windows system APIs via windows-sys 0.61.2 and the existing Sentinel, Serde and serde_json dependencies. No vendor SDK, symbols, restricted assets, ETL file or third-party executable is bundled. See Cargo.lock for actual versions. Preserve dependency license notices for redistribution. The optional cost sampler uses existing Python and psutil 7.2.2. Production adoption still needs trusted worker wiring. T4 owns presentation tracing. A joint capture needs a single approved acquisition plan, common host epoch, identity and clock. An association provides a reason to investigate, never proof of cause.

The session design follows [StartTraceW](https://learn.microsoft.com/en-us/windows/win32/api/evntrace/nf-evntrace-starttracew), [ControlTraceW](https://learn.microsoft.com/en-us/windows/win32/api/evntrace/nf-evntrace-controltracew), [event ID filters](https://learn.microsoft.com/en-us/windows/win32/api/evntprov/ns-evntprov-event_filter_event_id) and [system trace configuration](https://learn.microsoft.com/en-us/windows/win32/etw/configuring-and-starting-a-systemtraceprovider-session). Classic decoders use [CSwitch](https://learn.microsoft.com/en-us/windows/win32/etw/cswitch), [ReadyThread](https://learn.microsoft.com/en-us/windows/win32/etw/readythread), [DiskIo completion](https://learn.microsoft.com/en-us/windows/win32/etw/diskio-typegroup1), [initiation](https://learn.microsoft.com/en-us/windows/win32/etw/diskio-typegroup2), [DPC](https://learn.microsoft.com/en-us/windows/win32/etw/dpc), [ISR](https://learn.microsoft.com/en-us/windows/win32/etw/isr), [Image](https://learn.microsoft.com/en-us/windows/win32/etw/image-load) and [hard faults](https://learn.microsoft.com/en-us/windows/win32/etw/pagefault-hardfault). Check local manifest layouts with `(Get-WinEvent -ListProvider Microsoft-Windows-Kernel-Memory).Events` and the corresponding Process, Network, File or Disk provider. Unverified versions need reference traces before expanding the allowlist.
