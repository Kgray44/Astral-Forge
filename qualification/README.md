# Telemetry qualification lab

T8 independently exercises [Sentinel v1](../docs/design/sentinel-v1.md). [Results and blockers](../docs/evidence/qualification-t8.md) · [Acceptance matrix](acceptance.json) · [License review](LICENSES.md). The tools never launch benchmark workloads, elevate, configure hardware, install software, start traces or upload evidence.

See the [cost and admission update](../docs/evidence/qualification-t8-cost.md) for the state-checked [process tree observer and offline comparison](cost_windows.py), source reconciliation and excluded service trials.

## Reproduce from the repository root

Use Python 3.12+, Node 24 for Explorer, Rust MSVC on Windows and already provisioned locked dependencies. The portable checks also run on Linux. On AERO, check free bytes on C and D before writers. This example budgets 2 GiB on C for clean local debug builds including separately staged provider tests with cached dependencies and no D writes. Adjust for placement, reject unknown costs and recheck before each build and at least every five minutes during longer writes. Stop on denial. Keep private inputs in ignored storage.

```powershell
function Confirm-LabSpace {
    & powershell.exe -NoProfile -File "$env:LOCALAPPDATA\AeroStorageWatch\ReserveGuard.ps1" -EstimatedCBytes 2147483648 -EstimatedDBytes 0
    if ($LASTEXITCODE) { throw 'Storage reserve denied' }
}
Confirm-LabSpace
$env:CARGO_NET_OFFLINE = 'true'
$env:CARGO_BUILD_JOBS = '1'
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) 'qualification\target'
python -B -m unittest discover -s qualification
python -B qualification/review.py
python -B qualification/consumers.py
python -B qualification/audit.py
cargo fmt --manifest-path qualification/Cargo.toml --check
Confirm-LabSpace
cargo clippy --manifest-path qualification/Cargo.toml --locked --all-targets -- -D warnings
Confirm-LabSpace
cargo test --manifest-path qualification/Cargo.toml --locked --all-targets -- --test-threads=1
$lab = '.\qualification\target\debug\lab.exe'
& $lab synthetic
& $lab replay crates/sentinel/tests/fixtures/psapi-process-count.json
```

The offline audit compares the declared license of each npm lockfile entry to the [source inventory](licenses.json) alongside its version and integrity value. A declaration change on the same bytes also requires review. See the [distribution holds](LICENSES.md) before packaging.

For Echo schema 3, run the two upstream checks as well. Keep all earlier timeout counts in the evidence.

```powershell
python -B crates/echo/examples/durable/compare.py docs/evidence/echo-retention/default.jsonl
python -B crates/echo/examples/durable/verify.py docs/evidence/echo-retention/traffic.jsonl
```

The consumer check reads the exact Echo and Explorer receipts referenced in `consumers.py`, checks matched inputs, recovery, contention, delivered rates and transfer sizes, and excludes incomplete display journeys. It also recalculates the published Fusion statistics at `ba2b677` from the [18 windows](../docs/evidence/qualification-t8-fusion.json) in [the successful Windows job](https://github.com/Kgray44/Astral-Forge/actions/runs/49392764464/job/152021123692). Preserve each Hosted window, callback, policy, engine and desktop line and the four Directory scaling objects in order. The checker requires those Git objects locally.

Use a trusted full Git checkout containing the [pinned revisions](stack/revisions.json). The combined check extracts the eight crate trees, the Phase 1 readiness bridge, native and npm lockfiles and Explorer’s four recording and directory modules into a new ignored directory. Review revisions and build scripts before compiling. No provider checkout changes. If a referenced Git object is missing, obtain the corresponding branch through the repository workflow after checking its size. CI uses full history. Run the T8 tests against the current checkout and the combined test against its pinned input set. Refresh pins and rerun after integration.

```powershell
Confirm-LabSpace
$stage = python -B qualification/stage.py
if ($LASTEXITCODE) { throw 'No combined source' }
python -B qualification/audit.py $stage
if ($LASTEXITCODE) { throw 'Review dependencies' }
node qualification/fusion.mjs $stage
if ($LASTEXITCODE) { throw 'Fusion replay mismatch' }
node qualification/explorer.mjs $stage
if ($LASTEXITCODE) { throw 'Recording mismatch' }
node --test "$stage/ui/port.test.mjs"
$manifest = Join-Path $stage 'qualification\stack\Cargo.toml'
cargo test --manifest-path $manifest --locked -- --nocapture --test-threads=1
Confirm-LabSpace
cargo build --manifest-path $manifest --locked --example pipeline
if ($LASTEXITCODE) { throw 'Build failed' }
node qualification/pipeline.mjs $stage "$env:CARGO_TARGET_DIR/debug/examples/pipeline.exe" --check
Confirm-LabSpace
cargo test --manifest-path "$stage\crates\echo\Cargo.toml" --locked --lib --test storage -- --test-threads=1
# Optional private evidence on the machine that owns the recordings
python -B qualification/first_light.py $captures
node qualification/explorer.mjs $stage (Join-Path $captures 'lab-1797272672569182200.jsonl') $phase1Jsonl
Confirm-LabSpace
cargo run --locked --manifest-path $manifest --example native -- $phase1Jsonl
```

T10's Stream and historical reader are staged separately from T9 with the pinned Fusion native lockfile. The three SDK tapes drive the actual T10 frontend through synthetic transport, including cursor loss, age adjustment, changed identity and restart. The optional command `node qualification/fusion.mjs $stage $batteryTape` also checks the original digest-pinned T2 pack recording. All checks stay offline.

Set `$captures` to the First Light captures folder and `$phase1Jsonl` to a private native recording. The First Light script checks two pinned SHA-256 digests, order, completeness, valid timing and double replay. The Node check reads the three sanitized Sentinel tapes using the actual Explorer file reader. With both private arguments it also verifies the exact First Light and native hashes and compares recorded observations. Run private checks only against reviewed code. The native Rust example accepts at most 64 native batches and 1 MiB, checks each catalog epoch, compares every stored sample and stamp, and verifies restored Echo pages. No production database is opened. Interrupted source runs remain incomplete even if their retained batches replay correctly.

### Integrated synthetic profiles

The local `--check` path checks correctness once per profile in memory. It discards the timing results. The hosted workflow runs a warmup and three paired comparisons. Each pair covers 20 virtual seconds in both arms, with matching source data, scheduler, bounded active subscription and serialization. Only the candidate also captures committed cursors in the 16-entry, 2 MiB Echo inbox and flushes to a 4 MiB store every eight ticks or five virtual seconds, whichever comes first. The trial alternates arm order and reverses the profile order between repetitions. A 90-second Rust deadline and a 100-second parent timeout bound the child.

Windows uses in-memory SQLite. On hosted Linux the script checks 512 MiB of scratch headroom and creates 28 fresh stores in a new staged subdirectory. It verifies file sizes, journal cleanup and all observations after close and reopen. The maximum persistent database allocation is 112 MiB plus a single active transaction reserve of 20 MiB. No owner database or user-selected output is accepted. Reproduction uses a new stage for each workflow run.

After the diagnostic pair, an additional offline comparison feeds the same 204 ordered batches directly to Echo's append API in two new stores. One arm commits each batch. The second uses up to eight consecutive batches per commit, splitting on provider, generation, run, boot or gap. Alternate which runs first. Verify all 6,404 observations in each arm. No changes to live buffering, latency or durability policy. This adds eight stores to the original twenty. The initial 3e49409 logs predate this separate comparison.

Inspect `T8_PIPELINE` records in the hosted log. Exclude repetition zero. Pair by mode and repetition. Dispatch, flush and 16-batch page query p95 use nearest rank within a trial. Wall time includes dispatch, subscription, serialization, checks and resource sampling, with queueing, flushing and growth reads added in the candidate. Database open, shutdown, readback and Node replay sit outside that interval. Subtract the before values from after for process CPU ticks and transfer or storage counters. RSS samples are snapshots. Handle or descriptor counts after cleanup measure the whole harness. Linux storage writes use /proc/self/io write_bytes. Windows transfer counts include non-disk IO. Node time covers Blob construction and reading into Explorer’s model. There is no screen refresh or presentation measurement. Synthetic times do not predict collector CPU percentage, power, physical latency or long-term retention.

### Provider checks on the staged sources

Use the test selections below with the manifest in the staged crate directory. For example, run `cargo test --locked --manifest-path "$stage\crates\graphics\Cargo.toml" --test replay`. Check storage before each invocation. The Windows memory test launches its own packaged OS reader. No low-level sensor or real ETW session is required.

| Crate | Test selection |
|---|---|
| windows-native | `--test registration --test replay` |
| hardware | `--lib` |
| gpu | `--lib replay_sanitized_radeon_with_shared_sdk_and_expire` and `--lib private_columns_excluded_and_ambiguous_reports_rejected` separately |
| graphics | `--test replay --test attribution` |
| etw | `--lib sanitized_windows_recording_replays_on_the_t0_port` |
| profiling | `--test replay --test imports` |
| echo | `--test analysis --test host` |

Independently run `& $lab replay "$stage\crates\gpu\src\radeon.json"` and `& $lab replay "$stage\crates\etw\fixtures\memory-info.json"`. Compare quality counts and gap flags against the receipt. Never pass a vendor dump directly to this command.

## Catalog size and subscriptions

The [T10 qualification procedure](../docs/operations/qualification-t10.md) covers physical admission, shutdown and comparison. [acceptance.json](acceptance.json) governs workstream disposition. The [provider registry](registry.json) holds independent device and capability gates. Run `python -B qualification/review.py` to validate both. Check proposed changes against PR state, base and merge history with `gh pr list --limit 100 --state all --json number,state,isDraft,headRefOid,baseRefName,mergeCommit,mergeable`. Verify each pinned evidence path with `git cat-file -e <revision>:<path>` and each merge with `git merge-base --is-ancestor <merge> <recorded-target-tip>`. For a stacked change, check the actual base branch and record whether it reached main. Review scope manually on head changes. The T8 row pins the tested code before its evidence update.

Hosted [qualification CI](../.github/workflows/qualification-t8.yml) builds the release discovery example with the locked stage and Node 24. Locally the equivalent correctness command after a separately budgeted build is `node --max-old-space-size=512 qualification/discovery.mjs $stage $discovery --check` with `$discovery` pointing to the release example. This uses 128 descriptors only. Leave the five-tier run to hosted CI. Extract the 15 T8_DISCOVERY JSON objects per successful job, preserving platform, revision and job URL. Never include interrupted jobs or compare across unlike builds.

Each repetition starts a fresh Rust child for each tier, in ascending, descending, then ascending order. Catalogs use one provider per 8,192 descriptors or remaining fraction. Each catalog and each subscription page travels in its own bounded v1 envelope. The Node reader acknowledges receipt before parsing and finishes processing before the next frame. IPC time includes pipe delivery, Node line handling, scheduling and the receipt acknowledgment. Encoding, subsequent JSON decode and model operations have their own timers. The 100 s internal deadline, 110 s parent timeout, frame checks and Node heap limit bound each tier. The test measures a process pipe and frontend code in Node. Native WebView IPC, worker messaging and display timing remain separate gates.

Run 16, 64 and 256 subscriptions at every hosted tier. Rotate the starting width across three repetitions. Extract the 30 additional `T8_ACTIVE` rows separately from the 15 original 64-ID trials. Half the IDs request 1 Hz and half 2 Hz. Require each ID to deliver exactly [0, 1] s or [0, 0.5, 1, 1.5] s on the virtual clock, respectively. Subscribe after each tick. A second reader waits until the end. Record its retained batches, observations, oldest and newest timestamps, charged bytes and losses separately from the complete Echo readback. Exercise both the whole-catalog recording model and T9's incremental directory. Check index count, first and last page, filtered search and exact descriptor selection. Feed only matching samples to the selected one-series view. This last projection is a lab operation without a live T10 endpoint.

The eight `T8_PRESSURE` rows are separate deterministic fault checks before Echo, the pipe or UI. Use 64 IDs, four ticks and [Fusion's limits at ef785aa](https://github.com/Kgray44/Astral-Forge/blob/ef785aa/native/src/fusion.rs) at each tier. Recheck those limits when repinning. Simulate simultaneous arrivals through the real Sentinel Runtime with eight scheduled jobs, 96 retained batches, a 12 MiB byte cap and 16 batches per page. There is no desktop, adaptive policy or native worker here. At 100,000 repeat with only the jobs limit raised to 32, only the byte cap raised to 64 MiB and both raised. All four cases retain the same batch cap.

Check every committed cursor immediately on return from each tick and compare it with a subscriber that drained the previous tick. Account for each due observation exactly once as a scheduler drop, a sample in an already evicted batch or a current read. Compare the returned batch with each surviving cursor. Continue accounting after a missing cursor to quantify exposure. The older desktop lookup could stop at the first missing cursor. Keep losses of the delayed subscriber separate. Passing this check proves correct accounting, even for a configuration that loses data. Any loss blocks a lossless claim for that shape.

For each pressure row the lab also logs `T8_COMMITTED` using the same dispatch at 0, 0.5, 1 and 1.5 virtual seconds. The two subscription periods are 1 s and 0.5 s. Sentinel `tick_records` returns checked batches alongside their catalog and cursor. Check provider, generation, time, IDs, quality, age and first gap. Group the captured records by provider and compare every field after a raw append and query in a separate 32 MiB in-memory Echo store. Require captured samples plus scheduler drops to equal 192, and all committed batches to return. Count IDs with every scheduled reading separately from IDs with any reading. This check does not widen the live ring, repeat acquisition, exercise the native inbox or prove disk persistence.

For T2, `node --max-old-space-size=256 qualification/sm2.mjs $stage $sm2Tape $repeatTape` accepts only the digest-pinned, closed six-poll SM2 tapes from 20:49 and 20:54 UTC in that order. Omit the second path for the initial session only. Compare the original T0 tape separately with `& $lab replay $sm2Tape`. The offline check joins the actual hardware group, instance, reading and statistic, verifies poll timing and provenance, compares all fields in Explorer and Fusion and exercises stale masking. No shared memory or sensor is opened. Isolate constant or ambiguous channels. A changing publisher timestamp cannot certify individual row freshness.

For T4, `node qualification/partial_frames.mjs $stage $graphicsFolder` checks five digest-pinned incomplete capture subdirectories in the private graphics folder. It verifies the task and recording identity, generic importer incomplete status and each field through Sentinel.batch. Append `--functional` to require both completed manifests, the independent D3D9 reports and the existing `explorer.json` tape in each completed directory. It compares the ordered QPC intervals and replays each tape through the generic reader. Never infer completion from a raw stream alone.

For T3, pass the closed private JSONL files in order to `python -B qualification/gpu_windows.py @files`. The checker is specific to the December 14 AERO inventory and T3 controller at `22adce5`. Limit one invocation to one monotonic clock and build, up to 30 receipts of 64 KiB each. Verify the console digests against the originals. Check T0 operations, volume headroom, First Light outcomes, states, quality counts, sequence, no cross-window overlap and explicit endings. It cannot certify unsampled time, independent power or a sleeping GPU. Missing or interrupted ends remain excluded. Do not pool unrelated retries.

## Hosted Windows cost log

For [T10's hosted controller at 8aa7938](https://github.com/Kgray44/Astral-Forge/blob/8aa7938/probe/hosted_cost.py), verify the job URL, revision, successful exit and cleanup first. Run `python -B qualification/hosted_windows.py <log-file>` on one complete UTF-8 comparison step or single-job log up to 8 MiB. Keep the file private. The offline reader checks event order and counters. It cannot authenticate the runner or observe the DOM.

Expect 18 windows, each with 18 work units over a nominal six seconds. Each minimized arm (3, 5, 7) needs its own prior suspension acknowledgment. A visible arm needs a positive callback rate and interval. Check the reported policy before comparing runs. The output includes the input SHA-256, acknowledgment delays in seconds, normalized process-tree CPU percent and endpoint RSS MiB as mean and sample SD over three windows per mode. Keep missing CPU deltas, failed or partial jobs, duplicates and receipts predating the handshake as exclusions. Never use the hosted controller on the physical laptop.

The [hosted receipt](../docs/evidence/qualification-t8-hosted-windows.txt) contains the 30 timestamped cost events from Windows job 152246824266, in order, with LF endings. Recompute it with `python -B qualification/hosted_windows.py docs/evidence/qualification-t8-hosted-windows.txt`.

The [merged desktop receipt](../docs/evidence/qualification-t8-windows-0546283.txt) retains the 30 public cost events from job 153223235644 with LF endings. Run `python -B qualification/hosted_windows.py docs/evidence/qualification-t8-windows-0546283.txt`. The reader hashes the input bytes. For a checkout with CRLF endings, compare the LF-normalized digest as in `test_merged_desktop`. The `within_rotation` results subtract the Spatial observation in each rotation from the Flat or Minimized observation in that same rotation. CPU uses percentage points, RSS uses MiB, and `compile_ms` uses each window's median time to execute one reference compile unit. Report all three differences, their mean and sample standard deviation. Baseline, collector and closed windows fall outside this rotation.

## Offline Fusion restart

Run `python -B qualification/restart.py` to check the three public inputs at 232e516 and the [recorded totals](../docs/evidence/qualification-t8-restart.json). Supply the eight original private paths as positional arguments to independently recompute all input counts. Order is immaterial. Use the three native JSONL streams, battery tape, two SM2 tapes and two exported PresentMon tapes. Only the exact bounded inputs in the receipt are accepted. A successful recount alone says nothing about whether the desktop or database passed.

For the actual restart test, follow [T10's private replay procedure](https://github.com/Kgray44/Astral-Forge/blob/52f128b/docs/operations/fusion-t10.md) on a trusted checkout of 232e516 with Node 24.18.0. Keep the build and test windows separate. Use the ordinary locked Windows library test target without smoke features. Verify the executable and source revisions before running. Under the shared outer lease, check both storage estimates and set TMP and TEMP to a new, empty, separately admitted scratch directory. Use the existing controller job and bound every test process. T8 used 12 s per invocation and checked cleanup before the next input.

1. Run the default library tests sequentially. Verify 30 passes with the three explicit replay cases ignored. Then use `--exact fusion::tests::public_recordings --ignored --nocapture --test-threads=1` on that same test executable.
2. Set only `AF_PHASE1_REPLAY` for each native file and run the exact `fusion::tests::recorded_restart` test with the same flags. Set only `AF_TAPE_REPLAY` for each closed tape and use `fusion::tests::tape_restart`. Require exactly one test to pass per invocation. Do not open an installed store.
3. Compare reopened counts, nulls, final cache size and newly hidden values per input. Expiry advances the recorded clock past the longest horizon. A sparse batch can leave prior IDs in the cache. Clear on a gap and exclude values already stale at the final stamp. Check the original hashes again. Preserve failures and their scratch files. Never count a reopened interruption as a completed source trial.

## Shared machine admission

For a closed Phase 1 692f780 or T10 7cbce2f walkthrough folder run `python -B qualification/journey.py $folder`. The offline reader checks the cumulative counts at each saved checkpoint and whether the recorded longest quiet streak is possible, including across checkpoint boundaries. It rejects inconsistent markers, skipped summaries and a fourth consecutive ready check before the end of the log. The last checkpoint may precede an interruption by up to 29 checks. Do not add the counts across rows. The reader emits only aggregate reasons, the admission log digest and publication status. Match these to the original controller and separate cleanup receipt. Publication by itself cannot establish physical admission, verified cleanup, sample equality or benchmark eligibility.

Run `python -B -m unittest discover -s qualification -p test_publication.py -v` from the repository root with the [pinned Fusion revision](stack/revisions.json) available in Git. This runs the comparison entry point and its replay reader together in a temporary directory. A fixture supplies a numerical match even when the attempt fails. The test substitutes the sensor, workload, admission and inventory, checks the reader before either release returns and again after publication, and leaves the real machine slot alone. It verifies the publication order only. Run the separate Windows process tests to check mutual exclusion.

For the five standalone First Light scripts, the caller still has to establish a quiet window, verify storage estimates and satisfy the applicable admission policy before starting. Each command owns both mutexes through sensor cleanup. The lab and cost scripts allocate private `lab-*.jsonl` and `cost-*.jsonl` receipts exclusively under the outer mutex, even when wall time repeats. Reject an interruption marker, an incomplete series or a missing cleanup check. The standalone checks are independent of the T10 controller, which owns its own sensor lifetime. Keep the bare adapter available to those supervised callers only.

Run `python -B -m unittest discover -s qualification -p test_first_light.py` for injected controller cases. With the approved Windows dependencies available, run `python -B -m unittest discover -s probe` separately. For the T10 integration cross-check, put this branch's probe directory before the pinned T10 probe directory on the Python import path, then run `python -B -m unittest test_native_admission test_native_cost test_native_pairs`. Confirm the selected lab, observer, lease and sensor modules came from this checkout. These tests require no real trace, sensor session or elevation.

Keep short local builds outside physical slots. If an approved local build could overlap a qualification controller, use the existing outer guard from before ReserveGuard through final process exit. A point-in-time absence check races another process. Keep the same thread in charge and wait for cleanup before a fresh physical preflight. Within an admitted controller use `with low_level_lease():` around the full lifetime of a direct sensor engine that lacks its own low-level guard. Do not wrap a worker that already owns the same resource. Recheck external engines independently.

The Windows interop step also builds only the T3 admission helper and T4 graphics executable for separate stdin checks. It uses invented conditions on both volumes. It exercises power, quiet, sensor ownership and approval withdrawal, candidate conflict, EOF, malformed input and pressure after admission. The T4 executable receives only `functional-budget`. It never requests a graphics surface or a trace. Keep both builds in hosted CI unless explicitly budgeted.

Use the [controller rules](../docs/operations/qualification-t10.md#exclusive-admission-and-shutdown). In this branch the guarded entry points include First Light lab and cost, T0 and T6 observation examples, T5 capture and idle, T6 observe and T8 os-check and stability. Python and Rust share the same Windows object. On a trusted Windows stage, `python -B qualification/interop.py $stage` builds the locked Sentinel unit-test executable and exercises a disposable cross-language test name without touching the physical slot. A raw runtime, old binary, unrelated sensor tool or existing host can still bypass cooperative exclusion. Multi-process comparisons require one owning controller for the entire series. Existing stand-alone CLIs that reacquire per invocation cannot be nested or treated as an uninterrupted sequence. Keep these comparisons on hold until the full path is supervised.

## Measurement accuracy

For the closed 21:59 AERO restart diagnostic, run `python -B qualification/sm2_lifecycle.py $privateJsonl`. It checks the pinned digest, original selected ID, two producer identities, one worker, gaps, null on loss, generation changes, increasing clocks and cleanup. It prints aggregate counts and timing ranges, with publisher steps grouped by generation. The cross-generation gap is separate. `good_age_us` describes the shared SM2 tick estimate. `first_light_collection_elapsed_us` and `per_field_age_us` are null because this log measures neither. This reduced log lacks complete catalogs. Do not feed it to the full-tape reader or use a Good quality flag as thermal approval.

1. Confirm one physical entity using common anchors, boot and run. Review raw IDs, original units, conversion, taxonomy, quantity, location, class, upstream update frequency, clock synchronization and averaging semantics. Require independent acquisition paths. Shared underlying sensors cannot establish absolute accuracy. Never compare overlapping power domains or substitute an ACPI zone for CPU die. Avoid conflicting engines. Use pre-existing recordings for conflicts.
2. Predeclare minimum useful agreement, acceptable error, coverage, clock skew and measurement uncertainty. Establish them from device specifications and baseline noise. Keep original catalogs and unmodified tapes privately with hashes. Obtain paired point observations or exactly matched integration windows. If acquisition rates differ, pair at most once per observation. Where averaging is necessary, reconstruct complete aligned windows from raw events first. No extrapolation or interpolation across gaps.
3. `& $lab compare $leftTape $leftId $rightTape $rightId $maxSkewUs $leftStep $rightStep` compares validated T0 tapes. Supply full reporting resolutions in canonical units, zero only for documented exact representation. Gauges only. Excludes invalid, stale and discontinuous observations and mismatched interval widths. Uses monotonic stamp minus age, the shorter eligible series as the reference, nearest unused point in increasing order, earlier tie first. Skew cannot exceed half the shorter freshness horizon. Different provider and source strings alone cannot prove independence.
4. Inspect coverage, signed bias, nearest-rank p95 absolute difference, maximum, observed skew and counts exceeding the conservative sum of both absolute uncertainties and half-steps. A missing bound stays unknown. Account separately for drift during skew. Poor coverage, unstable identity, model estimates, unknown uncertainty or unverified semantics are inconclusive. No automatic promotion. `& $lab os-check` is a separate, optional Windows read-only five-window OS check. It brackets PSAPI with Toolhelp, replays in memory, and emits differences only.

## Overhead and stability

The Windows stability wrapper loads [the shared owner list](../probe/sensor_owners.py) before launch. It checks the inventory before, during and after the synthetic worker. The worker owns the actual global lease. On an overlap, inventory failure or deadline the wrapper reaps only its own child. Keep stderr and exit status alongside stdout, including failures with no rows. Never count a report from an unsuccessful invocation. The wrapper requires one row per measured pass and profile. A sampled inventory can miss brief or unknown competitors, so still require external coordination.

Run `powershell.exe -NoProfile -File qualification/test_stability.ps1` for a hardware-free guard check with an injected inventory and worker. This test never launches the measurement command.

`synthetic` uses SDK providers, two polling rates and ten virtual seconds per density. The fast stream has 2, 8, 16, 24 or 32 gauges. A second stream has one gauge every five seconds. These profiles exercise queues and consumers. They do not configure production operating modes. `powershell.exe -NoProfile -File qualification/stability.ps1` screens the lab process in a quiet window. One warmup per profile, then three alternating-order passes, 75 ms rests, bounded work and a 25 s internal deadline. Reject incomplete windows. Endpoint RSS includes allocator caching, CPU time has coarse resolution and process I/O includes non-disk transfers. No long soak conclusion.

For an admitted physical trial, keep a private manifest with revision, package versions, hardware and driver inventory, OS, power, display, thermal identity, cooling, workload and work count, mode allowlist, actual periods, queue and storage caps, warmup, duration, randomization, watchdog, aborts, hashes and reviewer. Require a separate shared machine lease, quiet machine, owner start, visible stop, independent watchdog, validated fresh sensors and OEM margins, stable AC, no hardware faults and approved bounded costs. Check both drive reserves throughout. Confirm one owner per sensor and trace domain. Abort on return, alarm, stale inputs, power loss, contention or pressure. Stop only owned workers, verify traces against pre-run inventory and check handle, storage and process recovery. Never force power loss, fill a real volume or kill unrelated work.

Alternate matched unobserved and observed windows for passive, standard, engineering, benchmark and diagnostic separately. Stratify idle, foreground interaction, game-like presentation and development workloads. Separate collector, visible UI, hidden UI and trace costs. Use at least three complete pairs, extend noisy runs only within admission. Compare early and late rolling windows after warmup. Require bounded queue, zero unexplained loss, no orphan or abandoned session, no sustained handle or memory drift, storage below quota, and no attributable idle GPU activation. Retest after suspend, reconnect and restart. Initial targets are collector average CPU below 1% and RAM below 100 MB, passive CPU below 0.5%, delivery below 250 ms and hidden decorative draws zero. Set workload-specific tolerances before collection. Treat ambiguous differences as inconclusive.

`python -B qualification/review.py $pairsFile` reads up to 1 MiB of private JSON. Use an array of 3–30 objects with unique `id` and `baseline` / `candidate` arms. In each arm require `complete`, `admitted`, `isolated` and `cleanup_verified` explicitly true based on the original controller and monitoring receipts and matched `mode`, `environment`, `workload`, `duration_us`, `logical_cpus`, `ui` and `config` identifiers. Include every [field](review.py) or explicit null for unavailable. Normalize process-tree CPU over elapsed time and logical processors. Record working set, handles, file writes and allocated disk growth separately. Count GPU wake transitions without querying a sleeping GPU. Use independently validated energy deltas. Record per-window p95 acquisition-to-consumer delay, presentation intervals, DB append and query latency from raw observations, hidden draws, dropped events, queue high water and net growth, and total database bytes including sidecars. Report paired candidate-minus-baseline mean and sample deviation only for complete metrics. Retain raw distributions. Never pool percentile summaries into an overall percentile.

Each arm must include its own `receipt_sha256` (lowercase hex), a common `session` identifying one controller lease and monotonic clock, and `window_us` with four integer offsets in order. Record the start of preflight, measurement start, measurement end and cleanup completion. List pairs in chronological order. Either arm can run first. On each pair include `busy_us`, the list of [start, end) intervals for competing work on that clock, including late reports. Use an empty list only for a monitored quiet window. Uncertain coverage invalidates isolation. For example, `[0,10000000,30000000,32000000]` covers a 20-second measurement and two seconds of cleanup.

Review each original receipt against its digest privately. The checker detects repeated digests, time overlap, shortened windows, mixed sessions and reported interference from first preflight through the second cleanup in each pair. It cannot discover omitted activity or authenticate an asserted hash. Preserve interrupted, pre-timing and contaminated receipts separately. The entire submitted comparison is rejected on any invalid pair. Supply only a complete admitted set to calculate deltas. Never reconstruct missing times or pair unrelated hosted observations.

## Acceptance

Each record inherits the common gates in `registry.json` plus its own criterion. Null versions and empty supported lists indicate unknown or untested coverage. A published implementation can have only lifecycle evidence. A provider with a recorded pass can have open physical gates. Add separate rows for distinct configurations. Link dated evidence and reasons for exclusions. The validator rejects missing gates, unsupported promotion and missing files. It does not independently approve the meaning of a receipt. Keep roadmap lifecycle distinct from evidence level. No release qualification without all relevant evidence, integration review and owner acceptance.

## Independent AC cost sessions

For a predeclared comparison with one pair per lease see the [receipt format and battery audit](../docs/evidence/qualification-t8-sessions.md). The offline reducer accepts three separate sessions with fresh approvals and state checks. The single-session checks remain unchanged. Neither format launches a trial or grants clearance.
