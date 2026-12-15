# Ignite the Core · verification ledger

**IN_PROGRESS** · 2026-12-15 · [draft PR 3](https://github.com/Kgray44/Astral-Forge/pull/3). Base main `5b12fe8` retains the Phase 0 implementation, probe, captures and [evidence](first-light.md). Owner approval to develop the initial visual direction is separate from acceptance of this revision. No Phase 2 implementation or tuning.

## Desktop sky and pacing, 15 December

Desktop source `aa2419a` on the Phase 1 branch, reconciled with main `6ed3387` at `45da45a`. Native entry now reuses the decoded film sky, with separate preloaded PNGs for stationary stars and two curling gas ribbons. No second particle renderer is created on arrival. Added divisor tests around 90, 150 and 210 Hz and explicit image decode checks. The offline driver now handles the process wrapper's timeout exception when checking the watchdog. TypeScript, 12 Node tests and 43 Python tests passed locally.

Private licensed Windows debug link SHA-256 `83d99016307410dd4e52ba587b0066207698adcffe7123f90f0c8c2a54a8d019`. Verified archived executable, asset names and receipt separately. The compiler helper vctip remained until the build job closed. A subsequent build stopped at the memory floor. Neither attempt counts as a clean monitored build. No live launch or sensor run. Keep the archived copy distinct from the scratch target.

Offline Chromium, 1440 × 900, licensed assets, 16 previously recorded AERO batches and simulated IPC. The 8% CPU job recorded one WebGL canvas and zero remaining geometries or textures after the opening. Both transforms advanced in the full view. All 11 captures passed layout checks including two display scales, reduced motion and Flat. The original recording includes viewport changes. Ignore the resulting video padding and inspect the full-resolution stills. The review is private.

Separate uncaptured replay diagnostics used requestAnimationFrame and the browser long-task observer. In one earlier sample, opening Core occupied a 153 ms task and creating the additional context coincided with a 134 ms task. In the revised replay, no task above the 80 ms observation cutoff was recorded during landing. Two callback gaps still exceeded 50 ms, the larger at 408 ms. Subsequent settled Core callbacks had a 6 ms median and no gaps over 50 ms in that short sample. This is a scheduling diagnostic under a CPU cap. It cannot establish a physical improvement, identify every stall or qualify presentation. Compare presented frames across the opening, handoff and a settled view on the same licensed Windows candidate.

## Motion and thermal follow-up

The attended `692f780` controller reached the licensed WebView at `d9b3b54` in private attempt `native-ew5qtjm9`. The pre-existing First Light policy interrupted the opening at an unidentified zone report of 89.05 °C. The RTX sensor reported 61 °C. The four early capture frames cannot establish frame pacing. The owner reported skipping in a separate T10 walkthrough. The walkthrough CPU cap and screencast affect timing. No root cause or improvement on the physical display is established.

The `3da4de3` desktop keeps Atlas's transform origin fixed, limits the licensed particle burst to actual cinematic handoffs and uses a refresh divisor rather than a 15 ms presentation cutoff. Deterministic timing tests include jitter, stalls, resume and 60/120/144/165/240 Hz refresh schedules. These test scheduling only. The native opening curls the original gas texture in the existing shader. The master film path stays unchanged. In the spatial views two independently rotating, masked clouds move behind the instruments using CSS transforms. Compact mode retains one layer. Paused, Flat, stale, hidden and reduced motion views remove both animations.

Private offline replay `design-1797302441957178000` used the licensed frontend, the 16 recorded d9b3b54 batches and **simulated IPC**. The CPU-limited headless worker passed 11 geometry checks including 640 px and 1100 px at double density. The opening released its geometry and texture counts to zero. The separate Windows desktop linked with SHA-256 `a62d2895a54a99820590cda6eb0a54c583a7b2f55ca29ec3cd7abb74dd2282d3`. No physical launch of this build. Local tests passed 29 Python and eight focused Node cases.

**Temperature scope.** Native Core and Atlas use NVML GPU temperature. Missing readings stay unavailable. Signals labels the Windows zone Unmapped. Ordinary development and offline UI checks need no numeric zone gate. The physical controller retains First Light checks and verifies the named GPU, its own threshold, throttling, power, memory, load and AC. It never starts HWiNFO alongside NVML. The AMD Enhanced combined Tctl/Tdie report remains distinct from CPU die, CPU Core, CCD1 and the unidentified zone.

### Sensor timing correction

The earlier comparison of HWiNFO publisher ages against 600 ms was invalid. First Light measures elapsed time around a synchronous PDH, NVML and Windows read. The controller now uses the explicit `collection_seconds` field and reports a slow direct read separately. Only the Phase 0 browser needs the old `age` alias.

For SM2 observation, Phase 1 uses two publisher periods plus one second for timestamp precision, bounded by the adapter expiry. At two seconds per period this expires at five seconds. The adapter's ten-second maximum still applies upstream. This is a display rule. A publisher timestamp cannot establish when an individual register was refreshed or how long hardware can safely tolerate a fault.

Replayed four private [T2](https://github.com/Kgray44/Astral-Forge/pull/7) recordings under the outer lease. Numbers refer to projected publisher age. Between packets, age includes elapsed monotonic time through the microsecond before the next packet.

| Recording | Current CPU reports | Current GPU reports | Maximum age at receipt | Maximum between packets |
|---|---:|---:|---:|---:|
| SM2 20:49 | 6 | Unclassified | 1.911 s | 3.914 s |
| SM2 20:54 | 6 | 6 | 2.050 s | 4.097 s |
| Watch 20:55 | 96 | No GPU sample | 2.404 s | 4.404 s |
| Exit and restart 21:59 | 12 | No GPU sample | 1.865 s | 3.865 s |

The first two tapes have full catalogs. The early GPU field retained its generic vendor classification. The two abbreviated logs establish timing only. All 12 Good CPU packets across restart were current, including the eight before exit and four after rediscovery. The Gone packet immediately cleared the value. Preserved three gap markers, 65 unavailable replies and two generations. No interpolation across loss.

**CPU continuity review.** The timing check accepts a new two-second poll only below three seconds of age at delivery. It checks silence independently at five seconds. A new sequence starts with one seed followed by four distinct forward ticks. A publisher step longer than two seconds resets that sequence, consistent with [T2's timing check](https://github.com/Kgray44/Astral-Forge/commit/07c8660). The replay has batch timestamps but lacks an independent arrival timestamp. Evaluating at the batch stamp therefore gives optimistic results for continuity. Of 120 Good reports, 94 reached tracking and 26 were warming up. The four reports after restart provided only three advances. They stayed in warmup. The Gone packet gave one immediate hold. Separate deterministic tests injected delivery delay, checked equality at both deadlines, repeated ticks, clock rollback, non-finite values and retired polls on rebind. All 42 local Python checks passed at `1456743`. The follow-up adds a three-second poll-step regression. No new physical trial, live SM2 desktop connection or change to workload limits.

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

## Completed AERO comparisons on December 14

Reconciled main through `04ecb5c` including T7 retention. Adopted the T10 controller release ordering at `5e141f6` with T8's shared sensor list, retaining the Phase 1 Signals and History path. The controller creates an exclusive directory and publishes completion only after both mutex releases. Both comparisons below passed [offline replay](../../probe/native_pairs.py) with no interruption marker. No competing worker or occupied lease was found at the final checks.

| Private directory under captures | Native / First Light | Unique matches below 500 ms | Largest offset | Median absolute CPU difference | Median absolute receive / transmit difference |
|---|---:|---:|---:|---:|---:|
| native-0pg762j9 · controller c9110b8, previous collector | 16 / 16 | 8 | 494.07 ms | 1.4735 pp | 0.0230 / 0.0137 MiB/s |
| native-wci2bd60 · d9b3b54 | 16 / 17 | 6 | 243.32 ms | 2.1065 pp | 0.0012 / 0.0013 MiB/s |

Each recording has 864 observations including 89 nulls, 16 logical processors and one initial gap. The revised recording had a first interval of 844 ms and subsequent intervals of 1,000–1,016 ms. Median absolute differences were 0.0658 percentage points for memory, 0 for GPU load and temperature, 0.008 W for GPU power and 0.1165 MiB/s for disk writes. The largest disk write difference was 3.514 MiB/s. Clocks, interval boundaries and traffic differed between recordings. These are aggregate differences for short functional checks. They establish neither independent sensor calibration nor general parity.

[Hosted Windows at d9b3b54](https://github.com/Kgray44/Astral-Forge/actions/runs/49418533796) passed the public cost and lifecycle checks. The local T0 verification example from `34db439` replayed the corrected capture three times. Each pass preserved all 864 observations, 89 nulls, the initial gap and two catalog generations, including source and quality. Decode, validation and catalog comparisons took 6,938 / 6,831 / 6,756 microseconds per recording, excluding file access and independent assertions. This checks recorded data only.

**Network correction.** A separate six-second read-only comparison used the same Windows table and psutil per-interface byte counters. Eleven active filter rows contributed 117,860 received and 30,740 sent bytes. The other active non-loopback interfaces contributed 23,572 and 6,148 bytes, exactly matching psutil totals. The previous sum included six copies of the observed traffic. Exclude FilterInterface (bit 1 in the Windows SDK status byte) as well as loopback. Keep virtual adapters and report the changed scope in the source field. Independent virtual links can still carry overlapping traffic. No interface names, addresses or packet content retained.

**SQLite.** Both runs closed, reopened and checked the 16 CPU values and timestamps in each of six disposable database trials, ordered plain, compressed, compressed, plain, plain, compressed. On d9b3b54 the three medians per codec were as follows.

| Encoding | File bytes | Write ms | Reopen ms | Range query ms |
|---|---:|---:|---:|---:|
| Plain | 135,168 | 20.326 | 1.328 | 2.889 |
| zlib | 28,672 | 22.740 | 1.092 | 3.740 |

Files were 78.8% smaller with compression. This debug-build result covers one short history window. It does not measure long-term wear or guarantee recovery from power loss.

The private `licensed-d9b3b54-1797290576577722800/receipt.json` under the Ignite build directory pins both executables and all six frontend assets. Local Rust tests passed 16/16. Earlier build checks failed cleanup on a compiler helper. The completed retry confined the helper to the private Windows job, closed it after Cargo exited and verified no surviving worker. The public hosted build is separate.

**Walkthrough attempts.** An initial comparison timed out on thermal hold. Stopped the subsequent preflight after 30 consecutive thermal holds with the unidentified zone at 99.05–100.05 °C. It is not a CPU die reading. Retried only after fresh checks. The licensed WebView connected but the walkthrough stopped at 6,101 MiB free. Later attempts stopped at 57.01% total CPU or 6,032 MiB free. The watchdog closed the owned desktop and all attempts remain excluded. A further controller revision reserves 768 MiB above the running RAM floor before desktop startup, waits for committed WebView navigation, journals frame timing and verifies unsupported CPU die display. Local Python tests passed 26/26, including simulated memory and navigation checks. No live walkthrough, performance or owner acceptance credit for these changes.

After RAM recovered, the next licensed startup reached the WebView navigation step before the watchdog detected input. The following two waits ended on sensor loss and 120 consecutive thermal holds. The unidentified thermal zone ranged from 83.05 to 98.05 °C during the latter wait. Neither wait launched the desktop. No orphaned worker or lease was observed in the final inventories.

An offline command check also reproduced a stale import of the removed walkthrough job helper. Restored the design viewer under the same controller, with a separate bounded child. The CLI help and 27 local Python tests passed. The new test simulates browser worker success and failure and checks both receipt paths. This is separate from the real native journey.

## Earlier partial First Light comparison

Two earlier AERO attempts preserved both streams before cancellation. Those recordings predate the network correction above. Exact executable hashes for these two attempts were not retained. The overlap stop in `captures/native-1797277212076307600` left just one eligible pair. Kept it separate. In `captures/native-1797277649338587800` the reference hold tripped when the **unidentified Windows thermal zone** reached the stop threshold. The last reference row was unpaired. Neither attempt finished. Both returned `comparison_completed=false` in offline replay.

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

## Hosted six-mode comparison

[Windows worker at 1c8e268](https://github.com/Kgray44/Astral-Forge/actions/runs/49392447623) ran the public unoptimized native build with the CI choreography. The cost WebView emulated no motion preference because the worker requested reduced motion. The separate native lifecycle check followed the system preference. Three six-second windows per mode, one second settling per window, 18 spaced compile/check units per window. The three presentation modes each ran first, second and third once. Baseline, standalone engine and closed UI ran in separate blocks. Timings include process-tree accounting. RSS sums working sets, including shared pages. CPU is the process-tree share of logical processor time. Zero in a short window can mean timer granularity. No process-tree change invalidated these 18 windows.

| Mode | Mean CPU % (range) | Mean RSS MiB | Mean active checks/s (range) |
|---|---:|---:|---:|
| No app | 0 | 0 | 423 (418–432) |
| Engine | 0.065 (0–0.195) | 13.8 | 421 (404–429) |
| Spatial | 0.694 (0.585–0.781) | 453.6 | 396 (379–423) |
| Flat | 1.605 (1.562–1.626) | 444.9 | 496 (488–513) |
| Minimized | 0.867 (0.716–1.105) | 444.3 | 431 (364–468) |
| Closed to tray | 0.087 (0.065–0.130) | 39.9 | 454 (439–462) |

Elapsed throughput stayed near the imposed three checks per second. Active throughput excludes sleeps. Visible callbacks measured 64 Hz with 15.7 ms p95 intervals in both views. This measures callback delivery only. Other workloads, cold starts and order can affect these timings. The worker's reserve check suspended storage. The standalone engine reported 0 saved and 27 dropped. The desktop reported 0 saved, 85 dropped and 0 collector faults before closure. No durable-write, GPU, audio, power, physical present, AERO or licensed-rendering qualification is implied. Keep the physical acceptance gate open.

The unexpectedly high flat result prompted an inspection of activity indicators. The still rule omitted pseudo-elements, leaving an 820 ms transform transition on each changing bar. Disabled the transitions for still and reduced presentations, added a native computed-style assertion and memoized trace rendering when inputs are unchanged. Treat this run as the pre-change reference. Comparing different hosted workers cannot isolate causality.

[Windows at 170cb94](https://github.com/Kgray44/Astral-Forge/actions/runs/49395046387) passed the Flat style assertion, the lifecycle pass and all 18 comparison windows. Same protocol, emulation, callback rates and storage limitations. Mean CPU, RSS and active throughput follow. The baseline changed substantially between workers. Flat and minimized costs still warrant reference-machine investigation.

| Mode | Mean CPU % (range) | Mean RSS MiB | Mean active checks/s (range) |
|---|---:|---:|---:|
| No app | 0 | 0 | 677 (673–682) |
| Engine | 0.043 (0–0.065) | 13.9 | 669 (664–678) |
| Spatial | 0.239 (0.065–0.455) | 453.8 | 603 (583–622) |
| Flat | 0.651 (0.260–0.911) | 446.8 | 609 (586–630) |
| Minimized | 0.499 (0.130–0.781) | 446.2 | 614 (590–643) |
| Closed to tray | 0.043 (0–0.065) | 40.3 | 649 (644–651) |

After T8 released the offline build hold, rebuilt the licensed Windows debug executable from `170cb94` under the outer lease with one Cargo worker, offline dependencies, a 5% job CPU cap and separate per-drive estimates. SHA-256 `fdc24d881fe12eddeeba9d0178e63128b20ea79e36e4a29da1cf93063de0a1ba`. Verified the private build selection, both score files and Approach against the production originals. Preserved the preceding executable and build receipt privately on D. No desktop startup, sensor or performance trial during this rebuild.

## Integration with parallel telemetry work

Interface checkpoint reviewed against the Phase T0–T10 assignments and active worktrees. Main through `04ecb5c` incorporates T0, T5, T6 and T7, including the [T5 permission matrix](etw-access-t5.md) and [Echo durability results](echo-durable.md). No trace is started by the desktop. The other branches have independent evidence and integration gates.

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

Adopted T8's second lease at `c44e442` and the corresponding T10 controller changes through `dd1488b`, retaining the Phase 1 NVML and History journey. Outer contention now stops before reserve checks and leaves only a console result. An admitted trial holds the sensor lease until the single First Light reader closes. Twenty-one local Python tests passed including isolated mutex denial, partial initialization cleanup, reference freshness and owned process cleanup. The tests use private object names and mocked sensors. Physical verification of this path remains open.

[Hosted Windows at f46c4f1](https://github.com/Kgray44/Astral-Forge/actions/runs/49386144635) passed the strengthened lifecycle test. After seven seconds of background startup there was no user-facing window or WebView2 child. The test excludes the two layered event windows belonging to Tao and the single-instance plugin. Opened through the native tray, exercised the public UI including snapshot failure, minimize and pause, then destroyed the window. After checking destruction and waiting six more seconds, a second launch reopened the same process. Run identity matched, monotonic time advanced and the sequence increased by at least three samples beyond the allowance for opening the window. This establishes continued sampling on that worker. It does not measure AERO collector cost, durable closed-window writes, hardware frame presentation or audio suspension.

Earlier AERO comparison, walkthrough and cost attempts timed out before admission. Preserved interruption records privately. Held further physical checks for T2 and T4. Adopted the exact shared Python lease from T8 `bb082cb` in the native trial controller. Eight local Python tests passed, including private-name Windows contention and release, an existing unowned mutex, simulated access denial with an interruption receipt, and competing observer detection before sensor construction and before the first read. These tests use no production slot or live sensor. A successful test does not qualify a physical run.

[Windows CI on bfea0cb](https://github.com/Kgray44/Astral-Forge/actions/runs/49373200415) passed 13 Rust tests, both public frontend builds, native link, TypeScript and three Node checks. Its actual hosted WebView2 reached Core, Atlas, Flat, Signals, unsupported search and History. It observed suspended rendering on minimize and recovery on restore, tray pause and resume, window close with the process alive, single-instance reopen and tray exit. The earlier minimize failure at `99bb13c` led to checking native window state as well as subscribing to events. See PR checks for subsequent revisions. A hosted run does not qualify local AERO performance. Local Python safety tests passed 3/3. The public executable used for the original AERO smoke predates the reopen and minimize changes.

Earlier local live attempts were interrupted by the monitor or failed to reach a cool, idle start. Recorded causes include loss of a required sensor, user activity, overlapping work, elevated unmapped zone temperature and APU power. The licensed executable linked and its pre-Ignition WebView and tray were reachable. Neither this nor offline design replay establishes native visual parity. Require a quiet interval with the safety observations available.

No privileged service, hardware setting, security change, active display reconfiguration, vendor driver installation, autostart entry or workload recipe. Concurrent development activity and elevated unmapped zone readings caused holds. An independent low-priority build monitor paused compilation repeatedly and stopped when ReserveGuard's CIM query was cancelled. Later guard checks succeeded. No lower reserve was used. A reserve check is monitoring, not a quota on other applications, cloud jobs or processes that did not load it.

First Light reported .027% collector CPU and 64.5 MiB process-tree RSS including Python. It used 6-second browser windows. These numbers do not qualify the native collector or imply any native speedup. Require quiet AC trials, repeated windows with variance, actual frame traces, no dropped data, minimized and closed behavior, observed recovery, full licensed screenshots and motion review before claiming the exit gate. No performance or owner acceptance claim.
