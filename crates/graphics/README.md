# Graphics diagnostics Â· T4

This is an opt-in Sentinel event provider and local benchmark reader for one process lifetime per session. It works independently of the desktop window. The [evidence record](../../docs/evidence/graphics-t4.md) distinguishes replay, UI and hardware coverage.

## Windows capture

Use a trusted checkout with Rust, Python 3.12, the existing First Light dependencies and Windows PowerShell. Follow the repository reserve rule before building. The crate builds independently, with no changes to the Phase 1 collector, licensed assets, UI or its storage format.

1. From the root run `cargo build --locked --manifest-path crates/graphics/Cargo.toml`. The supervisor uses this debug build.
2. With permission, obtain the [2.6.1 x64 standalone console](https://github.com/GameTechDev/PresentMon/releases/tag/v2.6.1). Put the signed binary at `.private/PresentMon-2.6.1-x64.exe`. The supervisor checks its exact release SHA-256. Never use an executable from PATH or an unreviewed vendor fork.
3. Run `python probe/graphics.py discover` privately. Choose the intended PID and a workload label without sensitive text. This lists process candidates, not proof of GPU work. Inspect the active displays in zero-based order. Only select a display when the target's placement is known. Omit uncertain routing information.
4. Record in a quiet approved window. Use Ctrl+C or create `captures/graphics/STOP` to cancel. Remove your stop marker before the next run. An interrupted run stays incomplete. The worker prints counts during capture and returns the per-chain report at the end.

```powershell
python probe/graphics.py record 1234 --workload atlas-navigation --seconds 10 --display 0
python probe/graphics.py record 1234 --workload atlas-navigation --seconds 10 --display 0 --v2
python probe/graphics.py compare <run-id> <another-run-id>
python probe/graphics.py export-tape <run-id>
```

Replace the example PID and IDs. Use the same mode for matched repetitions. The optional `--render-adapter` is an operator label for independently established routing. Never infer it from the primary screen. EnumDisplayDevices and EnumDisplaySettings give the active output's driver label, resolution and nominal frequency. CIM lists driver versions and hardware, including adapters with reported modes that need not be active. Context is sampled at start. Restart on movement, power, topology, driver or workload changes.

The private run directory under captures/graphics contains a start manifest, an event stream and a completion manifest only after durable flush and matching independent replay. The stream is newline-delimited Sentinel v1 envelopes, catalog first then consecutive batches. A run records exact FILETIME creation ticks, boot epoch, process name, conditions, QPC frequency, worker and console hashes, sampled peak RSS, UTC bounds and stream SHA-256. Treat all of these as private. Checksums detect damage, not malicious replacement. Compare accepts up to 16 complete local runs, reports mismatched conditions and emits trial minus baseline deltas only for matching single-chain runs. Addresses do not establish identity across processes. Never pool chains. Remove individual private run folders when no longer needed. Echo owns long-term retention.

### Completion and exclusions

New recordings stay provisional through worker and sensor teardown, the final overlap check and release of the outer qualification lock. For First Light the shared seven-name list in `probe/sensor_owners.py` is checked before acquisition and after shutdown. Smoke also rechecks builds, stop requests and trace conflicts. These observations supplement the coordinated exclusive window. They cannot establish absence of every external collector.

Keep paired directories together. A new complete.json lists sequenceRuns and the first directory contains sequence.json with the digest of each completion manifest. Both comparison and Tape export require matching proof for every member. A late failure excludes the entire sequence. When writable, each started directory gets a separate excluded.json with the stage, exception class and overlap flag. An earlier incomplete.json is preserved. Without the sequence proof, even a partially published pair remains ineligible. Older recordings without sequenceRuns use their original completion and replay checks.

### T10 sequence import

Call `astral_graphics::sequence::open_sequence(&marker)` off the UI thread, once per explicit selection of the first run's local `sequence.json`. Keep the path native. On Windows use an absolute drive path on local storage. The reader rejects UNC, verbatim paths, parent traversal and reparse points. It checks the one or two declared runs in capture order and returns a vector of `VerifiedTape { run, bytes, sha256 }`. The hash covers the exact returned Sentinel v1 bytes. Admit the whole result before showing either member. Load each into its own recorded session. Never publish them on a live subscription.

The reader checks start and completion metadata, the pinned console digest, successful exit, observed session ownership and release, the exact task lifetime, event hashes, coverage and any existing Explorer tape. Functional pairs also require the original independent D3D9 intervals and matching overlap reports. Either member's exclusion or incomplete marker blocks the group. The bounded snapshot is read-only and cannot authenticate a rewritten directory or detect later changes. Only select trusted local evidence. Inputs are capped at 1 KiB for the receipt, 64 KiB per manifest and event line, 16 KiB per surface and 16 MiB per event stream. Each output has the usual 8 MiB, 4,096 batch and 65,536 observation limits. No truncation.

New paired CLI exports call the same Rust validator. Rebuild the worker when updating the Python supervisor. Older individual recordings remain available through the historical tape path. A detached tape proves no sequence membership.

### Open a completed recording in Explorer

Select the private `captures/graphics/<run-id>/explorer.json` generated by export-tape. The original events.jsonl contains individual Catalog and Batch envelopes. Explorer d48d4a5 can inspect that stream but treats it as incomplete because the file alone lacks completion evidence. Export checks the completion manifest, digest and task anchor, replays the source and uses the T0 Tape encoder and decoder. The first limit reached applies across 4,096 batches, 8 MiB and Explorer's 65,536 observations. Larger sources fail without truncation. Existing evidence is never overwritten. Keep exports private because they preserve exact task, clock and swap-chain identifiers. Use Echo for production history.

## Interface and attribution

The [console interface](https://github.com/GameTechDev/PresentMon/blob/v2.6.1/README-ConsoleApplication.md) uses Windows ETW externally. Prefer existing Performance Log Users rights. No elevation, account changes, injection, overlay, service, ETL logging, process-name filters or system-wide CSV. A warning about cross-account visibility is distinct from access denial. The [service SDK](https://github.com/GameTechDev/PresentMon/blob/v2.6.1/README-Service.md) pairs service-installed PresentMonAPI2.dll with a C API and optional loader. It supports hardware telemetry too. Adopting that route would require compatible deployment and coordination with T3 sensor ownership. This adapter needs no SDK DLL, vendor sensor poller or service installation. [Upstream licensing](https://github.com/GameTechDev/PresentMon/tree/v2.6.1#license) is MIT with notice preservation. No binary, library, test trace or upstream code is redistributed here. Review each dependency's terms before any packaging change.

The Windows supervisor opens a limited query/synchronization handle, checks exit and owns a randomized AF session, with a thread draining each bounded diagnostic pipe. Only the console's PID-filtered stream enters the Rust worker. It requests GPU, display, timing, frame type and hybrid data. The release's [CSV writer](https://github.com/GameTechDev/PresentMon/blob/v2.6.1/PresentMon/CsvOutput.cpp) is authoritative for column spelling. Unknown headers and ambiguous unescaped cells fail closed. No guessing decimal locales or truncated process names. Original QPC ticks and addresses remain exact strings. Source milliseconds are gauges. Good zero values remain raw, including possible vendor sentinels. NA is missing. Available in the catalog means a column exists, not that every row has a reading. Unsupported descriptors and absent aggregate values never imply zero activity.

* Initialize PresentMon with a pinned T0 task anchor and validated header. Discover, subscribe to explicit Event IDs, ingest on arrival and call Next with host stamps. Select ProcessID, SwapChainAddress, CPUStartQPC and TimeInQPC where available for correlation. Each sample is an event on the task, not a reusable PID-wide gauge. Same-address reuse inside one process without a visible break remains ambiguous.
* The batch clock describes CSV receipt, not scanout. Queue age at or above 2 s produces null stale values. Use raw source QPC and the session frequency for T5 joins. A clock jump, lost queue item, disconnect or invalid row breaks continuity. Drain cadence metadata spans 1 Âµs to 100 ms with a 1 ms default. This is a host scheduling hint. The console remains event driven, independent of UI sampling. Disconnect then Recover on the same task and schema, rediscover and resubscribe. Start a new session on a changed schema or process.
* Rendering evidence includes target-engine busy/wait and latency. PresentRuntime, API duration, mode, cross-adapter flag and display timing describe presentation. Composed paths are counted separately from hardware overlay paths. They do not measure DWM cost. Unrelated engine load requires T3 or separate T5 evidence on matching task, clock and adapter. No attribution by subtracting percentages or assuming a foreground application owns background work.
* Call `PresentMon::split` to give the T0 Runtime ownership of the provider and the pipe reader a weak input handle. Stop the reader on disconnection. Reserve `capture_budget` through the shared Governor before host launch. It requests ETW, high-frequency and storage activities and conflicts with T5. Add Benchmark or Profiling admission when applicable. The standalone supervisor checks existing AF and T5 sessions before launch. This preflight cannot provide atomic machine-wide exclusion against independent launchers. Do not run concurrent captures. The standalone route has no shared daemon. Recheck for remaining AF sessions on abnormal Windows termination and leave unrelated sessions alone.
* Bounds per run are 1â€“60 s plus 8 s watchdog margin, 4 KiB CSV lines, 256 queued rows with oldest eviction, 64 chains, 256 group keys per chain, 32,768 rows, 64 KiB envelopes and 64 MiB stream. Stop on exhaustion, malformed values, target exit, probable ETW loss or worker failure. The parent requests console break on cancellation, then reaps only its own children with a timeout. No commands change hardware.

## Standalone functional admission

For a T8-coordinated functional check, run `python probe/graphics_smoke.py --start --seconds 2 --v2 --repeat 2 --wait 0`. The controller holds one qualification lease. Inside it, the shared `low_level_lease()` covers First Light initialization through PDH and NVML cleanup. Close the test window to stop. The STOP files and Ctrl+C remain available. A sensor conflict, abort or missing admission ends the sequence.

The standalone worker's functional-budget mode uses one T0 Governor for the sequence. The controller sends fresh drive headroom after a successful watchdog check. The first post-inventory check requests ETW, high frequency and storage. Duration is the requested seconds plus eight seconds per run. Storage is 96 MiB per run on the recording drive. Subsequent checks use the same lease and cannot extend its deadline. Missing acknowledgments, revocation or helper exit prevent completion. This mode is only for the coordinated functional surface. It does not confer performance or low-level permission. Do not launch it as an additional governor in the production desktop.

## T10 native runtime handoff

Use the production Sentinel v1 Runtime, one host clock, the existing Hub and Echo. The standalone Python diagnostics have no authority to launch a second collector in the desktop. Do not start ETW during discovery or passive observation. The native host must own the target handle, console process group, watchdog and cancellation path. Neither the reader nor the frontend may choose executable paths, session names or privilege policy.

1. For a coordinated physical trial acquire T8's `Global\AstralForge.Qualification.v1` once at the outermost controller before any preflight or sensors. Use `qualification_lease()` for Python or the equivalent native guard. Fail on contention or denied access. Do not acquire again in the child. The machine lease gives exclusion only. Require explicit start, safe fresh conditions, exclusive sensor ownership, free space on both drives and visible stop.
2. Pin an authorized process and form the canonical Task from the host boot, PID and creation FILETIME. Call `PresentMon::pending(anchor)?.split()`. Set a `capture_budget(seconds, drive)` and add Benchmark or Profiling for those activities. Advance current conditions, then call `Runtime::connect(NAME, provider, budget, conditions, cancel)`. This is the sole T4 reservation. An unavailable pending catalog makes no assertion about console or ETW access.
3. After admission, launch only the digest-pinned console with the target PID and a fresh `AF-` plus 32 hex characters. T4 owns this session. Keep T5 excluded with Activity::Etw and `AstralForge.Sentinel.T5`. Never attach to, restart or stop third-party sessions. Recheck the session list after cleanup.
4. Pass the actual bounded header to `FrameInput::bind_header` once. On the host call Discover to register the new generation and Subscribe only to available Event columns. Release the reader to call ingest with receipt times in the same monotonic domain. Use Next with the current host stamp after advance. Forward committed batches by cursor. Use their source timestamps for attribution.
5. Monitor cancellation, revocation and `FrameInput::is_attached` even during silence. Stop the owned console on timeout, target exit or failure. Report the fault via the input while it remains attached and refresh Health. For a new session disconnect and create a fresh pending adapter. Drain/reap owned children before freeing resources. Release the machine guard last on its acquiring thread. No overlapping admission during revocation cleanup.

The executable contract test is `admit_before_launch_then_discover_real_columns_and_revoke_while_idle` in [replay.rs](tests/replay.rs). It uses synthetic input and no trace. Native process ownership, UI wiring and deployment remain T10 work.

## Joining frame and GPU observations

Use `attribution::FramePoint::new` with the T4 catalog, batch and a trusted `ClockPair` from the same host run. The pair is the native QPC count, frequency and T0 stamp sampled together at or before receipt. The event time uses TimeInQPC, falling back to CPUStartQPC for v2. Conversion adds the signed tick difference scaled to microseconds to the paired monotonic timestamp. Do not use a different boot's clock or an offline replay receipt as the original event time.

* `activity` consumes the T3 `graphics.clients` catalog and adjacent batches. It selects the half-open interval containing that event, accounts for source age and returns positive DXCore engine deltas and the matching adapter and task descriptors. Resets, absent rows, stale windows, clock discontinuities and impossible durations supply no evidence. Supply a trusted compositor task anchor to distinguish its work from other processes. PID reuse never matches the target. Other tasks may be related helpers. No classification as unrelated or background is implied by a different PID.
* `display_paths` consumes the T3 `graphics.dxgi` catalog and a fresh QueryDisplayConfig snapshot preceding the frame. It returns source adapter, display-driving adapter and target for each candidate. Clones and equal source numbers on different adapters stay separate. Cross-adapter engine activity is a correlation, not proof of the renderer, a transfer or a routing change. Resolve those claims against independent evidence.

The library reads already collected T0 batches. The standalone console does not start T3 workers. Its optional routing labels remain separate from measured data.

## Calculation definitions

All statistics are derived locally on finite positive intervals in milliseconds. Reports separate process, swap chain and timing domain. Blank or zero durations supply no rate. A gap excludes the first crossing interval on each chain and breaks streaks. A per-mode, frame-type and VidPnSourceId breakdown accompanies each chain.

| Output | Definition |
|---|---|
| presented | MsBetweenPresents for distinct present QPC values, including presents that never reach the display |
| displayed | MsBetweenDisplayChange measures the preceding display interval. The v2 alternative DisplayedTime measures the current residence. Boundary samples therefore differ |
| application | MsBetweenAppStart or v2 FrameTime on rows labeled Application. Instrumentation and upstream fallback behavior limit certainty about generation |
| dropped | In v2, undisplayed_v2 counts NA DisplayedTime. In default mode missing_display_timestamp counts NA MsUntilDisplayed. A zero or missing timestamp alone cannot prove a dropped frame |
| latency | Default CPU start to display is (TimeInQPC âˆ’ CPUStartQPC) Ã— 1000 / QPC frequency + MsUntilDisplayed for valid ordered timestamps. V2 supplies DisplayLatency directly. Timing means are [valid count, arithmetic mean in ms]. Input, click, PC and instrumented fields are software event estimates. No optical input-to-photon claim |
| mean and median FPS | 1000 Ã— count / sum of intervals, and sample median of 1000 / interval respectively. Average the two central observations for even medians |
| percentiles and lows | p50 is the sample median. p95, p99 and p99.9 use one-based nearest rank ceil(p Ã— n). Each low is 1000 divided by mean of the slowest ceil(n Ã— fraction) intervals. Require at least 100 or 1000 samples for 1% or 0.1% respectively |
| pacing | Population variance is mean squared distance from mean interval. Report its square root and dimensionless coefficient of variation. Lower CV indicates less dispersion |
| stutter | Strictly over twice the chain/domain median is slow. Count slow intervals, maximal contiguous episodes, longest streak and episodes Ã— 60,000 / sum of observed intervals. Missing intervals end streaks. This heuristic can miss uniformly slow delivery |
| refresh | Count observed display durations longer than one nominal refresh period plus 0.1 ms rounding tolerance. This is a budget comparison, not an actual missed VBlank. Requested sync interval, flags and tearing permission are retained. VRR engagement is unavailable. Irregular pacing and tearing permission cannot establish it |

Only reported Intel XeSS-FG and AMD AFMF types count as generated. Repeated and unknown types are not assumed generated. Generated presentations, display events and application work can have different counts. Neither per-frame GPU wait nor an isolated display latency establishes a bottleneck.

[Offline three-pair pacing comparison](docs/pacing.md) reads closed v2 study receipts only.
