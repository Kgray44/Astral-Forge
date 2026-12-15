# T10 in the Windows observatory

**IN_PROGRESS** · [Evidence and limitations](../evidence/fusion-t10.md) · [T8 acceptance procedure](qualification-t10.md)

Open **Signals → Observation** to see the current policy, dependencies, status, recovery delay and Echo counters. Standard starts with the existing Phase 1 collector. Changing a profile starts a fresh observation run for this process. Pause in the tray takes priority. Closing the window leaves the collector in the tray. Exit ends collection. No profile changes hardware, installs a dependency, starts a benchmark or grants trace permission.

Use **Catalog** to inspect source and quality, **Directory → Registered** for the current provider catalogs, **Dashboard → History** for committed samples, and **Timeline** for discontinuities and reported adapter power transitions. A snapshot read is explicit. Select an eligible profile, apply it, and press **Read display**, **Read audio** or **Read events** once. These inspect local metadata. Avoid collecting private session data unnecessarily. Each group is limited to one attempt per 30 seconds. Inspect individual quality even on successful delivery. A refused or missing worker leaves Core available.

For an active provider, **Policy** is the profile interval or the provider’s admitted minimum. **Scheduled** shows the current T0 target, with a range for different lane periods. **Last interval** uses monotonic timestamps from successive committed batches. It is unavailable on the first sample, after a gap or across a changed run or generation. **Setup** measures worker connection and discovery. This cost can lengthen the scheduled interval even while the CPU is busy. A target is eligible at the next controller tick. It cannot guarantee delivery. See the [recorded intervals and limitations](../evidence/fusion-t10.md#scheduling-in-the-interrupted-run).

The shared Starforge scene uses a fixed camera pivot, animated gas layers in Spatial and an integer refresh divisor during native ignition. Flat and suspended views disable the cloud animation. The GPU temperature node stays unavailable in this build because Core does not own NVML. The separate First Light watchdog does not supply desktop readings.

## Opening a frame sequence

In the native desktop, choose **Signals → Recordings → Open frame sequence**. Close any open recording first. Select the first run’s `sequence.json` on a local drive. Keep the original run folders together, including start and completion receipts, event streams, and the surface reports for a paired capture. No worker, PresentMon installation, ETW session or elevation is required for this operation.

The native file chooser accepts no webview path. The Rust reader checks the whole group, including both sets of manifests, the event digests, task and session identities, production evidence and any existing exports. It returns at most two regenerated tapes, each at most 8 MiB. Explorer checks the byte digests, run order and provider before replacing the empty list in one update. **Explore recording** opens one run. **Return to live** restores the live view. **Close sequence** releases the group together. A cancelled import discards its result.

Use the ordinary file input to inspect historical detached recordings. Such a frame recording cannot authorize a pair comparison. An integrity check does not authenticate the origin of a file. Matching device, provider, version, unit, original ID and semantics are still required for a gauge delta. Two physical processes with different creation times can correctly have zero compatible series.

The [Windows workflow](../../.github/workflows/windows.yml) generates two synthetic captures under a single temporary directory, opens their sequence with the production reader and passes the binary response into the T9 TypeScript decoder. Run that step with a fresh, absolute temporary parent used consistently by Windows and Rust, Node 24 and a built frontend. The ignored tests require a new child under the temporary directory. They do not exercise the modal picker or start a recording.

## Dependency and ownership matrix

The candidate integrates published changes in its own branch. Pins identify code inputs, independent of later review and acceptance. The first comparison used main `c5b8ab5`. The staged `8043907` desktop includes main `04ecb5c` and T5 #17. The [6695135 comparison overlay](../evidence/fusion-t10.md#final-controller-overlay) and [7cbce2f walkthrough overlay](../evidence/fusion-t10.md#attended-standard-walkthrough) are historical receipts for that stage only. The latter took the Phase 1 launch checks from b7bcf0a. Preserve those binaries and receipts. The follow-up changes require a new build, manifest and independent T8 review before any further physical check. The program brief in [#4](https://github.com/Kgray44/Astral-Forge/pull/4) is design context. The independent [T8 matrix](../../qualification/acceptance.json) records a separate snapshot.

| Input | Native path and budget | Boundary |
|---|---|---|
| Phase 1 #3 `1a8a90c` with shared presentation through `7770d5c`, network correction `d9b3b54` and T0 #2 `ec56e67` plus read-only schedule reporting | [Host](../../native/src/fusion.rs) and [Runtime](../../crates/sentinel/src/runtime.rs) share a stamp, Governor, Hub and scheduler. The original collector reads Windows PDH CPU and disk, memory, traffic and aggregate battery once. | Desktop, tray, Explorer and Echo reuse committed readings. Phase 1 NVML is disabled. Unknown zone labels confer no thermal authority. |
| T1 #12 `42d5695` | [Manifest](../../crates/windows-native/registration.json) and fixed workers under the caller token. Display 96 catalog / 32 active, audio 192 / 32, events 32 / 16. Explicit snapshots take available IDs in catalog order up to the group limit. | No automatic subscription. Core, disk, memory, network and power have a Phase 1 owner. Broad inventory, task, thread and GPU scans stay inactive. |
| T2 #7 `818c70e4` | [Platform](../../crates/hardware/src/windows/battery.rs) uses the Windows battery class, per-device details, 30 s nominal and at most 64 available IDs. Aggregate Windows power remains separate. | HWiNFO SM2, direct storage health and Libre stay held. They require continued independent clearance, T2 low-level exclusion where applicable and conflict checks for `sensor.low-level` and `storage.health`. Never start a producer to fill a gap. |
| T3 #8 `000bd27c` | [Controller](../../crates/gpu/src/host.rs) binds the existing PnP worker under passive policy, 5 s nominal, 64-descriptor ceiling. Preserve all power state IDs together. | D0 alone cannot establish work. DXGI, DXCore engines, full compute, clients, XRT and vendor calls remain inactive pending wake and ownership qualification. No second NVML reader. |
| T4 #11 `a7af83a` and #19 `98ec217` | PresentMon 2.6.1 capability and [capture budget](../../crates/graphics/src/lib.rs). The native [sequence reader](../../crates/graphics/src/sequence.rs) supplies verified groups to the existing T9 importer. The separate T4 functional controller holds one T0 reservation across repetitions and closes its First Light reader under both machine leases. | An executable's presence proves neither version nor authorization. No automatic ETW start. |
| T5 #10 and #14 `f8d3b26` plus #17 `f771d88`, #20 `66ed600` and #22 `61553b5` | [Permission inspection](../../crates/etw/src/access.rs) for Lifecycle and a separate [temporary diagnostic](../evidence/etw-uac-t5.md) in eligible modes. T4 and T5 both claim ETW and `AstralForge.Sentinel.T5`. | The measured baseline used read-only discovery. The later interactive action asks for one profile per request. The separate CLI verification controls in #22 confer no desktop authority. |
| T6 #5 `31f1cec` | Task cycles capability and [Windows source inventory](../../crates/profiling/src/windows.rs) in eligible modes. | A reported PMU source does not prove access. Profiling and benchmarks require exclusive admission with an independent watchdog, stop, AC, qualified sensors and quiet conditions. |
| T7 #6, #15 and #18 `04ecb5c` | [Archive](../../native/src/archive.rs) owns the sole new writer, bounded raw retention, rollups and selected-series requests. | Local storage only. The historical Phase 1 store is read-only during normal operation. |
| T8 #13 `d43e53d` | [Machine gate](../../crates/sentinel/src/admission/machine.rs), [nested sensor guard](../../probe/machine_lease.py) from T8 blob `13426ac`, [harness](../../probe/native_check.py), independent qualification and failure procedures. The standalone scripts use the same outer and low-level leases and [known conflict list](../../probe/sensor_owners.py). Their independent launches cannot share a desktop acquisition window. | Exclusion is separate from safety admission. No independent pass inferred. |
| T9 #9 `0c5bf37` | [Explorer](../../ui/explorer/stream.ts) subscribes to committed batches, catalogs, health and loss counters in the existing WebView. | Offline replay and synthetic scale fixtures stay separate from production IPC. |

Scheduled workers now use Sentinel's `tick_records` path. After each successful commit it retains one checked batch and a shared reference to the exact catalog until dispatch returns. Later commits in the same tick can evict an older live cursor without erasing its handoff to Echo. The writer still receives a bounded, nonblocking offer. A full channel, failed append or lost permit can still leave a storage gap. Core and explicit single snapshots keep their immediate single-cursor handoff. The older cursor-only tick API retains its original behavior for compatibility and pressure comparisons.

Open **Signals → Observation** to distinguish delivery stages. Since startup, failed collection cycles count attempts. Full queues, an unavailable writer and rejected appends count unsaved batches separately. Successful later writes do not erase these counts. The footer retains the original combined dropped count for compatibility. It can include a failed cycle before any batch exists.

The scheduler reports skipped periods and dropped readings for the current run. Explorer counts missed live batches from cursor gaps since the subscription began, including an initial gap if older batches have expired. Reconnecting from an empty cursor starts this count again. Timeline also identifies subscription gaps. A missed live batch may still be in Echo. Do not add the counts across stages.

The native `bounded_dispatch` test exercises count and byte eviction, no record fitting, a one-job scheduler and provider failure against an in-memory Echo database. These are constrained synthetic cases. They do not demonstrate physical loss, installed durability or capacity for additional workers.

Only the PnP and Windows battery workers can share a scheduled dispatch. Preserve this ceiling. Before adding another worker, verify that the combined catalogs and batches due together fit the Hub byte and job limits. The [concurrent provider test](../evidence/fusion-t10.md#concurrent-provider-limit) demonstrates loss under synthetic expansion even when scheduler drops remain zero.

## Policy v1

The [policy implementation](../../native/src/observation.rs) rejects unknown versions and intervals outside 1–10 s. All collecting policies include passive PnP if installed. The series column is a registration ceiling. It does not predict delivered throughput. The flush target is seconds from the first buffered record, with earlier flushes on full groups or transitions. Every collecting profile shares the owner's Echo horizon and database cap. Profile changes never shorten prior history.

| Profile | Core seconds | Additional allowed observation | Series | Flush | Separately gated diagnostics |
|---|---:|---|---:|---:|---|
| Dormant | Off | None | 0 | Off | None |
| Passive | 2 | Saver cadence | 1,024 | 10 | None |
| Standard | 1 | None | 2,048 | 5 | None |
| Engineering | 1 | Battery details, display, events, audio | 6,144 | 3 | PresentMon, ETW, profiling |
| Gaming | 1 | Display | 2,048 | 8 | PresentMon |
| Benchmark | 1 | None | 1,024 | 2 | Benchmark |
| Deep Trace | 1 | Events | 4,096 | 2 | ETW |
| Microarchitecture | 1 | None | 2,048 | 3 | Profiling |
| Forensic | 1 | Battery details, display, events | 6,144 | 1 | ETW |
| Custom | 1–10 | Optional battery details and display | 3,072 | 5 | None |

With adaptation enabled, less than 15% measured CPU usage allows slower optional polling. A missing CPU reading provides no idle evidence. A recent drop, 90% or higher physical memory use or unavailable storage admission raises the Core interval floor to 2 s. Echo's sampling policy can extend optional periods for cost, saver mode, missed periods and pressure within declared bounds. A reading can become stale before the next poll. Spectrum can eventually supply workload context. The user retains profile selection. Changing profiles grants no high-frequency, ETW, low-level, profiling or benchmark access. In Engineering, Deep Trace or Forensic, use **Review and run** for a separate one-shot ETW request. Only the attended diagnostic can request its bounded ETW and high-frequency lease after consent.

## Build and reproduce

Follow [Phase 1 prerequisites and private build rules](ignite-the-core.md). Use a trusted fresh output directory. On AERO, estimate remaining writes on C and D separately, including Cargo, package managers, temporary files, WebView, SQLite journals and any captures. Use Windows PowerShell ReserveGuard before each writer and at least every five minutes through a long write. Require more than 32,212,254,720 bytes on each drive after reservations. Unknown bounds stop the operation. The check cannot constrain other apps, previously running processes or cloud jobs.

The [Windows workflow](../../.github/workflows/windows.yml) is the reproducible public build. The following commands assume that dependencies are already available and each step has sufficient admitted space. Run from the repository root with the same absolute Cargo target for the app and all workers. Keep restricted React Bits Pro components, audio, credentials and local captures out of Git.

~~~powershell
npm run check
node build.mjs --native --plain
cargo test --locked --manifest-path native/Cargo.toml
cargo build --locked --manifest-path native/Cargo.toml
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $PWD 'native\target' }
foreach ($crate in 'windows-native','hardware','gpu') {
    cargo build --locked --manifest-path "crates/$crate/Cargo.toml" --bins --target-dir $target
    if ($LASTEXITCODE) { throw 'Worker build failed' }
}
$bin = Join-Path $target 'debug'
foreach ($group in 'display','events','audio') {
    New-Item -ItemType HardLink -Path (Join-Path $bin "astral-windows-$group.exe") -Target (Join-Path $bin 'astral-windows.exe') -ErrorAction Stop
}
python -B -m unittest discover -s probe -p 'test_native*.py'
~~~

Use the same verified worker set and exact filenames beside the executable. Stage updates as a set while stopped. Never substitute a path from a recording or a webview. The hosted-only smoke feature inserts testing hooks. Its ordinary WebView journey follows Windows motion preferences. For the separate timing comparison, a disposable document uses the Phase 1 controlled motion preference and prints whether the preference was emulated. That comparison requires actual spatial rendering in the app. It measures browser callbacks separately from process cost. Use a regular build for the real application. The hosted timing scripts require a disposable GitHub Windows runner.

For historical validation, set `AF_PHASE1_REPLAY` to a trusted private Phase 1 native JSONL file. The ignored test accepts at most 32 records and 2 MiB in one short, chronological run. Run `cargo test --locked --manifest-path native/Cargo.toml --lib recorded_restart -- --ignored --nocapture --test-threads=1`. Keep the test output local. The test uses a new disposable Echo database under the temporary directory. It does not change the input or the installed database.

To check the native writer across processes, follow the same admission and input procedure with a Phase 1 file containing at least two batches. Set both `TEMP` and `TMP` to the same new, empty private scratch directory. Leave `AF_QUEUED_CHILD` and `AF_SMOKE_MEMORY` unset. Use the ordinary Windows build, Node 24 and one outer qualification lease through cleanup. Run `cargo test --locked --manifest-path native/Cargo.toml --lib -- fusion::tests::queued_restart --exact --ignored --nocapture --test-threads=1`. Require success in both processes, a denied write followed by the expected saved count, matching T9 totals and empty scratch. Preserve any failed attempt separately. See the [writer results](../evidence/fusion-t10.md#desktop-writer-across-a-process-boundary).

For the public Sentinel recordings, use `cargo test --locked --manifest-path native/Cargo.toml --lib public_recordings -- --ignored --nocapture`. To exercise a private closed v1 tape, set `AF_TAPE_REPLAY` to a trusted local input (2 MiB and 64 batches maximum, one run across up to four full 16-frame pages). Replace `public_recordings` with `tape_restart`. The tests transfer bounded data over a private pipe to the actual T9 TypeScript projections. Keep raw files outside the checkout or under ignored captures. No worker or sensor is opened by these tests.

Use Node 24 for the TypeScript replay. Run the private cases separately under the outer qualification lease with a fresh admitted temporary directory. Expect a successful exit, an expiry count and the original batch, sample and null counts. The expiry check advances only the replay clock and compares Sentinel with the Explorer age rule. It also verifies that subscriber reset discards the prior run. The [recorded results](../evidence/fusion-t10.md#expiry-and-rediscovery) include the battery snapshot. Use `python -B qualification/restart.py` to check public receipts. To cross-check the private totals, supply all eight original local file paths as arguments in one call to that verifier. It requires the pinned Git objects and checks all eight digests. Verify physical producer shutdown and resume separately with T8.

## Recovery and authority

- A direct desktop owns the T8 global mutex for its lifetime. The qualification controller takes it once before physical preflight. A controller-owned desktop must be a member of its Windows kill-on-close job and open the existing mutex without acquiring it again. Every desktop also requires `Global\AstralForge.Observation.v1` until its workers and writer have stopped. Other instances must exit and reopen after conflicts clear. These are cooperating Windows processes. Check for orphans, unrelated collectors and sensor conflicts independently.
- Missing workers, denied reads, expired leases and changed capabilities appear in Observation. Failed scheduled workers release resources, mark the old view unavailable and back off for at least 30 seconds. A fresh catalog starts a new epoch. Resume after a long scheduling interruption discards counter baselines. Check for sensor and driver changes separately before physical trials.
- The legacy file is `sentinel.sqlite` under the existing application data directory. T10 writes `sentinel.echo.sqlite` alongside it. The regular History view combines supported Phase 1 records with committed Core epochs. Move the slider to inspect older definitions. The chart uses the selected point’s device, source, name and unit. Dashboard history checks device and definition equality and splits epochs. Unsupported or damaged legacy data stays in place. Keep both files and their sidecars private. Exit before an offline backup or rollback. The original Phase 1 build reads only its own store. Before first opening a prior Echo store, preserve a consistent backup of it and its sidecars while stopped. Echo now uses schema 3. Older Echo readers reject an upgraded file. Roll back with a separate pre-upgrade backup. Never lower the version manually or remove journaling files. See [Echo recovery](../design/echo-t7.md#concurrent-reads-and-recovery).
- Defaults are seven raw days and 128 MiB for Echo. The separate legacy file keeps its existing size. Set `ASTRAL_DAYS` (1–365) and `ASTRAL_MIB` (16–4096) before launch. Echo checks its own allocation as well as T0's time-limited storage lease. Its reservation is three times the database cap plus 8 MiB. Missing volume readings, pressure, exhausted capacity or a full queue leave gaps. Inspect dropped and saved counts. A tray-confirmed history deletion covers **both** stores, their sidecars and any isolated quarantine files. It is irreversible. Captures and imported originals are outside this action.
- The physical controller takes the outer lease before its own preflight. It requires ReserveGuard admission for at least 768 MiB on C and 256 MiB on D and preserves stricter runtime checks. A separate low-level lease protects the single First Light reader through shutdown. Refusal before path creation leaves only console evidence. Accept a native comparison only with its exact completion marker after release. A pending file, interruption or missing marker excludes the attempt. For new T4 sequences, verify the whole group and every member digest before import. The hosted in-memory test requires neither NVML nor a physical reference.
- Use [independent T8 qualification](qualification-t10.md) for any physical session. A named gate, an open application, an unidentified thermal zone or a build success cannot authorize collection or a benchmark.
