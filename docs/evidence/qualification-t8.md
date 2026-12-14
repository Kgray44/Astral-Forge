# T8 · Independent telemetry qualification

**IN_PROGRESS · 2026-12-14. No provider or release promoted to qualified.** [Lab and reproduction](../../qualification/README.md) · [Acceptance matrix](../../qualification/acceptance.json) · [56 detailed records](../../qualification/registry.json) · [Dependency review](../../qualification/LICENSES.md)

Scope covers AF-001/003/005/007/010/011/012/013/014. Combined verification baseline `01d08dd` reconciled through `c5b8ab5`. Current T0–T7, T9, T10 and Phase 1 inputs in [revisions.json](../../qualification/stack/revisions.json). Use the revision of this change for the lab. Tests use isolated source snapshots of the indicated crate trees. This does not establish integration of every branch tip or of the shipping desktop. Local Windows 11 Home 26300, AERO X16 1WH, FB0A, Ryzen AI 7 350, 16 logical processors, Rust 1.99.1 x64 MSVC debug and Python 3.12 and Node 24.18.0. No elevation, installation, live trace, low-level polling, tuning or physical benchmark. No automated review or owner acceptance implied.

## Integrated acceptance and physical admission

The [governing matrix](../../qualification/acceptance.json) separates implementation, contract, synthetic, recorded, physical, production, integrated qualification, owner review, unsupported and blocked scopes. It records the PR revision and merge separately. Each claim is limited to its text. [Provider criteria](../../qualification/registry.json) apply independently. Reviewed Git objects, dated PR status, base branches, merge ancestry into main and source receipts. Check the snapshot timestamp before using a row for a newer candidate.

| Workstream | Repository evidence at snapshot | Qualification boundary |
|---|---|---|
| Phase 1 | #3 draft | Native public desktop and AERO observations. Original interruption remains open. |
| T0 | #2 merged | Windows counts and replay. Unresolved population difference. |
| T1 | #12 draft | Windows registration and replay. Confirm real host limits. |
| T2 | #7 draft | SM2, battery and storage observations. No thermal clearance. |
| T3 | #8 draft | Nine lifecycle checks, Radeon replay. Measure wake transitions separately. |
| T4 | #11 draft | Recorded events, no completed AERO functional pair. |
| T5 | #10 and #14 merged | Memory events and [access review](etw-access-t5.md). Current-token limits remain. |
| T6 | #5 merged | Task cycles and imports only. |
| T7 | #6 and #15 merged | Echo replay and recovery. Repeat durability and physical write tests on the integrated store. |
| T8 | #13 draft | Independent lab, bounded comparisons and cooperative admission. |
| T9 | #9 draft on Phase 1 | Recording and directory checks. Live rendering and acceptance open. |
| T10 | #16 draft | Hosted core delivery, interrupted UI comparison and isolated subscriber replay. Full desktop gate open. |

### Machine scope

T0 Governor enforces per-instance claims. Two unrelated instances have separate lease maps. Session-local lock names, ETW name checks and a producer's SM2 copy mutex cannot serialize the whole qualification. The [shared admission protocol](../operations/qualification-t10.md#exclusive-admission-and-shutdown) therefore adds one Windows mutex to cooperating outer controllers. It keeps the existing resource-specific exclusions, T0 approvals, watchdog and safety checks. The [entry point inventory](../../qualification/README.md#shared-machine-admission) also lists gaps. Never nest guarded CLIs or infer clearance from a released mutex.

The [Windows job at 632ca16](https://github.com/Kgray44/Astral-Forge/actions/runs/49387138871/job/152001126643) confirmed a Python controller excluded a separate Sentinel Rust process, a subsequent child acquired and exited without Drop, and a new Python owner again excluded the Rust process. Private test names only. Python also refused recursion and recovered after exceptions. Windows registration and refresh, 21 T2 library tests, nine GPU lifecycle checks and six combined checks passed. No live ETW, low-level access or performance workload. Other login sessions and uncooperative programs were not exercised. See the subsequent native ownership review below.

T8 coordinated the active streams around T2's exclusive observation. T2 reported releasing both locks at 20:31:46 UTC. At 20:48 UTC T2 again held both locks, this time for live SM2 acquisition. No competing T8 work ran. T4 remains next for two short, independently admitted functional windows under one controller. T3 is reserved after T4, followed by T5. Phase 1, T1 and T10 received the hold. [T4 preflight](https://github.com/Kgray44/Astral-Forge/blob/8b89349/probe/graphics.py) excludes the HWiNFO process itself. Retain this hold through sensor ownership and cleanup. T3's sleeping-adapter arm lacks a compatible independent GPU safety feed. Exclude it. ETW rights and any elevated diagnostic consent require separate verification in the owning stream. Other work remains offline or hosted. Require explicit release and fresh preflight for every handoff. Recheck sensor engines, trace ownership, builds, user activity and reserves. No slot grants physical authorization.

### T2 and T4 recorded evidence

[T2's early receipt](https://github.com/Kgray44/Astral-Forge/blob/1e404db/docs/evidence/hardware-t2.md) reported MythCool and HwMonitor64 absent, HWiNFO64 8.48-5990 open but no readable SM2 map. The earlier unidentified 87.05 °C ACPI observation remains separate. At 20:47:55 and 20:48:08 UTC T8 found neither SM2 object. At 20:48:34 both the global read-only mapping and mutex were accessible. T8 inspected presence only while T2 owned both leases and performed the sole live read.

**SM2 delivery verified on this AERO, thermal admission unchanged.** [Offline check](../../qualification/sm2.mjs) of the private T2 tape from 20:49 UTC, SHA-256 `a9f7aebd9ae783cc9dd1db394b38872164f8dca3008a16c2ef0e97a082705073`. Sentinel replayed the closed tape twice. Explorer 0c5bf37 and Fusion e173764 matched all 3,141 samples and stamps including the initial gap. Provider `hardware.hwinfo` 0.1.0/SM2.1, 19 device groups and 349 readings. The first batch holds current, minimum, maximum and average fields. Five more batches contain current fields only. Each successive UTC stamp minus age advanced exactly two seconds. Ages ranged from 1,683,073 to 1,910,650 µs. All rows share the publisher tick. A good record and changing tick do not certify per-field freshness.

The original group `f0000501.0` is `CPU [#0]: AMD Ryzen AI 7 350: Enhanced`. Below are type 1 current values in °C. These are source reports with unspecified measurement class and unverified accuracy. Summary fields have a separate reset window.

| Reading ID | Label | Six-poll range | Admission assessment |
|---|---|---|---|
| 01000000.current | CPU (Tctl/Tdie) | 76.375–86.250 | Distinct combined control/die report. Candidate for observation only. |
| 01000005.current | CPU SOC | 61.197–64.030 | Distinct SoC report. Keep separate. |
| 01000008.current | CPU CCD1 (Tdie) | 22.000 throughout | Exclude from safety decisions pending validation. |
| 01000004.current | CPU Core | 100.000 throughout | Exclude. All eight separately numbered cores varied on every poll. |

The first Tctl/Tdie summary maximum of 87.625 °C describes the provider reset window. It is outside the six-current-value statistic. Fusion hid expired values after the 10 s descriptor horizon in a simulated time advance. That horizon is no proof of safe watchdog response. Keep First Light's separate 83 °C zone start gate, GPU, power, activity, AC and shutdown requirements. No generic CPU threshold, substitution of a summary for a current value, or reliance on either constant. Require validated per-channel timing, OEM limits and margins for this deployment, independent abort and actual sensor loss/restart checks before changing policy.

A second independent replay used the private 20:54 UTC tape, SHA-256 `7ab167870e0eb1d306209d2c64210c3381221bb46e42c346c3f09e5fde1861a1`. Another 3,141 fields matched T0 twice, Explorer and Fusion. Six polls, age 92,737–2,050,168 µs, five observed publisher advances of 2, 2, 4, 2 and 2 seconds. No fabricated intermediate sample. Tctl/Tdie ranged from 79.375 to 86.375 °C and SoC from 62.002 to 64.128 °C. Both suspect channels remained constant. Neither series establishes absolute accuracy.

All 1,396 IDs matched despite distinct run and boot-scoped anchors. The provider version and generation number stayed the same. Taxonomy and semantics changed on 176 descriptors, including eight individually numbered core temperatures. The [T10 reader](https://github.com/Kgray44/Astral-Forge/blob/e173764/ui/explorer/stream.ts) refused to join old data across the anchor boundary. An additional synthetic selection using the first anchor and the second Core0 definition rejected the prior points, while the unchanged selection yielded all six. Keep the catalog and original identity with every stored epoch.

Private battery tape SHA-256 `6b22f1287d92ad365d5c2af6dd047e1694ee9e0d1c1a900796d25c8e4488f899` replayed twice in T0 and once through T10's reader. One closed batch, one initial gap, seven good observations and unsupported battery temperature, age 3,182 µs. Original capacity mWh, voltage mV, signed rate mW, cycles and power state preserved. No simultaneous comparator or thermal inference.

Five interrupted [T4 captures](https://github.com/Kgray44/Astral-Forge/blob/28b4d62/docs/evidence/graphics-t4.md) at ca2aa13 and b6ec966 yielded 31, 30, 30, 52 and 114 events in [digest order](../../qualification/partial_frames.mjs). Verified run, boot, task, creation time, sequences, flags and all 7,453 fields. Earlier Explorer revisions ce9b3d8 and 1109928 accepted the individual catalog and batch calls but rejected raw batch envelopes in the generic reader. T9 d48d4a5 imported the same five files and retained incomplete status, matching every field and stamp. The updated reader also matched the three SDK tapes, 33 First Light cases and 324 native observations. Zero interrupted trials entered performance comparisons.

### Fusion review

[Native source](https://github.com/Kgray44/Astral-Forge/blob/bf9cf41/native/src/fusion.rs) links Phase 1, optional workers, Sentinel subscriptions and Echo. [Policy](https://github.com/Kgray44/Astral-Forge/blob/bf9cf41/native/src/observation.rs) reserves storage and leaves diagnostic and low-level activation gated. The initial host configures available worker fields. Compare T1 registration limits and actual subscriptions before enabling more groups. Confirm single-instance ownership across logins, sensor-owner exclusions and shutdown. A production import is insufficient to pass a journey.

The [first native build](https://github.com/Kgray44/Astral-Forge/actions/runs/49386517681/job/151998937422) failed with E0509 constructing Projection. The [fix](https://github.com/Kgray44/Astral-Forge/commit/beee11c) changes the initialization. Preserve this failed build outside performance comparisons. T8 independently exercised the [actual subscriber and history reader](https://github.com/Kgray44/Astral-Forge/blob/bf9cf41/ui/explorer/stream.ts) against PSAPI, Radeon, MemoryInfo and the private battery tape. All 23 original samples and stamps matched. Synthetic transport added 2 ms backlog and 1.25 ms transit. Tests verified adjusted age and nulls, rejected replayed cursors, announced two injected losses, tracked skips and drops, excluded changed original IDs from history and cleared old channels on run change. No native IPC or rendered timing claim.

The [beee11c run](https://github.com/Kgray44/Astral-Forge/actions/runs/49387699814/job/152003130367) passed native compilation but timed out waiting for 4,100 directory matches. Both fixtures used the same boot, task ID and creation ticks, which denote one device under canonical grouping. T9 assigns distinct task IDs. Keep this failed journey separate.

[Native ownership at d5b1616](https://github.com/Kgray44/Astral-Forge/blob/d5b1616/native/src/ownership.rs) checks membership in the named controller job and retains a handle to the existing qualification object for an enrolled child. Direct starts acquire the outer lease themselves. Both paths acquire a second observation guard. The controller sets kill-on-close before resuming its assigned child. Code inspection alone cannot establish cross-login cleanup or absence of competing old binaries. The [newer Fusion source](https://github.com/Kgray44/Astral-Forge/blob/e173764/native/src/fusion.rs) holds SM2 and direct drive polling, admits a battery path separately and disables duplicate core NVML. T8 retested the actual e173764 subscriber with synthetic cursor, adapter state, pause and stale transitions and the original recordings. This does not enroll the private SM2 source into production.

The [e173764 hosted job](https://github.com/Kgray44/Astral-Forge/actions/runs/49389489027/job/152009485109) passed native tests and the offline Explorer step. Its [bounded collector](https://github.com/Kgray44/Astral-Forge/blob/e173764/native/examples/hosted_collector.rs) used the production Engine. The initial Phase 1 → Sentinel path delivered observations. Echo suspended under its reserve, lease or capacity gate, with zero saved and 14 dropped. The UI connection was refused after the collector windows. Preserve the logs and exclude the entire comparison, including those windows. This demonstrates limited host wiring and explicit loss. It leaves durable operation, actual IPC performance and a full desktop journey open.

Use the [T10 procedure](../operations/qualification-t10.md) to verify the packaged host, provider ownership, separate observer costs, overload recovery and owner journeys. No integrated pass or owner acceptance.

## T8.01, T8.02 and T8.09 · Compatibility and accuracy

Records inherit the named environment and common acceptance gates. Driver versions come from [First Light](first-light.md). Only tested measurements have supported entries. Other targets indicate intended coverage. The registry records T8's independent scope. Source-owner results require separate review. Automated checks enforce evidence links and reject a qualified state missing any gate.

On the reference Windows host, T0 `windows.performance` 1.0.0 produced five 1 Hz observations of ProcessCount, ThreadCount and HandleCount. All 15 were good and identical after two tape replays. Each call was bracketed with two [Toolhelp process snapshots](https://learn.microsoft.com/en-us/windows/win32/api/tlhelp32/ns-tlhelp32-processentry32w) and compared with [PSAPI counts](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-performance_information). Observed snapshot spans were 29.533–36.402 ms. In this run all ten process differences were zero. A preliminary run differed by one, consistent with possible change during the interval. Thread differences were −51 to −44. Toolhelp included 48 idle threads in every snapshot. Excluding them would leave −3 to +4. This suggests a scope difference. Do not apply a fixed correction. Both APIs share Windows accounting, churn is unbounded, and handles lack an independent comparator. No physical accuracy pass.

Private `.private/t8-evidence/os.json` SHA-256 `C96F312BF605349E6DBD2DCB664AB631A7B8F4E768DD16BB6927DE59FB5A0941` contains aggregate differences only. Also verified all three hashes from [T0 evidence](sentinel-v1.md). The original recording replayed twice, five batches and 15 good values. The sanitized fixture preserved all five expected process counts, times and initial gap. Its timestamps are relative and unsuitable for external correlation.

## T8.03, T8.06 and T8.08 · Observer and stability results

Two SDK providers in a single runtime with 32 retained batches, 2 MiB history, four pending jobs. Ten virtual seconds per trial. One warmup then three measured repetitions per mode in alternating order. Identical outputs across repeats. The active reader received every batch. Scheduler reported zero dropped series or missed periods. A reader starting at the end lost 20 and 70 records at the two highest rates. The API reported the exact eviction count. Consumer cursor advancement must be independent of UI rendering.

| Synthetic profile | Samples / batches | Batch JSON bytes | Peak charged history bytes | Lab wall time per trial, ms | Process CPU, ms |
|---|---:|---:|---:|---|---|
| Passive | 6 / 4 | 1,315 | 4,893 | 1.274, 1.203, 1.065 | below timer resolution |
| Standard | 82 / 12 | 10,502 | 46,644 | 2.005, 1.907, 2.139 | below timer resolution |
| Engineering | 322 / 22 | 36,891 | 171,663 | 5.203, 5.555, 5.771 | below timer resolution |
| Benchmark | 1,202 / 52 | 132,582 | 388,851 | 15.522, 15.634, 18.559 | 15.625 each |
| Diagnostic | 3,202 / 102 | 346,953 | 529,152 | 39.871, 42.964, 39.261 | 31.25, 46.875, 46.875 |

Short synthetic leak screen only. The process reported 141 handles after every trial, zero per-trial handle growth and zero Windows write-transfer bytes during each measured section. Working set rose from 12,890,112 to 13,066,240 bytes. Allocator retention and a leak cannot be distinguished in this window. First and last diagnostic elapsed times were 39.871 and 39.261 ms. No long-run slope claim. Two prior incomplete or overlapping attempts excluded. The PowerShell wrapper checks common build processes and rejects overlap. Very short or unrecognized workloads can escape sampling.

Independently replayed the pinned First Light lab and observer files twice. All 33 completed cases in 11 workload families matched expected repetition counts. Across 146 samples, elapsed acquisition averaged 12.212 ms (sample SD 11.819, maximum 78), mean UTC spacing 468.932 ms. Includes setup observations. This age field measures acquisition duration. No inferred scheduler lateness. Observer trials comprised 15 six-second windows, three per mode. Normalized CPU mean ± SD was 0.021 ± 0.009% sleeping, 0.027 ± 0.009% collecting, 2.889 ± 0.225% spatial, 1.433 ± 0.292% flat and 0.335 ± 0.038% unfocused. Collector end RSS averaged 64.53 MiB. Spatial and flat mean callback p95 was 6.2 ms. No canvases remained in unfocused trials. Document visibility stayed true. GPU board readings averaged 12.83 W collecting and 15.74 W spatial, including unrelated work. No attribution to UI, dGPU activation, presentation rate or net power impact. These are historical Phase 0 observations.

T0's separate reference costs matched the published hashes and order. Three pairs of ~4.5 s windows gave 148 sampled peak handles in each and 4,445 output bytes per active window. See [T0 uncertainty](sentinel-v1.md). Current integrated collector CPU, working set, physical storage traffic, sustained growth, wakeups, energy, sampling and presentation latency remain open in every operating mode.

## T8.04, T8.05 and T8.10 · Faults and integration

- The Rust lab passed 16 tests. T0's own 24 harness tests and isolated worker executable also passed. The lab killed no unrelated process. A fixed worker exited during discovery and separately blocked beyond 1.2 s. The supervisor reaped each leaf on crash, timeout, cancellation or stop. Dependency, access, disappearance, failed reads and unsupported faults did not prevent peer delivery. Recovery started a new generation. Malformed samples were rejected, stale values expired to null and backwards monotonic time failed. A UTC step marked a gap.
- Queue saturation reported three dropped series and six skipped periods. A burst of 128 events through an eight-batch ring reported 120 losses. A 1,501-series fixture with a reused PID and three creation times retained distinct task identities. Governor tests rejected projected reserve equality on each drive and revoked leases on AC, quiet, authorization, watchdog, visible stop or sensor safety loss. These are injected conditions. Actual independent thermal abort, power transitions and recovery remain untested.
- Six combined tests passed on Windows. Twelve Windows groups and eight graphics sources accepted initialization, cancellation before discovery and shutdown. No device reads were started by those tests. T2's HWiNFO and Libre pair conflict on `sensor.low-level`. Libre and storage conflict on `storage.health`. All eleven T5 profiles accepted bounded configurations and rejected excessive durations. No trace session created, so abandoned-session recovery remains open. T6 rejected AMD for synthetic Intel PCM input and preserved both ratios through its own tape and T0. A run ID alone cannot substitute for T6's session ID.
- T4 rejected the wrong PID. All 24 synthetic 16 ms presentation observations retained 100 µs age through T0 and six Echo writes, read back without loss from 57,344 logical SQLite bytes. Cancellation before append left the store empty. Echo on merged main passed seven storage tests and two recovery tests, including explicit SQLite full at a 4 MiB policy, failed admission before file creation, prior-commit survival, interrupted transaction recovery, rollback journal, migration and corruption. Disposable files only. No volume was filled.
- [Phase 1 recording](https://github.com/Kgray44/Astral-Forge/blob/bfea0cb/docs/evidence/ignite-the-core.md) from `8e1c5e4` matched SHA-256 `7bb3c2d1992f4e6ce0699b569b6de4b3179cba27c1214ee832cc0d06307ade6c`. Six retained batches × 54 observations reached Echo, zero rejects and drops, 65,536 logical in-memory SQLite bytes. All restored catalogs and batches matched the imported epochs. GetIfTable2 rx and tx transition from Reset to Derived. The bridge changes descriptor classes, requiring a second generation. One native gap becomes two imported gaps. Preserve this discontinuity and prior catalog until T0 and Phase 1 settle stable source classification. The original trial aborted. Replay cannot complete it.

### Independent rerun of adapter fixtures

In addition to the six combined Windows tests, 34 focused owner tests passed on the pinned trees. T1 ran two memory worker tests with ordinary Windows reads, freshness, corruption and synthetic failure coverage. T2 replayed a battery observation. T3 replayed Radeon data and checked XRT import privacy. T4 ran ten synthetic frame, statistics, lifecycle, loss and attribution tests including split display paths, a competing task and a compositor. Gaps and timebase mismatches prevented attribution. T5 replayed a sanitized MemoryInfo recording without starting ETW. T6 ran seven import checks and one recorded process-cycle replay. T7 ran seven analysis and three host checks, including cross-provider correlation and a sanitized recording. The independent lab also replayed the T3 tape twice (four good values and two unsupported edge temperatures) and the T5 tape twice (four good events). These passes are restricted to the recorded subsets and fixtures.

### Shared diagnostic ownership and event timing

T4's real two-second capture budget and all eleven T5 budgets conflicted in both request orders on each modeled drive. Reserve equality refused admission and revoked an existing T4 lease. No session started. For synthetic frames from the T4 parser and controlled T5 events, 100 ticks at 10 MHz matched at a 10 µs radius and missed at 9 µs despite a 60 ms frame delivery offset. A negative offset and reused PID with a different creation time remained a different task. Malformed QPC failed. A recorded T5 event from a different run could not join the frame despite the same numerical QPC.

[The T5 owner test](etw-t5.md) reports a session absent 600 ms after controller interruption and a successful restart. T8 reviewed the [recovery helper](../../crates/etw/src/windows/lease.rs) and [CLI](../../crates/etw/src/main.rs). The CLI selects the watchdog and routes the private helper entry point. The plain adapter constructor has no helper. Integrated acceptance needs the guarded path or a separately supervised worker, including a startup deadline and confirmation of helper exit. Loss of both controller and helper remains open. T8 did not reproduce live trace failure.

### Explorer and Phase 1

[Explorer at ce9b3d8](https://github.com/Kgray44/Astral-Forge/blob/ce9b3d8/ui/explorer/recordings.ts) read the same T0, T3 and T5 tapes. All 15 observations matched their original sample, stamp, source descriptor, quality and age-adjusted UTC. The pinned First Light file yielded all 33 completed cases and preserved the unmapped thermal label. All 324 native readings, 49 nulls, original qualities, timestamps and one gap matched directly in Explorer. These checks cover the real file parser and model. No browser rendering or interactive acceptance.

This agrees with the [Phase 1 decoder check](https://github.com/Kgray44/Astral-Forge/blob/34db439/crates/sentinel/examples/verify_ignite.rs). The [T8 regression](../../qualification/tests/bridge.rs) confirms that the second frame has no gap immediately after decoding. [Hub ingestion](../../crates/sentinel/src/hub.rs) marks the first batch after catalog replacement. Keep this boundary distinct from missing observations in loss accounting.

The Phase 1 readiness bridge at f19c35f passed both owner tests and six recorded updates. Network availability was pending during the reset, then available for derived observations. The NPU meter did not promote unsupported engine activity. Integrated graphics and cooling stayed unsupported. Pause, stale service and disconnection cleared activity readings in the replay.

### Paired synthetic pipeline

The local correctness run compared identical Sentinel envelopes with and without the Echo inbox. Explorer verified each observation against the T0 fixture formula. Per arm, passive through diagnostic contained 12, 164, 644, 2,404 and 6,404 observations respectively. All 9,628 survived storage and history readback. The first run exposed extra chart breaks. A five-second period exceeds the 3.1-second stale horizon. The reader preserves consecutive sequences and raw gap flags while breaking each affected trace after expiry. Nine additional breaks were expected in passive and three in each other profile. These are freshness breaks, distinct from lost events. See the [paired procedure](../../qualification/README.md#integrated-synthetic-profiles) for timing scope and bounds.

#### Hosted measurements at 3e49409

Raw synthetic trials on [Windows](qualification-t8-windows.json) and [Linux](qualification-t8-linux.json) include run links. One warmup per profile was excluded. Each row summarizes three alternating paired repetitions of 20 virtual seconds. The first two timing columns are mean extra wall time ± sample SD in milliseconds for queued Echo storage versus the same active subscriber alone. Windows stored in memory. Linux used fresh files and verified readback after reopening all 20 stores. These debug runs use different environments and storage. Compare arms within a runner only.

| Profile | Windows extra ms | Linux extra ms | Peak queued batches | End store bytes | Linux median write bytes | Windows median Explorer import ms |
|---|---:|---:|---:|---:|---:|---:|
| Passive | 3.67 ± 0.05 | 8.19 ± 0.45 | 2 | 49,152 | 491,520 | 0.160 |
| Standard | 17.23 ± 0.28 | 29.05 ± 1.06 | 6 | 57,344 | 1,417,216 | 0.449 |
| Engineering | 49.68 ± 1.00 | 69.79 ± 2.32 | 9 | 65,536 | 2,572,288 | 1.464 |
| Benchmark | 161.43 ± 5.06 | 208.05 ± 7.32 | 9 | 90,112 | 6,037,504 | 3.003 |
| Diagnostic | 414.17 ± 3.21 | 477.43 ± 10.57 | 9 | 143,360 | 11,825,152 | 6.874 |

Each measured arm delivered 28,884 observations per platform across five profiles. Zero unexplained loss, skipped periods or queued batches on close. Queue bytes peaked at 133,163. Process counts after each pair stayed at 62 handles on Windows and six file descriptors on Linux. Working set snapshots after closing the stores on Windows were 10,645,504, 10,854,400 and 11,046,912 bytes after the three diagnostic pairs. This short sequence warrants a longer leak check. Windows median process CPU for each storage arm in profile order was below resolution, 15.625, 62.5, 203.125 and 531.25 ms. No Windows transfer bytes inside those memory-store windows. In diagnostic mode the Windows medians of per-trial p95 dispatch, queue flush and query durations were 0.399, 12.034 and 4.026 ms. Linux equivalents were 0.320, 15.403 and 2.949 ms. No live scheduler or UI latency inference.

Diagnostic mode made 204 individual commits even though it flushed a queue. Linux charged 11,825,152 write bytes in each window while the resulting store occupied 143,360 bytes. These OS counters include transaction traffic and exclude open and readback. They do not measure SSD wear. The discrepancy prompted the bounded grouped-write comparison. No production change.

### Commit grouping

In the [separate Linux comparison at 42c4782](https://github.com/Kgray44/Astral-Forge/actions/runs/49381549632/job/151981260505) all three diagnostic repetitions retained the same 6,404 observations in 204 batches. Individual commits took 547.735, 778.013 and 566.132 ms. Groups of up to eight took 178.122, 142.013 and 150.589 ms for 33 commits. The kernel charged 11,825,152 and 2,174,976 write bytes respectively in every pair. Both reopened stores occupied 143,360 bytes. Commit latency and loss exposure on interruption need separate measurement before changing durability policy.

### Discovery through 100,000 series

Raw [Windows](qualification-t8-discovery-windows.json) and [Linux](qualification-t8-discovery-linux.json) results from 5a8890a use [this pinned stack](https://github.com/Kgray44/Astral-Forge/blob/5a8890a/qualification/stack/revisions.json) and the [five-tier design](../../qualification/README.md#catalog-size-and-subscriptions). Each cell below gives the median of three complete hosted synthetic trials in milliseconds. Discovery includes fixture creation, connection and catalog lookup. Dispatch covers four Runtime ticks. Sub is the hot subscriber. Append and query are in-memory Echo with exact readback. Encode and pipe each include catalog plus page traffic. Decode measures JSON.parse in Node. Install includes time to reject catalogs over the old whole-view limit. Apply is unavailable after a rejection. These stages have different boundaries. Do not sum medians into a latency estimate.

| Host | Discovered | Discovery | Dispatch | Sub | Append | Query | Encode | Pipe | Decode | Install | Apply |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| windows | 8,192 | 35.158 | 0.587 | 0.038 | 21.951 | 22.323 | 4.447 | 5.755 | 7.555 | 13.267 | 0.793 |
| windows | 20,000 | 91.492 | 1.522 | 0.034 | 42.973 | 53.149 | 10.934 | 13.667 | 18.489 | 27.678 | — |
| windows | 32,768 | 144.544 | 8.821 | 0.037 | 67.647 | 84.847 | 17.243 | 24.274 | 30.333 | 42.779 | — |
| windows | 65,536 | 296.807 | 13.088 | 0.049 | 137.998 | 169.559 | 33.724 | 44.422 | 59.724 | 80.455 | — |
| windows | 100,000 | 456.425 | 5.343 | 0.054 | 211.338 | 262.410 | 52.719 | 65.131 | 92.148 | 115.443 | — |
| linux | 8,192 | 29.317 | 0.390 | 0.028 | 17.254 | 17.440 | 2.757 | 7.150 | 10.682 | 11.272 | 0.817 |
| linux | 20,000 | 74.154 | 0.811 | 0.026 | 34.147 | 39.538 | 8.774 | 9.622 | 25.829 | 30.954 | — |
| linux | 32,768 | 113.429 | 0.820 | 0.027 | 54.764 | 62.828 | 14.989 | 20.266 | 42.069 | 46.919 | — |
| linux | 65,536 | 218.707 | 11.005 | 0.036 | 109.575 | 123.926 | 31.041 | 34.230 | 83.558 | 79.355 | — |
| linux | 100,000 | 332.638 | 2.865 | 0.038 | 165.699 | 190.908 | 48.286 | 47.390 | 128.838 | 125.689 | — |

Exactly 64 subscriptions at each size. Observed 32 sequences at 1 Hz and 32 at 2 Hz in virtual time. All 192 samples arrived in each trial with no active loss, skips, rejects or unexplained gaps. No wall-clock sampling-rate claim. The 64-batch, 64 MiB hot history charges the corresponding catalog with each batch. A reader arriving after two virtual seconds saw the following on both platforms. Echo used a separate 32 MiB policy.

| Catalog | Providers | Catalog bytes | Page bytes | Hot batches / delivered | Hot bytes | Late loss | Echo bytes |
|---|---:|---:|---:|---:|---:|---:|---:|
| 8,192 | 1 | 3,322,944 | 21,086 | 4 / 4 | 13,312,550 | 0 | 188,416 |
| 20,000 | 3 | 8,110,976 | 22,150 | 10 / 10 | 29,535,427 | 0 | 258,048 |
| 32,768 | 4 | 13,291,776 | 22,490 | 12 / 12 | 39,897,320 | 0 | 405,504 |
| 65,536 | 8 | 26,583,552 | 24,615 | 20 / 24 | 66,478,780 | 4 | 700,416 |
| 100,000 | 13 | 40,560,899 | 27,492 | 20 / 40 | 63,834,770 | 20 | 1,007,616 |

[The first run at e8973a8](https://github.com/Kgray44/Astral-Forge/actions/runs/49383931495) confirmed the 8,192-series limit of the recording model. [T9 at 1109928](https://github.com/Kgray44/Astral-Forge/blob/1109928/ui/explorer/directory.ts) keeps that limit and supplies a separate incremental index. The index reached every tier. Each trial verified the first and last page, filtered search and exact descriptor in the last provider. An isolated single-series view accepted all matching samples, four at the smallest tier and two otherwise. Time in ms, median of three. Load includes the directory's own UTF-8 decoding and indexing. Peak RSS is the maximum of three Rust child peaks in bytes, including the fixture, catalogs, history and IPC buffers. Node is separate.

| Host | Series | Pages of 128 | Load | Browse | Search | Selected update | Peak RSS |
|---|---:|---:|---:|---:|---:|---:|---:|
| windows | 8,192 | 64 | 19.338 | 0.159 | 1.249 | 0.077 | 30,310,400 |
| windows | 20,000 | 157 | 53.307 | 0.321 | 0.566 | 0.083 | 51,937,280 |
| windows | 32,768 | 256 | 80.441 | 3.731 | 1.255 | 0.104 | 75,108,352 |
| windows | 65,536 | 512 | 159.692 | 4.027 | 1.673 | 0.117 | 135,307,264 |
| windows | 100,000 | 782 | 242.673 | 2.858 | 0.486 | 0.092 | 198,209,536 |
| linux | 8,192 | 64 | 23.463 | 0.170 | 1.435 | 0.081 | 33,349,632 |
| linux | 20,000 | 157 | 57.315 | 0.422 | 0.624 | 0.083 | 55,193,600 |
| linux | 32,768 | 256 | 88.316 | 0.647 | 1.641 | 0.086 | 80,723,968 |
| linux | 65,536 | 512 | 172.833 | 3.755 | 1.358 | 0.127 | 146,132,992 |
| linux | 100,000 | 782 | 272.669 | 3.416 | 0.512 | 0.118 | 215,052,288 |

At 100,000 descriptors the hot ring retained half the delivered batches despite a small active set. Rust process memory also exceeded the initial 100 MB collector target at the two highest tiers. Measure the production allocation and catalog sharing before expanding any default. This is a Node model and process-pipe measurement. WebView2 rendering, native endpoint timing, energy, sustained retention and hardware responsiveness remain separate gates.

### Independent checks of hosted consumer measurements

The [receipt check](../../qualification/consumers.py) compares [T7 A](echo-durable.jsonl) with [T7 B](echo-durable-repeat.jsonl) at 5eb1bfb. Thirty matched inputs, 21 matched file pairs, matching recovered counts and epoch checksums. All six paced minutes met the 60 deadlines. The 10,000-active runs each committed 188,936 observations and retained 112,186 raw or event observations. The kernel charged 223,899,648 write bytes for a 20,717,568-byte final file in each. The slowest ticks took 652.287 and 920.874 ms. Readers timed out 0/4,460 and 2/4,297 times respectively. Preserve these failures in the denominator. Keep progress reporting and reader deadlines independent from ingestion.

All four [Explorer receipts](https://github.com/Kgray44/Astral-Forge/blob/0c5bf37/docs/evidence/explorer-scale.json) from 5debd18 matched the [hosted Windows job](https://github.com/Kgray44/Astral-Forge/actions/runs/49387292510/job/152001687710). Recomputed delivered rates and effective transfer rates from counts, bytes and elapsed time within rounding. Excluded the earlier failed tray journey. Debug WebView2, one selected synthetic gauge, one complete journey, separate from the Node timings.

| Discovered | First page ms | Full load ms | Animation callback p95 ms | Delivered observations/s |
|---|---:|---:|---:|---:|
| 20,000 | 271 | 549 | 18.1 | 4.00 |
| 32,768 | 245 | 838 | 17.8 | 4.23 |
| 65,536 | 244 | 1,650 | 18.0 | 3.79 |
| 100,000 | 236 | 2,499 | 17.8 | 4.16 |

Full load includes catalog serialization, IPC, indexing and display. At 100,000 series the transfer contained 43,239,134 bytes. The native working set was 123,858,944 bytes, child working sets summed to 591,167,488 bytes with possible shared-page duplication. The 8,192 tier has T8 model and pipe timings only. Callback intervals cannot establish presentation latency.

### Synthetic database performance

[Initial T8 Windows CI](https://github.com/Kgray44/Astral-Forge/actions/runs/49375457835/job/151959425538) at da730f2 used Echo c167a30. It rotated 24 batches of 2,048 synthetic gauges per trial, three repetitions and five queries per store per repetition. The median ingest rates were 886,139 samples/s in the hot hub, 823,579 in plain SQLite and 630,165 with zlib. Median / nearest-rank p95 query times over the 15 raw timings were 0.898 / 1.144 ms, 11.058 / 11.360 ms and 11.474 / 11.701 ms respectively. The p95 is the maximum at this size. In-memory SQLite allocated 6,021,120 bytes plain and 294,912 compressed. Independently recomputing [T7's prior run](echo-t7-scale.json) yielded different Windows ingest medians of 1,179,551, 1,086,314 and 785,713. Runner and revision differences preclude a regression claim. No physical disk or day-long projection. The [merged Echo rerun](https://github.com/Kgray44/Astral-Forge/actions/runs/49376764054/job/151964151683) at 05e817b used the same design. Median ingest rates were 1,274,322 / 1,108,763 / 871,148 samples/s. Median and p95 query times were 0.707 / 1.002 ms, 8.040 / 8.457 ms and 8.760 / 9.307 ms in the same order. Both SQLite sizes matched the earlier run.

## T8.07 and T8.11 · Disposition

[License inventory](../../qualification/licenses.json) covers 431 Rust, 76 npm and nine Python identities, including all 420 locked external Phase 1 native packages. No packaging clearance. [Review and remaining holds](../../qualification/LICENSES.md). Private inputs stay on the owner machine. Recordings are read-only. All Git evidence is aggregated or synthetic.

The lab is usable independently. Full qualification still needs a reviewed integrated build, current device and permission matrix, real sensor equivalence, ETW and profiling cleanup, restart and long-running stability, and separately admitted quiet trials for every mode. Require fresh identified thermal inputs and independent cancellation. Do not use the unidentified zone as CPU die. No owner UX acceptance, new hardware calibration or unsupported control authorization. Recheck the [admission procedure](../../qualification/README.md) before each run.

Windows PowerShell ReserveGuard checked separate 32,212,254,720-byte floors. Local estimates were 16–64 MiB on C for small operations and up to 512 MiB per bounded single-job offline build or combined staging step, zero on D. Monitoring cannot enforce a quota against external applications, cloud tasks or previously started processes.
