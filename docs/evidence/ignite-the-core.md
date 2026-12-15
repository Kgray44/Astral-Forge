# Ignite the Core · verification ledger

**IN_PROGRESS** · 2026-12-14 · [draft PR 3](https://github.com/Kgray44/Astral-Forge/pull/3). Base main `5b12fe8` retains the Phase 0 implementation, probe, captures and [evidence](first-light.md). Owner approval to develop the initial visual direction is separate from acceptance of this revision. No Phase 2 implementation or tuning.

## Licensed integration review · 2026-12-15

**OWNER_ACCEPTED** for the visual direction and presentation reviewed in the licensed desktop through `6f6e58c`. The owner explicitly closed visual review. Keep technical accessibility, presentation timing and physical qualification separate. The current [integration PR](https://github.com/Kgray44/Astral-Forge/pull/28) builds on #23 and #16. See the [operating guide](../operations/fusion-t10.md) for the additional profiles.

* T10 and T8 matched the licensed desktop and six companions, 24 inputs, 13 controller files and embedded payloads for `6f6e58c`. One ordinary Standard launch was visible and responsive. The owner interacted with that build and exited. It predates the later Graphics and Windows policies.
* After that review the single endpoint canvas was carried into both centerpieces. Private offline playback used recorded snapshots and simulated desktop IPC at 1024 × 660. All four complete startup paths reached the expected centerpiece and depth. The two globe layouts accepted pointer capture, displacement and release. Spatial lighting uses colored paths and the background extends behind the inspector. These checks establish state transitions and geometry only. An interrupted larger recording and a separate memory-pressure interruption are excluded.
* After the owner authorized live NVIDIA wattage, Graphics gained a dedicated PCI-bound power worker, with the original Core NVML reader disabled. The added checks exercise the five-field schema, owner conflict, cancellation, cleanup and display conversion. Driver wattage requires a live response from the selected board. Fixture values confer no hardware validation.
* The Windows profile schedules rotating pages under native limits. It does not claim the simultaneous collection of 18,011 descriptors. Latest live pages replace earlier registrations. A reused task ID cannot identify an earlier task. The Graphics projection requires fresh, compatible observations and distinguishes adapter memory, power state, busiest engine, and node temperature. No physical Graphics or Windows qualification follows from fixtures.
* T5's separate installed diagnostic service returned four additional functional observations in one attended batch with no Windows elevation prompt. Scheduling, Interrupts, Frame Context and Disk Requests join Lifecycle, Disk, Network and File aggregate. Faults had 1,004 application drops and exceeded its callback budget. The final controller also reported a disconnect. Exclude the overall run from acceptance. A later attempt stopped before launch. The service was verified stopped. This does not demonstrate the packaged desktop diagnostic path or physical overhead.
* A versioned Echo recording can now be viewed by explicit prior session. A recording replay or synthetic run change alone cannot establish a live pre-exit Dashboard match after restart. AERO physical measurements, fault recovery, source accuracy, hardware transitions, sustained cost, matched Phase 0 comparison and final integration remain open. Phase 2 has not started.

## Native coverage

Reference hardware matches First Light's AERO X16 on AC, Ryzen AI 7 350 with eight cores and sixteen logical processors, RTX 5070 Laptop, two healthy NVMe devices, Windows 11 and WebView2 158.0.4370.61. Development tools include Rust 1.99.1 MSVC x64, Visual Studio 2022 Build Tools, Windows SDK 10.0.26100.0, Node 24.18.0 and Python 3.12. Local TypeScript, public and private React production bundles and the retained Python entry point are separate from the native link step.

The public binaries from [Windows build 49368747317](https://github.com/Kgray44/Astral-Forge/actions/runs/49368747317) at `8e1c5e4` ran on the reference laptop. Source and native read paths are identical across the public and licensed frontend builds. A guarded comparison retained six native batches with 54 descriptors per batch before the watchdog stopped it. Sequence one has no valid rate baseline. Observed subsequent intervals were 828–1,016 ms. This is partial functional evidence. The aborted run provides no completed paired deltas, cold startup figure or overhead qualification.

| Requirement | Observed or implemented | Boundary |
|---|---|---|
| AF-001 CPU and energy | Windows PDH aggregate, 16 logical loads, reported frequency, CPU/APU meters, passive limit and zone | Counter frequency is not effective clock. CPU die and fan unsupported. Thermal zone identity unknown. No HWiNFO or OEM acquisition |
| AF-001 GPU and neural | NVML utilization, graphics clock, power, VRAM, temperature, mask and threshold on RTX. Energy channels present | NPU watts can read zero. No attribution of generic GPU meter, integrated or neural load. Only NVML index zero sampled |
| AF-001/007 system | Power API AC and battery, memory availability, rx/tx rates, aggregate and two physical disk read/write/queue sets | Same coverage class as First Light plus logical and individual disk detail. No unplug, sleep, hardware replacement or non-English OS qualification |
| AF-009/010 experience | Starforge handoff, Atlas subsystem focus, Signals and range reader. Licensed executable built locally. Offline design replay inspected at normal and double density | Owner visual walkthrough and licensed native motion evidence pending |
| AF-010/011 persistence and lifetime | Bounded SQLite, read-only commands, background thread, tray management, single instance | Full reserve crossing and sensor loss are simulated. No power-loss test. Multi-resolution storage tracked separately |
| AF-011/012 overhead and offline | Embedded frontend, local collection, no account, no OS startup entry | Six matched modes, observer throughput and frame evidence remain open |
| AF-014 peripherals | No inference from machine identities or empty channels | Actual OLED, cooling tray and router required |

## Partial First Light comparison

Two later AERO attempts preserved both streams before cancellation. The native adapters match `8e1c5e4` through the current candidate. Exact executable hashes for these two attempts were not retained. The overlap stop in `captures/native-1797277212076307600` left just one eligible pair. Kept it separate. In `captures/native-1797277649338587800` the reference hold tripped when the **unidentified Windows thermal zone** reached the stop threshold. The last reference row was unpaired. Neither attempt finished. Both returned `comparison_completed=false` in offline replay.

The second recording has 12 batches and 12 reference rows. SHA-256 for native is `73494926647d734e73688f043f392f3f4c521563cc719e09ed8a972e28d37361` and reference is `6dd6a4005143b6279e8dca21af6251d51cbc7e12702df1c1329ef5813f53b721`. The [offline comparison](../../probe/native_pairs.py) excludes first samples, sequence gaps, ambiguous pairing, unavailable readings and offsets ≥500 ms. Eleven pairs survived with at most 25.43 ms between recorded UTC stamps. Native timestamps precede acquisition and reference timestamps follow it. These offsets do not imply identical integration windows.

| Measurement | Median absolute difference | Largest absolute difference |
|---|---:|---:|
| CPU processor time | 0.737 percentage points | 7.655 percentage points |
| Physical memory use | 0.035 percentage points | 0.183 percentage points |
| GPU utilization | 0 percentage points | 1 percentage point |
| GPU temperature | 0 °C | 0 °C |
| GPU power | 0 W | 2.478 W |
| Physical disk writes | 0.014 MiB/s | 1.271 MiB/s |
| Network transmit | 0.052 MiB/s | 4.848 MiB/s |

The largest CPU difference coincided with the first 750 ms native rate interval. Later native intervals were 1,000–1,016 ms. First Light and Sentinel share PDH and NVML sources, so agreement cannot establish independent sensor accuracy. Network interface inclusion and rate timing differ between psutil and the non-loopback GetIfTable2 aggregate. Reconcile those before claiming parity. No overhead conclusion. Three alignment tests cover gaps, ambiguous times, validity, changed runs, units and clock order.

## Storage comparison

Private `captures/native-1797275551450486500/native.jsonl` SHA-256 `7bb3c2d1992f4e6ce0699b569b6de4b3179cba27c1214ee832cc0d06307ade6c`. Replayed the six native batches offline through `probe/native_replay.py`, SQLite 3.49.1. Three trials per codec, order raw/compressed, compressed/raw, raw/compressed. Two FULL synchronous commits each (five plus one), rollback journal, indexed bounds, close, reopen with quick_check and a full-window query with JSON decoding. All six complete comparisons matched all decoded fields.

| Codec | DB bytes | Commit pair ms | Reopen ms | Query ms |
|---|---:|---:|---:|---:|
| Plain JSON | 53,248 | 10.93–14.71 | 1.91–3.87 | 0.67–1.85 |
| zlib 3 | 20,480 | 12.78–14.46 | 1.95–3.51 | 0.87–1.03 |

2.60× smaller database in this short warm replay. First Light used a different payload, row count and trial design. Do not project long-term retention or claim CPU improvement from this. This measures a Python SQLite cross-check using the native wire payload, distinct from Rust writer latency. The Rust interrupted-transaction test exits a subprocess during an uncommitted write and verifies the preceding commit after reopening.

The unoptimized local Rust `sentinel-check replay` from `635e5a0` also ran the six frames through the shipping store on D. Same codec order, two commits and six recovered busy readings per trial. Plain database 53,248 bytes, writes 3.982–4.769 ms, reopen 1.247–1.608 ms and range query 1.295–1.776 ms. Compressed database 20,480 bytes, writes 5.684–6.706 ms, reopen 1.192–1.448 ms and range query 1.650–2.075 ms. Includes serialization in writes and decompression in query. These small warm trials verify retrieval and illustrate CPU-time tradeoffs only indirectly. They do not measure recovery from lost power.

## Inherit the Ignition

Integrated the original `fa0e460` branch, preserving the dedicated checkout, brand suite, procedural renderer, audio sources and standalone simulation. Matched the local SHA-256 manifest for the UHD HEVC master, Review.html, interactive index and brand archive. The original [production evidence](first-ignition.md) describes the 744-frame 60 Hz master. The archived performance logs confirm 701.4 ms versus 245.3 ms cold submission and 81.67–82.46 submissions per second at 1080p in that standalone preview. None is a desktop application benchmark.

At [f19c35f](https://github.com/Kgray44/Astral-Forge/actions/runs/49379342058) Windows built and ran the public native application. The test exercised replay and release, hide/show, Atlas, Flat, Signals, unsupported search, history, injected snapshot rejection, stale display, recovery, minimize, restore, tray control, second launch and exit. The CI path supports graceful graphics fallback. This verifies window and UI state, not physical GPU inactivity or sound output. TypeScript and ten Node tests passed. Separate Linux and Windows checks for Sentinel, profiling, ETW and Echo passed.

Local design review in offline Chromium used the actual private application bundle, the six recorded AERO batches and a labeled simulated transport. No live hardware claim. The first pass exposed a hard orbit edge, Atlas overflow, incorrect processor order and a cropped screenshot in the review tooling. After adjusting the mask, containing camera motion and sorting numerically, the second pass (`captures/design-1797278564241813000`) passed 11 geometry checks including 1440 × 900, 1100 × 760 at 2× and 640 × 600. Cinematic handoff reported zero tracked GPU textures and geometries. The narrow header needed the optical mark in place of the full wordmark. All captures remain private.

The next review exposed an abrupt panel reveal at the transition. Moved the actual endpoint across the window boundary on a temporary 2D plane and deferred the orbital accent. Reviewed the new approach at six times per second and repeated all 11 checks. The private 1440 × 900, 25 fps design extract `captures/design-1797279051485614700/Starforge-Review.webm` decoded all 806 frames over 32.24 seconds. The original recording includes the later viewport tests. Recorded values freeze after the sixth batch and the test harness supplies a simulated transport. This movie demonstrates the design and motion only. It does not qualify live native playback.

The local licensed debug executable with the revised handoff linked successfully, SHA-256 `2de0dbe8a3f85230d061e99cc0bef90c90aa973c58cd93e1513a2d9b59eae4d7`. Local locked offline Rust tests passed 15/15 on the AERO, including dropped chunks under simulated pressure and bounded replay. The real-device cost and journey harnesses subsequently required four consecutive cool, idle checks. The initial six-mode attempt did not reach admission. No native averages or owner acceptance are inferred.

## Integration with parallel telemetry work

Interface checkpoint reviewed against the Phase T0–T10 assignments and active worktrees. Main through `f8d3b26` incorporates T0, T5, T6 and T7, including the [T5 permission matrix](etw-access-t5.md). No trace is started by the desktop. The other branches have independent evidence and integration gates.

Offline replay using `crates/sentinel/examples/verify_ignite.rs` and T0 from `ec56e67` on the six native frames above preserved 324 observations including 49 nulls, one gap and two catalog generations. Checked identifiers, names, devices, sources, values, units, quality mapping, recorded provenance, sequence, epoch, run, UTC, monotonic and interval conversion. Three unoptimized local runs took 2,611 / 2,600 / 2,584 µs for adapter decode, validation and catalog comparison per six-frame stream. File IO and independent parity assertions excluded. This does not measure live provider overhead.

| Area | Phase 1 boundary and integration check |
|---|---|
| T0 provider runtime | Native format 1 uses ms. T0 has a one-way reader for these fields and qualities. Pin a reviewed adapter, convert to µs once, preserve provider generation and treat imported observations as recorded. Never dispatch on a bare version number |
| T1 Windows, T2 hardware, T3 GPU | Preserve single acquisition ownership. Reconcile equivalent PDH paths, volume/device anchors, NVML identities and quality before switching providers. Do not launch a second vendor or low-level sensor stack. T2's reported storage health access is separate from the older denied CIM path |
| T4 graphics, T5 ETW, T6 profiling | No session started here. Preserve clock origin, boot, raw QPC and coverage when correlating later. UI callbacks do not establish presented frames. Respect trace ownership, conflicts and opt-in profiling |
| T7 Echo | Phase 1 schema 2 remains the raw local reader. Keep catalog, provider generation, sequence gaps and extrema when adopting multi-resolution history. Validate migration on copies, never point both writers at one database |
| T8 qualification | Keep measured hardware, imported evidence and synthetic fault cases separate. Provider conflict tokens and exclusive sessions must be checked before combined acquisition. Concurrent builds invalidate a clean performance baseline |
| T9 Explorer | T9 branched from this candidate. Preserve snapshot and bounded history commands, existing TypeScript contracts and private composition. The Explorer should reuse the current feed and never start a second collector |
| T10 fusion | The separate integration worktree combines published revisions. Pin the tested desktop and provider commits there. Retain the distinction between recorded data and live provider coverage |

## Safety and remaining proof

[Hosted Windows at f46c4f1](https://github.com/Kgray44/Astral-Forge/actions/runs/49386144635) passed the strengthened lifecycle test. After seven seconds of background startup there was no user-facing window or WebView2 child. The test excludes the two layered event windows belonging to Tao and the single-instance plugin. Opened through the native tray, exercised the public UI including snapshot failure, minimize and pause, then destroyed the window. After checking destruction and waiting six more seconds, a second launch reopened the same process. Run identity matched, monotonic time advanced and the sequence increased by at least three samples beyond the allowance for opening the window. This establishes continued sampling on that worker. It does not measure AERO collector cost, durable closed-window writes, hardware frame presentation or audio suspension.

The latest AERO comparison, walkthrough and cost attempts timed out before admission. Preserved interruption records privately. Held further physical checks for T2 and T4. Adopted the exact shared Python lease from T8 `bb082cb` in the native trial controller. Eight local Python tests passed, including private-name Windows contention and release, an existing unowned mutex, simulated access denial with an interruption receipt, and competing observer detection before sensor construction and before the first read. These tests use no production slot or live sensor. A successful test does not qualify a physical run.

[Windows CI on bfea0cb](https://github.com/Kgray44/Astral-Forge/actions/runs/49373200415) passed 13 Rust tests, both public frontend builds, native link, TypeScript and three Node checks. Its actual hosted WebView2 reached Core, Atlas, Flat, Signals, unsupported search and History. It observed suspended rendering on minimize and recovery on restore, tray pause and resume, window close with the process alive, single-instance reopen and tray exit. The earlier minimize failure at `99bb13c` led to checking native window state as well as subscribing to events. See PR checks for subsequent revisions. A hosted run does not qualify local AERO performance. Local Python safety tests passed 3/3. The public executable used for the original AERO smoke predates the reopen and minimize changes.

Earlier local live attempts were interrupted by the monitor or failed to reach a cool, idle start. Recorded causes include loss of a required sensor, user activity, overlapping work, elevated unmapped zone temperature and APU power. The licensed executable linked and its pre-Ignition WebView and tray were reachable. Neither this nor offline design replay establishes native visual parity. Require a quiet interval with the safety observations available.

No privileged service, hardware setting, security change, active display reconfiguration, vendor driver installation, autostart entry or workload recipe. Concurrent development activity and elevated unmapped zone readings caused holds. An independent low-priority build monitor paused compilation repeatedly and stopped when ReserveGuard's CIM query was cancelled. Later guard checks succeeded. No lower reserve was used. A reserve check is monitoring, not a quota on other applications, cloud jobs or processes that did not load it.

First Light reported .027% collector CPU and 64.5 MiB process-tree RSS including Python. It used 6-second browser windows. These numbers do not qualify the native collector or imply any native speedup. Require quiet AC trials, repeated windows with variance, actual frame traces, no dropped data, minimized and closed behavior, observed recovery, full licensed screenshots and motion review before claiming the exit gate. No performance or owner acceptance claim.
