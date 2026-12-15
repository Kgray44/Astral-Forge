# Universal Telemetry Fusion · engineering evidence

**IN_PROGRESS** · 14 December 2026 · [Draft #16](https://github.com/Kgray44/Astral-Forge/pull/16) · [Follow-up #21](https://github.com/Kgray44/Astral-Forge/pull/21) · [Inputs, policies and reproduction](../operations/fusion-t10.md) · [Independent acceptance procedure](../operations/qualification-t10.md)

The integrated target is the existing Windows desktop. Independent T8 physical acceptance, licensing review and owner visual acceptance remain open. This report distinguishes retained recordings, injected failures, measurements on disposable hosted Windows and the physical AERO.

## Decisions and boundaries

- The app acquires exclusion before starting the sampler and writer. One T0 Runtime admits the original Windows Core, optional workers and storage. Core enters through the existing v1 decoder and the same checked publication path used for host-owned data. Its original projection reaches the cinematic scene only after Hub commit. The production engine never reads a synthetic catalog. The separate directory scale test uses the smoke feature.
- A device tree joins equal typed anchors. A display name, a reused PID, a sensor label and a local ID alone do not establish identity. Phase 1 retains conservative run-scoped identities. Provider, source, definition, generation, quality and observation clock remain attached to a reading. In particular, two private sensor runs reused IDs and generation with different descriptors. Dashboard history compares the boot, run, anchor, provider version and full metric definition and breaks at epochs. The older History view uses only the fields the old format retained. Its chart and statistics follow the selected device, source, name and unit. The scrubber retains every original point.
- T0 owns sampling. T9 takes bounded subscriptions of up to 16 frames and reads projections. An explicit T1 action can request one group. Opening a chart cannot open a worker. The Directory and the live timeline do not create another writer.
- Echo owns new writes. A 16-entry queue isolates the writer. The host drains pending records before retiring a run and revoking its storage permit. If permission is lost or storage is exhausted, it reports gaps. Series projections use raw UTC receipt windows up to 300 seconds, 512 frames, 16 MiB decoded and 64 epochs. Truncation is explicit. The History view can still read legacy plain and compressed chunks. Migration uses side-by-side storage without overwriting, bulk importing or purging the owner's database.

## Compatibility and failure evidence

On Windows x64 with Rust 1.99.1, Node 24.18.0 and Python 3.12.10, the native library at `61ec4d1` passed 27 regular tests serially. The three opt-in replay tests ran separately. At `90ae940`, the 27 native library tests and all the recordings below passed again with the extended, paginated test. The earlier focused Python native suite passed 14 checks. The four focused UI contract checks passed at `66bc5c8`. See [native tests](../../native/src/fusion/tests.rs), [writer and legacy tests](../../native/src/runtime/tests.rs) and [T9 replay assertions](../../probe/fusion_replay.mjs).

| Closed input | Batches | Samples | Null readings | Storage |
|---|---:|---:|---:|---|
| Phase 1 A | 6 | 324 | 49 | Reopened, 65,536 bytes |
| Phase 1 B | 2 | 108 | 33 | Reopened, 57,344 bytes |
| Phase 1 C | 12 | 648 | 73 | Reopened, 69,632 bytes |
| T2 SM2 A | 6 | 3,141 | 0 | Reopened |
| T2 SM2 B | 6 | 3,141 | 0 | Reopened |
| T4 PresentMon A | 53 | 1,537 | 213 | Reopened |
| T4 PresentMon B | 55 | 1,595 | 221 | Reopened |
| **Private total** | **140** | **10,494** | **589** | **Seven separate scratch databases** |
| Public T0 PSAPI | 5 | 5 | 0 | Memory |
| Public T3 Radeon | 2 | 6 | 2 | Memory |
| Public T5 memory information | 4 | 4 | 0 | Memory |

The byte counts in the table precede Echo schema 3. The three original native recordings each crossed two catalog epochs. Their recorded clocks were replayed independently of live storage admission. The replay budget accommodates sub-second startup jitter. Each private file used a fresh 16 MiB, seven-day Echo store on admitted scratch space. The test reopened the store and compared selected series with the original batches. The SM2 and PresentMon inputs used T0's tape decoder and replay Hub. For each closed PresentMon capture, the source digest matched its manifest, the console exited successfully, trace release was recorded, and the exported catalog and every batch matched the event stream before replay. Each capture crossed four subscription pages, preserving the catalog generation between pages. Echo appended up to 16 batches per transaction and returned the complete original sequence after reopen. These are offline checks of T4 functional captures. They cannot validate a live T10 trace or presentation performance. The test pipe ran the real T9 subscription and history models with recorded data, checking sequence, quality, time, raw sample and missing values. No new physical reading, timing result or visual acceptance follows from that test. Originals and private logs stay local. The public inputs are named in `public_recordings`.

| Failure | Verified scope |
|---|---|
| Panic, disconnect, timeout, denial | Injected provider faults kept the Core reservation. A later registration recovered with an explicit gap. See the extended rediscovery check below. Missing executable and failed machine exclusion have separate tests. |
| Sensor and device changes | Nulls, replacement epochs, loss of sensor access and invalidation after a scheduling discontinuity have isolated tests. Actual driver reset, physical unplug, SM2 expiration and OS sleep/resume remain open on this desktop. |
| Backpressure | A filled channel rejects one sample, counts the gap and accepts a later sample. Writer disconnect is distinct. Whole and partial groups account for all rejected records under storage denial. |
| Restart | A schema 1 test file remained byte-identical. Phase 1 compatibility, interrupted transaction, corrupt chunk and restart cases run alongside the real recording checks. No installed store was modified. |

## Hosted Windows comparison

[Windows job at `61ec4d1`](https://github.com/Kgray44/Astral-Forge/actions/runs/49392764464/job/152021123692) · public assets, debug builds, Standard policy, smoke-only receipt titles, GitHub Windows runner, three scheduled six-second windows per mode. The collector and desktop ingested real Windows observations into bounded in-memory Echo. This excludes physical database I/O. The ordinary desktop still enforces disk admission. Baseline means no target process.

The [driver](../../probe/hosted_cost.py) waited one second before each window, rotated the three open-window states and closed the window before the last group. Each window performed the same 18 small Python compilation and execution units. Normalized CPU sums process and descendant CPU time divided by wall time and logical processor count. RSS sums endpoint working sets and can count shared pages more than once. Windows with different process membership at the endpoints are excluded. Figures show the mean and sample standard deviation across valid windows. Compile time uses the median of the 18 units per window. The active rate excludes wait time.

| State | Valid | CPU % | RSS MiB | Median compile ms | Units / active s |
|---|---:|---:|---:|---:|---:|
| baseline | 3 / 3 | 0.000 ± 0.000 | 0.00 ± 0.00 | 1.328 ± 0.015 | 755.9 ± 15.0 |
| collector | 3 / 3 | 0.022 ± 0.038 | 20.22 ± 0.26 | 1.376 ± 0.006 | 730.8 ± 13.1 |
| static | 3 / 3 | 0.629 ± 0.135 | 404.11 ± 12.27 | 1.304 ± 0.078 | 761.3 ± 48.0 |
| flat | 3 / 3 | 0.586 ± 0.113 | 398.57 ± 5.98 | 1.382 ± 0.019 | 723.5 ± 9.2 |
| minimized | 3 / 3 | 0.629 ± 0.321 | 409.69 ± 2.41 | 1.296 ± 0.087 | 755.2 ± 56.0 |
| closed | 3 / 3 | 0.065 ± 0.065 | 46.67 ± 1.00 | 1.325 ± 0.039 | 748.1 ± 5.9 |

All 20 checks passed at this revision. The render policy was static in the Spatial layout. The WebView recorded 64.0 callbacks per second and a 15.7 ms p95 interval for all six visible windows. These are callbacks in a static or flat view. They do not establish animation cost, presented frame rate or panel smoothness. The collector reported 27 saved and 0 dropped. The desktop reported 85 saved, 0 dropped and 0 faults before window close. The measurements are short and ordered. They cannot establish a throughput effect or long-run stability.

Minimizing kept the WebView resident. Closing it to the tray reduced mean tree RSS from 409.69 MiB minimized to 46.67 MiB closed. The [separate native journey](../../probe/native_ci.py) measured three two-second windows per state. Background before first open used 0.065 ± 0.112% normalized CPU and 26.86 ± 1.19 MiB. Visible Explorer used 0.260 ± 0.113% and 422.20 ± 4.56 MiB. Minimized used 0.130 ± 0.113% and 443.29 ± 3.74 MiB. Do not pool those windows with the comparison above.

The WebView checked the Windows available-memory gauge from `GlobalMemoryStatusEx` through the production Sentinel subscription and Echo series IPC. The generation, run, sequence, UTC, monotonic time, quality and value matched. It exercised the Dashboard history, provider state, startup, focus, visibility, stale transport, reconnect, minimize, tray pause, resume, close, second instance and continued sampling on reopen. This is a real Windows virtual-machine path with volatile Echo. A separate synthetic directory test loaded 100,000 descriptors in 1,615 ms and mounted 13 rows. Its eight delivered updates measure the selected test subscription only.

### Controlled motion and explicit profile changes

The [follow-up at `ba2b677`](https://github.com/Kgray44/Astral-Forge/actions/runs/49394533109/job/152027430381) passed all 20 checks. Its normal Windows journey switched to Dormant and verified an empty native directory. Engineering delivered an actual Windows display snapshot. The WebView matched its selected Directory sample and its history after switching to Standard. The collector continued through tray close and reopen. The ordinary journey used Windows preferences. The separate cost WebView emulated the Phase 1 no-preference setting in that disposable document and confirmed spatial rendering was enabled. The table uses the same short-window protocol as above.

| State | Valid | CPU % | RSS MiB | Median compile ms | Units / active s |
|---|---:|---:|---:|---:|---:|
| baseline | 3 / 3 | 0.000 ± 0.000 | 0.00 ± 0.00 | 2.117 ± 0.054 | 466.9 ± 14.0 |
| collector | 3 / 3 | 0.152 ± 0.075 | 20.18 ± 0.18 | 2.086 ± 0.056 | 474.8 ± 13.2 |
| spatial | 3 / 3 | 0.304 ± 0.164 | 457.32 ± 13.26 | 2.067 ± 0.069 | 438.1 ± 23.8 |
| flat | 3 / 3 | 0.607 ± 0.038 | 452.75 ± 19.33 | 2.196 ± 0.046 | 399.7 ± 86.9 |
| minimized | 3 / 3 | 1.236 ± 0.172 | 445.66 ± 6.00 | 2.112 ± 0.017 | 455.4 ± 18.4 |
| closed | 3 / 3 | 0.108 ± 0.099 | 46.40 ± 0.20 | 2.155 ± 0.105 | 435.3 ± 17.3 |

The engine saved 27 with zero drops. The desktop reported 85 saved, zero drops and zero faults before close. All six visible windows reported 64.0 callbacks per second and 15.7 ms p95. Minimized CPU exceeded visible CPU in this run even with the canvas suspended. The variation between jobs and the different baseline work rates preclude direct comparisons across runners. Investigate that cost in matched physical trials before accepting a background budget. The visible Explorer in the separate two-second observations used 0.781 ± 0.852% CPU and 426.14 ± 3.67 MiB RSS.

### Staged desktop and controller

An ordinary x64 MSVC debug build with the public frontend and default features was staged privately at `c1f5f8a`. All seven staged executable names matched the compiled files by SHA-256, including the three fixed Windows worker links. The manifest records the exact inputs. The deployed executable was not started on AERO. The initial packaging shell lacked its file-hashing command. An offline verifier checked the PE machine type, excluded smoke markers and compared every file with its build output.

Use `1627774` or a reviewed successor for the Python controller with that frozen desktop. This follow-up changes only the harness and documentation. It acquires the T8 outer lease before preflight and protects one First Light reference reader with the T8 low-level lease through shutdown. The controller enrolls comparison children in its job before resuming them. It checks a committed memory reading in the actual Explorer journey. Eighteen local Python tests passed with private lock names and no sensor access. They covered contention, denial before writing, startup failure, nested shutdown, stale input, interrupted child cleanup and redirected receipts. Physical execution remains denied at the required controller reserve.

### Integrated candidate 42c1e2d

The new stage includes main [#18](https://github.com/Kgray44/Astral-Forge/pull/18) and the [separate attended T5 diagnostic](etw-uac-t5.md). The staged desktop, comparison helper, passive GPU and battery workers and three fixed Windows worker names all matched the compiled x64 files. The SHA-256 manifest also covers the lockfiles, compiled public frontend and physical controller inputs. This is a private development package. The Tauri host remains unelevated. No UAC or live trace was requested.

All 30 native library tests, 36 frontend tests and 18 controller tests passed on the combined code. All ten closed inputs above passed again, with the same counts and missing values. The three Phase 1 scratch databases under schema 3 measured 77,824, 69,632 and 81,920 bytes respectively. The new native code still serializes history through the writer. The independent reader results in [Echo retention](echo-retention.md) do not establish the app queue's latency. Use the new package and its own controller for any future comparison. Keep older measurement receipts tied to the stated revisions.

[The Windows job at 5247828](https://github.com/Kgray44/Astral-Forge/actions/runs/49399260948/job/152044293363) stopped in controller tests before the WebView comparison. Consecutive interrupted attempts received the same clock value, causing the second directory creation to fail. A frozen-clock test reproduced Windows error 183 locally. The controller now creates a unique private directory atomically after outer exclusion and storage admission. Preserve the original binary manifest and use the accompanying updated controller receipt. No application binary changed in this correction.

### Controller correction and hosted comparison

All 21 checks passed at `bb62571`. [The Windows job](https://github.com/Kgray44/Astral-Forge/actions/runs/49400667333/job/152049270416) passed 30 native library tests, 36 frontend tests, 35 Python tests and the separate public replay. The real display snapshot, memory equality check, ETW denial, policy changes and tray continuity passed. No consent dialog or trace ran. The collector reported 27 saved with zero drops. The desktop had 85 saved, zero dropped and zero faults at the open-window checkpoint.

Public debug build with smoke hooks and bounded memory Echo. The disposable timing WebView emulated a no-reduction preference. The ordinary journey used Windows preferences. Each mode used three six-second windows with matching process membership. Mean ± sample standard deviation. CPU sums the process tree and normalizes by logical processors. RSS sums the endpoint working sets. The baseline has no target process. The last two columns describe the fixed host compilation work.

| Mode | Valid | CPU % | RSS MiB | Median compile ms | Units / active s |
|---|---:|---:|---:|---:|---:|
| baseline | 3 / 3 | 0.000 ± 0.000 | 0.00 ± 0.00 | 1.689 ± 0.019 | 547.6 ± 30.8 |
| collector | 3 / 3 | 0.087 ± 0.038 | 20.39 ± 0.22 | 1.705 ± 0.012 | 566.4 ± 29.1 |
| spatial | 3 / 3 | 0.477 ± 0.135 | 455.37 ± 13.12 | 1.758 ± 0.118 | 546.6 ± 33.8 |
| flat | 3 / 3 | 0.759 ± 0.038 | 453.25 ± 20.94 | 1.634 ± 0.073 | 609.8 ± 30.3 |
| minimized | 3 / 3 | 0.672 ± 0.328 | 446.73 ± 8.52 | 1.613 ± 0.100 | 588.7 ± 26.8 |
| closed | 3 / 3 | 0.108 ± 0.099 | 46.45 ± 0.08 | 1.629 ± 0.011 | 597.3 ± 25.0 |

The separate visible Explorer observations averaged 1.107 ± 0.298% normalized CPU and 424.85 ± 0.75 MiB across three two-second windows. Both visible cost modes returned 64 callbacks/s and 15.7 ms p95. These measurements exclude durable storage, physical display timing and licensed assets. The higher minimized CPU in some runs remains a physical investigation item.

### Expiry and rediscovery

The test-only revision `232e516` ran all 30 native tests and the three opt-in paths again. In addition to the ten closed inputs in the original table, one closed T2 Windows battery snapshot passed through the same Sentinel, Echo reopen and Explorer checks. It added one batch with eight samples including one null. The eight private inputs now account for **141 batches, 10,502 samples and 590 nulls**. Each used a separate disposable database. The three public tapes used memory.

We then advanced the replay clock beyond the longest stale interval in each final catalog and compared T0's live view with T9's displayed value, quality and age. We kept the display status live to test the age rule alone. This simulated producer silence without changing a recorded stamp, altering the host clock or opening a hardware reader. The following totals count the final cached series for each recording. An earlier observation can already have expired by the last batch.

| Closed inputs | Final cached series | Newly hidden values |
|---|---:|---:|
| Three Phase 1 runs | 162 | 150 |
| Two SM2 tapes | 2,792 | 698 |
| One Windows battery tape | 8 | 7 |
| Two PresentMon tapes | 58 | 50 |
| Three public tapes | 5 | 4 |
| **Total** | **3,025** | **909** |

Every cached series agreed. The original observations remained available to history. Resetting the subscriber cleared the old run, cursor, channels and known generations. In a separate injected worker test, the fifth registration delivered a valid final batch and then requested rediscovery through health. The host preserved that batch, withdrew the live reading and Directory entry, kept Core and reported a 30-second retry. Generation six returned with a gap. Invalidating it revoked the old Directory revision. The physical expiration, driver reset and sleep trials remain open.

[T8 independently checked the replay](qualification-t8-restart.json) at `232e516`. The private subset alone had 3,020 final cached rows and 905 newly hidden values. The [independent counter](../../qualification/restart.py) agreed on all eleven originals. No orphan or database sidecar remained after the independent run.

### Staged development package

`8043907` preserves the native collector and Explorer from the preceding test revision. It includes the Phase 1 memoized chart and fixes a motion leak in activity bars. The old still selector missed the CSS pseudo-elements. The new selector covers them in Flat, when motion is paused and when Windows requests reduced motion. The ordinary WebView smoke checks all eight bars in Flat and checks the Windows preference when active. Each controlled Flat cost window also checks the computed style. The hosted measurements above describe earlier versions.

The T8 First Light scripts now hold both exclusion leases through shutdown. The separate T4 functional check takes a T0 reservation and closes the shared reader before releasing the low-level lease, including when NVML started without a usable GPU handle. On Windows x64 the local offline checks passed 36 UI tests with TypeScript, 37 probe tests including compiled T0 pipe revocation, 3 graphics binary tests and 22 T8 tests. The independent consumer checks and all eleven input hashes or pinned Git objects matched. These were bounded offline checks with no desktop, sensors or ETW session.

We retained both earlier stages. The new private Standard package is a public-asset MSVC debug build with no smoke feature. The stage manifest includes the updated frontend, controller and shared scripts together. On 14 December at 22:07 UTC T8 independently verified its digest, all seven x64 executable names and all sixteen inputs. The three Windows worker names point to one binary. The receipt below identifies the staged package for future qualification.

| File | SHA-256 |
|---|---|
| Manifest | `a0c459d9159339672a67d68ba87dcc76076d2d9225c2b66bd42ca835af7e5b73` |
| Desktop | `d040e9390d8196bbd43149e1506ba51198e3a2f49faf13d0c95c2cbc56e3650c` |

### Shared controller exclusions

The first `8043907` overlay was the `4e214ce` controller receipt (SHA-256 `38afdba8c6a2e38456010e60cc4b1bd3668ff7f87f63132772f00197345540eb`). The desktop and workers retain their original digests. The new receipt supersedes `probe/native_check.py` and `probe/sensors.py` and adds the [shared exclusion list](../../probe/sensor_owners.py). We verified all seven executable names and the seventeen combined inputs against the staged files and committed sources.

With simulated process inventories, the previous native controller missed HWMonitor, HWMonitor64 and MythCool. The T4 controller missed two names covered by First Light. The native controller also accepted a late competitor at completion. The new tests reproduced these cases before correction. All three now use the same seven known names. The native controller checks again after sensor shutdown while it still holds both leases. A late conflict preserves the interruption and suppresses completion. All 38 local probe tests, 23 T8 checks and the eleven-input restart verifier passed. Process inventories are snapshots. They cannot establish absence of every reader, a short-lived overlap or safety clearance.

T8 [independently verified](qualification-t8.md) the overlay and repeated all 38 probe tests.

### Final controller overlay

The frozen comparison procedure pairs the `8043907` manifest and **only the `6695135` controller overlay** (SHA-256 `bd704d931a833fef174eba9e29df70f9f981e351b1eccbe3c7f270395b4998aa`). The latter replaces the full earlier overlay. Only the native controller changed among its eight files. We rechecked all seven staged executables and seventeen combined inputs. The desktop and frontend are unchanged.

A simulated outer lease release failure exposed a premature success marker. The controller now stages a pending file after owned cleanup and publishes completion by renaming it only after successful outer release. Pending or interrupted attempts are ineligible. Both release outcomes, the [T4 sequence checks](graphics-t4.md#post-capture-cleanup-review) and simulated storage revocation passed in the 40-test probe suite. All 25 T8 Python tests and the independent replay verifier also passed. The earlier T4 recordings predate sequence receipts. The closed replay evidence remains historical. Require full sequence verification before accepting new functional recordings.

### Hosted motion checks on the updated desktop

All 21 checks passed at `ef785aa`. [The Windows job](https://github.com/Kgray44/Astral-Forge/actions/runs/49405816347/job/152067589630) used the same native and UI sources as the `8043907` stage with test hooks and in-memory Echo on the runner. The WebView and tray journey passed, including the new Flat activity-bar check. The separate comparison confirmed the emulated Spatial preference, checked the Flat bars each time and used three six-second process-tree observations per mode.

| Mode | Valid | CPU % | RSS MiB | Median compile ms | Units / active s |
|---|---:|---:|---:|---:|---:|
| baseline | 3 / 3 | 0.000 ± 0.000 | 0.00 ± 0.00 | 2.059 ± 0.023 | 474.6 ± 6.4 |
| collector | 3 / 3 | 0.065 ± 0.065 | 20.35 ± 0.24 | 2.019 ± 0.067 | 478.8 ± 33.3 |
| spatial | 3 / 3 | 0.824 ± 0.150 | 458.92 ± 8.92 | 2.791 ± 0.154 | 359.5 ± 13.2 |
| flat | 3 / 3 | 1.128 ± 0.038 | 450.92 ± 15.62 | 2.256 ± 0.229 | 443.4 ± 44.9 |
| minimized | 3 / 3 | 1.280 ± 0.488 | 448.61 ± 7.02 | 2.105 ± 0.036 | 440.8 ± 13.3 |
| closed | 3 / 3 | 0.087 ± 0.099 | 46.23 ± 0.08 | 1.977 ± 0.035 | 507.6 ± 12.6 |

The desktop recorded 85 saved, zero drops and zero faults. The standalone control saved 27 with zero drops. Both visible modes recorded 64 callbacks per second and 15.7 ms p95. The separate visible Explorer windows averaged 0.842 ± 0.621% normalized CPU and 424.99 ± 1.30 MiB. Minimized CPU again warrants investigation. Differences in compilation work, short windows and runner variation prevent attribution to the motion fix. These observations cannot establish physical display timing or sustained overhead with disk writes.

### Concurrent provider limit

[The T8 Linux job](https://github.com/Kgray44/Astral-Forge/actions/runs/49406841610/job/152071179860) at `864abc9` used synthetic catalogs with the desktop's 96-batch, 12 MiB Hub and eight-job scheduler. T8 read each committed cursor at the end of the same tick. These results concern acquisition and immediate delivery. The ability to browse a large Directory does not establish live throughput.

| Discovered series | Due observations | Scheduler drops | Evicted before read | Readable | IDs with all readings |
|---:|---:|---:|---:|---:|---:|
| 8,192 | 192 | 0 | 0 | 192 | 64 / 64 |
| 20,000 | 192 | 0 | 0 | 192 | 64 / 64 |
| 32,768 | 192 | 0 | 32 | 160 | 48 / 64 |
| 65,536 | 192 | 0 | 96 | 96 | 24 / 64 |
| 100,000 | 192 | 49 | 85 | 58 | 0 / 64 |

At 32,768, four catalogs of 8,192 descriptors each were due together. The Hub charges catalog bytes against each retained batch. The fourth commit displaced the first before the host could read it at two ticks. No scheduler drop signaled those evictions. T8 kept counting after a missing cursor. The desktop at `90be3f7` would stop the affected dispatch and report a fault, so these counts cannot predict its exact delivery rate.

The [desktop allowlist](../../native/src/fusion.rs) admits at most two scheduled workers. PnP is capped at 64 descriptors and Windows battery discovery at 128 interfaces with eight fixed gauges each. Each worker activates at most 64 available metrics. Core publication and explicit T1 snapshots use separate calls. This large synthetic case is outside those limits. Keep both the allowlist and current memory limits. Before any expansion, bound the sum of charged catalogs and payloads for all workers due together, check the job count and prove immediate cursor delivery with the [T8 pressure test](../../qualification/README.md). A per-provider series limit alone cannot ensure that outcome.

### Preserve scheduled commits for Echo

[Follow-up #23](https://github.com/Kgray44/Astral-Forge/pull/23) combines the frozen [#21](https://github.com/Kgray44/Astral-Forge/pull/21) source with #22 and adds immediate capture at the Sentinel commit boundary. The desktop receives the Hub-normalized batch and an immutable catalog reference even if a subsequent job evicts its cursor before dispatch returns. Only a successful dispatch offers the record to the bounded writer queue. No additional poll or synchronous database I/O occurs. The original cursor-only API and pressure results above still apply to readers using that API.

Run `cargo test --locked --manifest-path native/Cargo.toml --lib bounded_dispatch` on a prepared Windows checkout. The two-worker fixture constrains the ring to one record or 4,096 bytes, rejects both records with a one-byte limit, limits scheduling to one job, and supplies timeout, panic and denied responses independently. Each case checks the original committed stamp, the normalized gap, no duplicate at the same timestamp, live subscription loss, scheduler counts and per-provider readback through in-memory Echo. Separate writer tests exercise admission refusal, a full channel and a disconnected receiver. The [operating guide](../operations/fusion-t10.md#dependency-and-ownership-matrix) explains the different counters.

These tests use injected workers. They cannot establish installed write performance, physical sensor continuity or independent acceptance. The frozen `90be3f7` package and the earlier physical attempts predate this change.

### Desktop writer across a process boundary

On 15 December 2026 at 03:35 UTC the Windows library built from `1f60f74` plus this test change passed 33 ordinary tests. The opt-in [queued restart test](../../native/src/fusion/tests.rs) then passed separately for all three Phase 1 inputs in the [T8 restart receipt](qualification-t8-restart.json). The new library test executable had SHA-256 `9ac31fb9678b258fb39122f8bd2384ec060f3f72f65272fc9a40367a0ac10962`. The staged desktop, workers and original library test executable were preserved separately.

| Recording | Batches saved and reopened | Samples | Nulls | Catalog epochs | Closed bytes |
|---|---:|---:|---:|---:|---:|
| phase1-a | 6 | 324 | 49 | 2 | 77,824 |
| phase1-b | 2 | 108 | 33 | 2 | 69,632 |
| phase1-c | 12 | 648 | 73 | 2 | 81,920 |

Each child process decoded the original readings, published them through Sentinel and used the [desktop writer](../../native/src/runtime.rs). With no write permit, the first batch produced one failed append, one drop and no database. A new writer with a valid storage lease used the normal 16-entry channel and five-second flush policy. A queued series query returned no pending data. Explicit flush made exactly one sample visible for the chosen metric. Drain committed the remaining buffered batches and revoked the permit. All admitted writes succeeded without drops or faults.

After the child exited, the parent took a fresh T0 storage lease and read every series through a new writer channel without submitting any data. Across all three files, 1,080 unique observations including 155 nulls matched the input and the Sentinel records, with sequence, epoch, stamps and gap flags checked. T9 checked 54 cached rows per recording and hid 50 more values in each expiry exercise. Scratch was empty after cleanup. The recordings remain excluded from physical qualification. This verifies orderly process exit and disk readback. Abrupt desktop termination, foreground relaunch, live provider recovery and performance still need separate evidence.

## Attended Standard walkthrough

Two attempts on 14 December local time used the regular `8043907` public debug stage. The [journey controller](https://github.com/Kgray44/Astral-Forge/blob/7cbce2f/probe/native_check.py) changed only `native_check.py` in the eight-file controller overlay. Its receipt SHA-256 is `be2ccfd0995f8048995895863aeffedc4f5b704a61565bbff346eedd914a9161`. T8 independently verified all seven x64 executables and seventeen inputs. Both attempts are **interrupted**. The existing approval was for a bounded foreground walkthrough only. The controller used a below-normal priority Windows job with an 8% host CPU cap and captured only the owned application. A separate reserve check covered 1,280 MiB on C and 256 MiB on D before the controller’s own 768/256 MiB check.

| Attempt, UTC on 15 December | Result |
|---|---|
| 00:13:02–00:15:13 | No launch. Of 120 checks, 113 reported recent input, five a thermal hold and two ready. The longest ready streak was two. |
| 00:17:11–00:18:03 | One thermal hold followed by four ready checks. Standard opened, then Core, CPU, storage, two disk views, GPU, integrated graphics and Signals were visible. The controller pinned Available. A five-second exact-name lookup missed **Dashboard 4**. The owned tray shutdown completed and postflight showed no remaining worker, gate, sensor engine or conflicting trace. |

The second attempt retained 354 application JPEGs and eight PNGs privately. The Signals still showed sequence 29 marked Stale at 4.2 s with the current value suppressed. The last frame showed sequence 37 marked Good, with 23 chart samples. A read-only check after shutdown found 38 Core batches numbered 1–38 and four `graphics.pnp` batches across three stored epochs. Two Core batches carried gap flags. All three displayed Windows memory readings on sequence 37 agreed with the stored values at six significant digits. The source was `GlobalMemoryStatusEx`. This is evidence of actual Windows data in Sentinel, durable Echo and the native Explorer. It does not establish continuous sampling or the unexecuted Dashboard history assertion.

To reproduce the cross-check with the private, unchanged database, first require the desktop to be closed and no journals or sidecars to be present. Preserve all files if a sidecar exists. Under a fresh offline slot and storage guard, hash the database before and after inspection. Open it read-only and immutable, verify SQLite quick check, application ID 1162037327 and schema 3. For the attempt window join frames to streams by stream ID in cursor order. Check [each payload](../../crates/echo/src/store.rs) for its version, length and CRC before decoding, including catalogs. Match provider version, generation, boot and run, then compare the timestamp, sequence, source, quality, units and values for `free`, `memory` and `total` against the application frame. The 114,688-byte store had no sidecars and its digest was unchanged. Never open a live or changing file as immutable.

### Follow-up changes

- The selector now matches only the Dashboard control and its bounded lane count in the Telemetry explorer group. The hosted UI test reuses the selector. Twenty-four Windows Python controller tests passed at `f6c25c2`.
- The visible subscriber can read up to six consecutive retained pages per pass. It yields between pages, keeps a single outstanding request and stops on hide, pause, offline replay or exhaustion. A byte-limited short page uses an explicit continuation flag. Age and gap checks still apply. Captured application images cannot establish presented frame pacing. Validate the reported visual skipping separately without the walkthrough’s CPU cap and screenshot overhead.
- The later Core revision excludes NDIS filter copies. Exclude earlier network throughput readings from acceptance. T5 #20 updates the attended broker handshake. The T4 reader from #19 imports an entire sequence and keeps detached historical tapes available for inspection. Neither change was in the physical package.
- [First hosted attempt](https://github.com/Kgray44/Astral-Forge/actions/runs/49448346122/job/152215251944) passed the native tests but stopped before synthetic pair import because PowerShell and Rust disagreed on the temporary directory. The follow-up sets both temporary environment variables to the same job directory and keeps the direct-child checks.

### Scheduling in the interrupted run

T8 independently reproduced the three displayed values, the earlier stale state, 2,080 stored samples including 481 nulls, and the following observations. The 38 Core batches had a median interval of 1.031 s. The two gap flags were on the first batch and on sequence two at the transition from catalog generation one to two. Four consecutive PnP batches each carried seven Good readings. The three intervals were 11.297, 10.625 and 10.547 s. These short observations do not qualify sustained delivery at the five-second default.

The PnP batches shared their monotonic stamps with Core 6, 17, 27 and 37. CPU busy was above the 15% idle threshold and physical memory use below 90% at all four dispatches. Idle adaptation does not explain their spacing. The [Echo scheduler policy](../../crates/echo/src/runtime.rs) also applies a floor of 50 times the measured cost, bounded by provider limits. The desktop supplied connection and discovery time as that cost. A target is dispatched on the first eligible controller tick after its deadline.

The last Core ticks before those three jobs were 10.265, 9.609 and 9.515 s after the preceding PnP stamp. Assuming a stable target, a scheduling opportunity on every such tick and no other delays, a target above 10.265 s through 10.547 s fits all three observations. A setup cost above 205.30 ms through 210.94 ms would suffice. The original receipt lacks the scheduler's chosen target and the setup cost, so this is a hypothesis. The updated Observation panel shows policy, actual scheduled range, spacing between consecutive committed batches and optional worker setup time. A test with a 208 ms synthetic setup exercises the 10.4 s floor. This change neither increases polling nor loosens admission.

The follow-up incorporates the shared Phase 1 sky, opening cadence and fixed camera pivot from [3da4de3](https://github.com/Kgray44/Astral-Forge/commit/3da4de3) and adapts the cloud motion checks from 7770d5c. GPU temperature remains unavailable while NVML is inactive. A Windows thermal zone cannot stand in for that sensor. No change was made to First Light thermal protection.

### Hosted follow-up

[Windows at 41e5e2d](https://github.com/Kgray44/Astral-Forge/actions/runs/49448821459/job/152216857074) passed 31 native library tests, two importer unit tests, the collector test, 39 frontend and ignition tests, 44 Python tests, three public recordings and an explicitly generated T4 pair. The native importer and T9 decoder preserved both runs in order and all 54 synthetic observations. The hosted Explorer exercise also passed with the corrected Dashboard selector. The native picker itself was not automated.

Using the same public debug methodology as the earlier hosted comparison, the collector saved 27 with zero drops. The desktop saved 85 with zero drops or faults. The six-second samples below report mean ± sample standard deviation. CPU is normalized across logical processors for the process tree. Summed working sets can double count shared memory. Echo was in memory on a disposable Windows VM.

| Mode | Completed | CPU % | RSS MiB | Median compile ms | Units / active second |
|---|---:|---:|---:|---:|---:|
| baseline | 3 / 3 | 0.000 ± 0.000 | 0.00 ± 0.00 | 1.346 ± 0.015 | 711.0 ± 52.8 |
| collector | 3 / 3 | 0.087 ± 0.075 | 20.37 ± 0.17 | 1.325 ± 0.021 | 755.2 ± 13.0 |
| spatial | 3 / 3 | 0.347 ± 0.199 | 453.41 ± 14.85 | 1.506 ± 0.067 | 651.2 ± 33.2 |
| flat | 3 / 3 | 0.239 ± 0.164 | 448.47 ± 20.58 | 1.356 ± 0.041 | 740.6 ± 21.3 |
| minimized | 3 / 3 | 0.239 ± 0.164 | 443.85 ± 7.38 | 1.319 ± 0.015 | 728.5 ± 44.2 |
| closed | 3 / 3 | 0.065 ± 0.113 | 45.82 ± 1.05 | 1.253 ± 0.176 | 794.5 ± 104.9 |

Both visible modes returned 64 callbacks per second and 15.7 ms p95. These are browser callbacks. This revision predates the later Starforge motion and cadence display changes. No AERO cost, frame presentation, energy or sustained performance conclusions follow.

### Timing a minimized WebView

The hosted comparisons through `38569f4` checked the Windows minimize state and title while sampling. The WebView separately reported a suspended view during each minimize cycle. Those checks did not establish that suspension preceded the first timed sample. Interpret the earlier minimized windows as OS-minimized only.

The [hosted controller](../../probe/hosted_cost.py) now checks the process, window and current arm before minimizing. It allows up to six seconds for a distinct acknowledgment from the [WebView](../../probe/hosted_cost.js). The page must report hidden application state and suspended rendering, no canvas and neither cloud animation running. A DOM observer waits for changes without polling the minimized page. A change out of that state retires the acknowledgment permanently for this arm.

The one-second settle and six-second reference window begin after acknowledgment. The controller checks the same window, process, iconic state and exact title through the final sample. A stale acknowledgment, timeout, early restore or change of owner invalidates the comparison. The acknowledgment delay includes title delivery and the controller's 50 ms polling interval. Keep it separate from the cost window. A DOM state check cannot establish GPU inactivity, presented frames or energy savings.

To reproduce, run the Windows observatory workflow on a disposable hosted runner. Require the three `Hosted suspension acknowledged` records for arms 3, 5 and 7 before their respective `Hosted window` records. Inspect every row for an available CPU delta and verify the final save, loss and fault counts. The ordinary desktop and physical qualification controller contain none of this handshake.

## Exclusions and next gate

The early Rust projection build at `bf9cf41` failed during initialization and was corrected at `beee11c`. The initial Explorer fixture reused a canonical task anchor. T9 corrected that input at `0c5bf37`. Reconciliation with T7 required the native lockfile update at `e173764`. The comparison at `e173764` lost its debugging connection. [The follow-up at `1e02c81`](https://github.com/Kgray44/Astral-Forge/actions/runs/49391031218/job/152014984209) timed out waiting for the first view. Both reported 0 saved and 14 dropped in collector mode with disk admission suspended. Neither contributes to the comparisons. The separate WebView and tray step at `1e02c81` succeeded.

This staged package predates the T2 semantics and recovery updates now in the [source matrix](../operations/fusion-t10.md#dependency-and-ownership-matrix). Its results exclude those changes, later T3 cost work and subsequent harness and workflow updates. The first two performance tables above predate [T5's temporary diagnostics](https://github.com/Kgray44/Astral-Forge/pull/17) and the schema 3 upgrade. No private media, trace contents, host identifiers or vendor packages are included.

Neither T10 AERO walkthrough completed. Before any further physical trial, repeat the independent checks for ownership, active collectors, storage on both drives, confirmed thermal sources and watchdog readiness. An unidentified temperature cannot clear a workload. T8 still needs installed application trials, source-by-source accuracy and loss checks, durable Echo reopen through the real desktop, controlled fault and recovery trials, matched overhead by profile, energy, wake behavior, presented frames, stability, accessibility and display evidence. The live low-level hardware paths and attended diagnostics remain unqualified. No profile authorizes hardware tuning or elevation.
