# Graphics performance and frame observability · T4.01–07

2026-12-14 · T4 controller 4471ff1 and worker f6cce39 with provider 0de0388 on Sentinel v1 and main c5b8ab5. Windows build 26300, Rust 1.99.1, Python 3.12.10, Node 24.18.0. See [capture, boundaries and definitions](../../crates/graphics/README.md). This is an isolated diagnostic tool and reusable provider. It does not mark a product phase complete.

| Scope | Evidence |
|---|---|
| Sentinel contract and frame analytics | LOCALLY_VERIFIED with synthetic windows, T0 validation, Hub ingest, recording and replay |
| PresentMon console integration | LOCALLY_VERIFIED with official 2.6.1 recorded ETL in both output modes and live v2 event collection on the reference laptop |
| Self-profile | LOCALLY_VERIFIED for the First Light browser callback and delivery path only |
| Physical graphics qualification | LOCALLY_VERIFIED for two completed live D3D9 functional recordings, independent application timing, replay and Explorer import. No sustained performance, generated-frame or optical latency acceptance |
| Integrated collector | IN_PROGRESS pending shared-host T3 topology, coordinated T5 admission, T7 retention, T8 measurements and T9 consumption |

## Completed live recordings on the reference laptop

On December 14 at 21:27 UTC T8 coordinated a new exclusive slot after cooldown. Revision f2b5d80 ran the original two-second v2 functional check twice in one controller. The workload was the owned D3D9 surface with a 300×60 back buffer capped at 30 Hz. No warmup, tuning, game hooks or competing build. ReserveGuard passed for 192 MiB on C and zero on D, with another 96 MiB check before each run within that budget. The preflight readings were 75.05 °C and 76.05 °C for the unidentified ACPI zone and 58 °C for the GPU in both cases. AC was present. The zone remains unidentified. No admission thresholds changed.

| Measurement | First | Second |
|---|---:|---:|
| Console wall time including startup and exit | 2.172 s | 2.171 s |
| T0 admission and refresh acknowledgments | 8 | 8 |
| Successful D3D9 Present calls | 58 | 59 |
| Application call cadence from first to last entry | 30.130/s | 29.936/s |
| PresentMon application rows with positive display intervals | 53 | 55 |
| First to last CPUStartQPC span | 1.719522 s | 1.802372 s |
| Mean application FPS from FrameTime | 30.247 | 29.893 |
| Mean software display FPS from DisplayedTime | 30.257 | 30.048 |
| Mean software DisplayLatency | 38.603 ms | 39.148 ms |
| Sampled peak console / reader RSS, bytes | 18,833,408 / 13,676,544 | 18,898,944 / 13,680,640 |
| Private event stream size, bytes | 215,391 | 222,475 |
| Explorer observations | 1,537 | 1,595 |

The child independently recorded QPC immediately before and after each D3D9 Present, with no nonzero return statuses. At 10 MHz, application cadence is (successful calls − 1) × 10,000,000 / (last entry tick − first entry tick). For the additional offline check, read the CPUStartQPC enumeration from each events.jsonl batch in order and compare its integer value with the same-index pair in surface.json. Every CPU start was inside its corresponding nonoverlapping call interval, 53 of 53 and 55 of 55. The final five and four API calls respectively began after the last retained CPU start. Those calls cannot establish dropped frames. This timing relationship is specific to these two captures.

Each run had one task-scoped swap chain, all rows labeled Application with mode `Composed: Copy with GPU GDI`, zero gaps and zero v2 undisplayed rows. Both consoles exited successfully with the cross-account process visibility warning. The exact AF name was seen during each run. Another PresentMon-named session was left untouched. The supervisor saw no AF or T5 conflict after cleanup, reaped all T4 workers and released the sensor and outer leases. T8 received the release at 21:27:48 UTC.

The independent replay matched the live summary twice. Reopening the pair found no differences in recorded comparison conditions. Second minus first was −0.354 application FPS and −0.209 software display FPS. T9 d48d4a5 read both exported SDK tapes with complete=true. The source catalogs and all 108 batches matched exactly after decoding. Raw streams, digests, completion manifests, API intervals and exports remain private under captures/graphics. For local reproduction, select the two completed v2 runs from that UTC window and follow the commands below.

These are functional checks of a synthetic surface on real hardware. They do not establish observer effect, long-tail lows, exact scanout, physical input latency or per-frame adapter routing. The separate presented-rate field is unavailable in this v2 schema. The default mode remains verified through recorded data only.

## Deterministic checks

Run from the root after checking both storage reserves. Use the normal First Light Python environment. No hardware or live PresentMon dependency in the hosted tests.

```powershell
cargo fmt --manifest-path crates/graphics/Cargo.toml --check
cargo clippy --manifest-path crates/graphics/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path crates/graphics/Cargo.toml --locked --all-targets
cargo build --manifest-path crates/graphics/Cargo.toml --locked
python -m unittest discover -s probe
node --check probe/graphics_profile.js
```

Fourteen ordinary Rust tests passed on hosted Windows and Ubuntu. Eighteen Python tests ran locally, including three existing safety tests. The separate Python to Rust admission test ran locally under the offline build lease and on both hosted platforms with AF_TEST_BUDGET=1. Ruff and JavaScript syntax checks passed. The five-event artificial case exercised two chains, a generated frame, missing display timestamp and cross-adapter copy. Sentinel catalog plus five batches used 47,048 bytes. Tests cover seeded scale invariance, percentile tails, unsupported modes, denial, loss, recovery, time reversal, queue overflow, stale samples, cancellation, T0 runtime ingestion, exact staleness boundary, lease revocation, ETW and storage exclusion, process exit, incomplete, corrupted and over-budget files. Supervisor failure tests use doubles. No live permission change or forced sensor loss.

The T0 Runtime test feeds the provider after host admission, recovers from a disconnect and checks that revocation closes the input. The attribution tests use T3-shaped synthetic data based on the graphics.clients and graphics.dxgi descriptors from T3 revision e2919b4. They exercise a delayed frame arriving outside its original sampling window, a recycled PID, a compositor, impossible deltas and ambiguous source numbers. They do not verify physical routing. Supervisor tests also reject a nominally successful short capture and mismatched task or run identity. The ETL exercise below uses this same manifest identity check.

## External recording replay

The [official case-one data](https://github.com/GameTechDev/PresentMon/tree/v2.6.1/Tests/Gold) remain in ignored .private storage. To reproduce, place the following original files there and verify SHA-256. The console digest is also enforced by the supervisor.

| File | SHA-256 |
|---|---|
| PresentMon-2.6.1-x64.exe | `809c339627136cb618b1c702a330045614d90bed42a9a4c74f0d817d8142845a` |
| test_case_1.csv | `56e149cacfd10a280a3e3dffc99aed38ccff7a440da1cc681844311e1945316b` |
| test_case_1_v2.csv | `744bb42853b8821f6c97ef6a7b5bd588617bf2fb1ab47ef955dba90c9c7a28d8` |
| test_case_1.etl | `5a200b1d03eb2ee9f29a22ca9b0dee05d189087eaaabf80df43f3627804c4517` |

```powershell
cargo test --manifest-path crates/graphics/Cargo.toml --locked --test upstream -- --ignored
python probe/graphics_replay.py
```

The separate Rust test passed 50 rows in each CSV across three process IDs and four chains. The 25-frame chain averaged 22.04649 presents/s. Its derived CPU-start-to-display mean agreed with v2's direct 60.018732 ms within 0.0001 ms at the fixture's 10 MHz time base. One seven-row chain included three v2 undisplayed frames. The adapter preserves different previous/current display interval semantics across modes.

The signed, digest-verified console decoded the ETL without a real-time trace. The Python replay check piped 40 rows from two chains through the Rust worker in each mode. It used explicitly artificial test lifetime anchors, recorded provenance and disposable files. Three of three recordings in each mode reproduced the entire summary after reopening. Debug worker wall times in ms including process launch, analysis and durable write were 162.65, 41.72, 44.56 for default and 43.89, 39.54, 38.57 for v2. Stream sizes were 194,884 and 166,011 bytes respectively. The first invocation was slower. These are diagnostic costs, excluding ETL decoding and replay. There is no matched observer-on/off, resident-memory, game impact or steady-state CPU qualification.

## Real local observations

The laptop reported a Ryzen AI 7 350, NVIDIA RTX 5070 Laptop GPU driver 32.0.16.2101 and AMD Radeon driver 32.0.32029.2010. Active display enumeration returned one 2560×1600 primary at nominal 165 Hz on NVIDIA. The additional mode from CIM is not evidence of another active screen. No OLED, per-frame renderer, VRR, hybrid copy or generated-frame hardware validation.

With an existing local First Light build, run `python probe/graphics_profile.py --seconds 4 --interval-ms 1000`. Add `--trace` for an opt-in trace scoped to that browser's GPU process. The initial trace attempt ran with existing Performance Log Users rights. No install, elevation, settings change or other session termination. The offline headless process emitted no usable CSV header or frames. Its warning about cross-account process visibility was initially classified as denial. A separate bounded console check exited successfully with that warning, and the supervisor now distinguishes it from denial. No AF trace remained in the subsequent logman query. The private incomplete start manifest stays under captures/graphics. Only the separate D3D9 surface produced completed live recordings.

The concurrent First Light JS probe ran for 3.989 s at 1440×900 with one canvas and seven running animations. It saw 631 requestAnimationFrame intervals, 6.31 ms mean, 6.2 ms p95, 103 ms maximum, and one 100.4 ms long animation frame. Four real sensor deliveries averaged 5.71 ms from producer wall-clock stamp to JS ingestion. Status DOM updates and ingestion were both about 1.00 Hz. The 100 ms timer probe saw 3.6 ms p95 positive scheduling delay. No lost probe samples or clock errors. These describe callbacks, DOM changes and software delivery, not displayed FPS, React commit duration or user interaction latency. Event Timing data depends on eligible interactions. The timing buffer caps each series at 16,384 observations and detaches on stop. This short diagnostic predates the final profile cleanup change. The native Phase 1 WebView remains separate.

## Physical gate

On a quiet, admitted reference laptop use `python probe/graphics_smoke.py --start` and separately add `--v2`. This opts into a small D3D9 presentation window, independent supervisor, First Light sensor and event checks, user-return cancellation, existing build checks and a four-second trace. Stop with Ctrl+C or the graphics STOP file. The worker targets 30 Hz, at most 160 frames and six seconds. The planned test is synthetic graphics on physical hardware. No game or native UI qualification follows from it.

Optional `--wait 30` allows up to 30 seconds for reversible preflight holds. The range is 0–90 seconds with zero as the default. The supervisor checks admission again after inventory. A build, hardware event, sensor loss or stop request aborts immediately. An active run never waits out a safety hold. The worker reports D3D9 Present calls returning D3D_OK separately on stderr. These API results cannot establish displayed frames.

Unrelated builds, user activity and First Light thermal holds prevented several starts. The unidentified ACPI zone is solely a guard input. A user-return cancellation left no AF session. One admitted four-second default run before the API counter was added returned Unavailable with no usable CSV header. Only an incomplete start manifest remained. No FPS or routing conclusions follow from an empty stream.

In a subsequent admitted v2 run on ca2aa13 the D3D9 worker returned D3D_OK 36 times with no other status in 1,203 ms. The user-return guard interrupted the run. The private event file retained a catalog and 31 complete batches (137,714 bytes). Each matched the target process, one chain and the D3D9 runtime. All were Application frames with mode `Composed: Copy with GPU GDI`. CPU busy and wait, GPU latency, GPU busy and wait, display latency and displayed time were populated in all 31. Input, click and instrumented latency were absent. This confirms live event delivery on the laptop. The difference between API calls and retained events during session startup and cancellation is not a dropped-frame count. No completion manifest was issued. Do not use this interrupted run for benchmark statistics. A subsequent session query showed no AF trace.

Across five interrupted v2 traces that delivered events, private files under `captures/graphics/<run>/` contained 257 target events. Each file had one chain, a matching process ID, no batch gap flag and no completion manifest. Compare excludes them. The two-second option introduced in b6ec966 is for functional verification only. Reproduce with `python probe/graphics_smoke.py --start --v2 --seconds 2 --wait 30`. Wait for an idle host before retrying. A live benchmark requires an uninterrupted capture and successful replay.

| Revision | Requested seconds | D3D_OK | Retained rows | Stop |
|---|---:|---:|---:|---|
| ca2aa13 | 4 | 36 | 31 | User return |
| ca2aa13 | 4 | 119 | 114 | User return |
| ca2aa13 | 4 | 37 | 30 | User return |
| b6ec966 | 2 | 37 | 30 | User return |
| b6ec966 | 2 | 59 | 52 | Build or benchmark detected |

## Coordinated capture and T10 readiness

The earlier traces predate independent per-call timestamps. On reinspection all 257 retained v2 rows had positive FrameTime, DisplayedTime and DisplayLatency values, with distinct CPUStartQPC values within each run. The longest partial stream spanned 3.772 s between CPU start timestamps. Raw rows remain private. No uninterrupted benchmark statistics were derived from these files.

The account had Performance Log Users membership and ran without administrator elevation. The 2.6.1 console signature was valid and its digest matched the release. A separate PresentMon-named session was present. It was left alone. The v2 events show that collection worked for this process and presentation mode. They do not identify why the earlier default capture had no rows. A general process-visibility warning cannot establish access denial. Future failures retain only scoped metadata, error categories, console exit status when available and an independent surface report when the worker exits cleanly.

T4 uses the identical Python lease implementation from T8 bb082cb. A local Windows cross-process test with a disposable test name refused an independent controller and same-thread recursion, then admitted a new controller after release. The production name was never used for this test. T8 must clear the exclusive window separately. Coordinate low-level monitoring with T2, keep the First Light guard thresholds and require no competing sensor poller. Never treat an expired time estimate or unlocked mutex as clearance.

The [T10 host path](../../crates/graphics/README.md#t10-native-runtime-handoff) was exercised through the real T0 Runtime with synthetic input. The additional Rust test covers pre-launch denial, pending discovery, schema binding, Event admission and quiet-window revocation during silence. Thirteen ordinary Rust tests passed on Windows and Ubuntu CI at 0de0388. Fifteen local Python tests passed at e012292, including loss of the expected session, incorrect API timing, a simulated empty trace and preservation of independent production data. No native desktop acceptance follows.

T8 reported release of the T2 locks while HWiNFO was still present. The exclusive sensor window remained on hold. T4 did not start another trace or sensor engine during this hold. The controller now checks for known external monitoring processes before First Light initialization and during the functional workload. This check supplements T8 coordination. It cannot detect every engine or establish thermal identity.

### Guarded preflights on December 14

After HWiNFO closed, T8 released a preflight window. At 21:06 UTC user activity blocked admission. Review found that the standalone controller lacked a live Governor reservation. No workload ran. The next worker added a single T0 Governor for both functional captures with denial on either drive's reserve, a fixed expiry and no renewal. Hosted tests checked revocation using simulated pressure. The local one-job offline refresh used a separate qualification lease and 256 MiB ReserveGuard estimate. The tested worker SHA-256 was `a6cb8577855645d3334c6f43c16232bbefd62b83ff73e20ed9c7c9ec10a5d56d`.

T8 then coordinated a new preflight for 4471ff1. The controller acquired the shared qualification lock and the LowLevel.v1 lock around First Light. It verified both executable digests and existing Performance Log Users privileges without elevation. AC was present. At 21:15 UTC the unidentified ACPI zone and GPU initially read 82.05 °C and 61 °C. After inventory they read 85.05 °C and 62 °C. The pre-start zone limit is strictly below 83 °C. This is an admission input with unknown location. It cannot identify CPU die temperature or establish the cause of the rise.

The controller stopped on that first hold, before Governor admission, trace opening or D3D9 activation. No second attempt, benchmark or recording. It reaped the waiting child and budget helper, closed the First Light query and NVML, and released both locks. The final process inventory returned zero T4 workers. No AF or T5 logger remained. The independent PresentMon-named session was untouched. T8 received the release for T5.

After fresh T8 clearance for a functional trial, use `python probe/graphics_smoke.py --start --seconds 2 --v2 --wait 0 --repeat 2`. One controller retains the qualification lease and First Light sensor across two runs with fresh preflight before each. A hold ends the sequence immediately. Cross-check both completed identifiers with `python probe/graphics.py compare <first> <second>`. The two-second scope tests the path only. It cannot establish tail performance or observer overhead.

Before starting, require the following for a successful functional recording.

* The exact randomized AF name appears in the read-only session inventory and no AF or T5 trace remains at cleanup. The private manifest reports presence of another PresentMon-named session as a boolean only.
* A separate child brackets each D3D9 Present returning D3D_OK with QueryPerformanceCounter. Keep the pairs and PID in a private, digest-bound surface.json. Require ordered nonoverlapping calls, no other status, matching task, one chain, known mode, D3D9 Application frames, no gap and at least two positive display intervals.
* Require at least two increasing source timestamps within the call window spanning at least half the requested trace. The comparison uses CPUStartQPC in v2 and TimeInQPC in default mode. These describe different events. This check verifies overlap only. It cannot pair each API return to scanout.
* Reject an early exit, missing header, missing independent report or failed replay. Inspect incomplete.json and surface.json locally for diagnostics. Only a matching replay and production check issue complete.json.

## Post-capture cleanup review

The two completed hardware recordings above predate the sequence receipt. T8 independently checked the original 108 CPU start times against the distinct application call brackets in order, all 3,132 exported fields and stamps, and absence of known workers and guards at 21:31 UTC. The existing recordings were rechecked read-only with the revised comparator and production verifier. They still matched with 53 and 55 rows. No new hardware trial was run for this change.

The offline update on main 04ecb5c adopts the seven-name sensor list from T10 4e214ce and defers completion through final overlap checks and lock release. All 20 local Python tests passed, including the built-worker admission check using simulated free space. The new fault test simulated sensor shutdown failure, final overlap, outer lease release failure and failure publishing the second manifest. In each case the reader excluded both members and retained separate failure evidence. The success case also verified that damage to the second manifest invalidates the first member. These are injected failures, not evidence of a physical monitor conflict during the original captures.

## T10 offline integration on 5e141f6

The shared Rust reader and paired CLI export at `98ec217` passed 18 Windows Rust tests, Clippy with warnings denied and 17 graphics supervisor tests. The suite regenerated ordered tapes, replayed them into separate T0 Hubs, rejected mismatched or incomplete evidence and emitted no first tape after corruption of the second event stream. This is offline verification only. The historical recordings predate the group receipt. Both original Explorer exports matched byte for byte on read-only replay using the updated worker. No sequence marker was added to either.

For the synthetic desktop check, set `AF_T4_SYNTHETIC_DIR` to a fresh, nonexistent direct child of the system temp directory. Run `cargo test --locked --manifest-path crates/graphics/Cargo.toml --test sequence write_synthetic_pair -- --ignored --exact`. The caller owns cleanup. This test-only writer uses the synthetic provider and writes under the requested directory only. Select `bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb/sequence.json` there. The b run precedes the a run despite lexical order. Both Python exports matched the Rust output and the T10 checkout's Explorer reader opened both with three batches and 27 fields apiece. No hardware or desktop window was opened by T4. The native picker, UI and integrated physical qualification have separate evidence.

## Explorer compatibility

The original T9 import at ce9b3d8 did not recognize the standalone stream. In a separate Node 24.18.0 check, the generic readRecording function from T9 d48d4a5 opened all five unmodified private streams with complete=false. Counts were 899, 870, 870, 1,508 and 3,306 observations. T8 independently verified all 7,453 fields. No original stream was promoted.

For completed recordings, use `python probe/graphics.py export-tape <run-id>`. In the offline ETL check the T0 Tape encoder and decoder preserved every catalog and batch in the first repetition of each output mode. The same d48d4a5 importer read both tapes with complete=true, 1,400 default and 1,160 v2 observations. These are recorded fixtures only. To repeat the reader check, use model.ts, sentinel.ts and recordings.ts from that revision together. Pass each export as a Blob to readRecording with a fresh AbortSignal. Compare book.samples with the sum of source batch sample counts and check book.complete. The Rust conformance case also replays the five synthetic batches into an empty Hub.

Storage checks used Windows PowerShell ReserveGuard before local writes, up to 768 MiB on C and zero on D for a build step, with separate 30 GiB floors. This is a monitoring rule. It cannot stop other applications, independent jobs or cloud tasks. Keep all raw captures, private assets, tool binaries and external test data out of Git.
