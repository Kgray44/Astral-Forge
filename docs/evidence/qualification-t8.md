# T8 · Independent telemetry qualification

**IN_PROGRESS · 2026-12-14. No provider or release promoted to qualified.** [Lab and reproduction](../../qualification/README.md) · [Acceptance matrix](../../qualification/acceptance.json) · [57 detailed records](../../qualification/registry.json) · [Dependency review](../../qualification/LICENSES.md)

Scope covers AF-001/003/005/007/010/011/012/013/014. Combined verification baseline `01d08dd` reconciled through `04ecb5c`. Current T0–T7, T9, T10 and Phase 1 inputs in [revisions.json](../../qualification/stack/revisions.json). Use the revision of this change for the lab. Tests use isolated source snapshots of the indicated crate trees. This does not establish integration of every branch tip or of the shipping desktop. Local Windows 11 Home 26300, AERO X16 1WH, FB0A, Ryzen AI 7 350, 16 logical processors, Rust 1.99.1 x64 MSVC debug and Python 3.12 and Node 24.18.0. T8 itself performed no elevation, installation, live trace, low-level polling, tuning or physical benchmark. No automated review or owner acceptance implied.

## Integrated acceptance and physical admission

### Completed comparison at 283f360

The [Windows](https://github.com/Kgray44/Astral-Forge/actions/runs/49463151943/job/152264971824) and [Linux](https://github.com/Kgray44/Astral-Forge/actions/runs/49463151943/job/152264971544) jobs each passed 39 Python checks, 45 synthetic subscription trials and eight pressure cases. The pressure run under Fusion limits reproduced [the recorded counts](qualification-t8-delivery.json). At 100,000 descriptors and 64 active IDs the scheduler skipped 49 of 192 observations due, 85 fell out of the hot buffer before the live read, and 58 reached that read. All 143 committed observations reached in-memory Echo.

The separate wider trial used 32 subscriptions at 1 Hz and 32 at 2 Hz, producing 192 observations over two virtual seconds. Each timing is the Windows median in milliseconds across three completed trials. IPC measures pipe acknowledgment excluding serialization. Directory is the frontend model in Node. Retention is Hub history at the end. These figures cannot establish native storage cost, physical polling cadence or UI frame time.

| Discovered | Discovery | Collector | Echo append | Echo query | Catalog IPC | Page IPC | Directory | Retained samples | Span ms |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 8,192 | 29.270 | 0.594 | 21.476 | 15.549 | 4.641 | 0.733 | 15.878 | 192 | 1500 |
| 20,000 | 79.653 | 1.324 | 47.303 | 37.403 | 9.559 | 0.348 | 34.465 | 192 | 1500 |
| 32,768 | 141.301 | 7.544 | 75.235 | 62.499 | 16.317 | 2.452 | 60.855 | 192 | 1500 |
| 65,536 | 261.138 | 2.186 | 156.905 | 128.736 | 30.168 | 0.453 | 118.526 | 160 | 1500 |
| 100,000 | 412.192 | 2.720 | 213.114 | 189.736 | 48.421 | 0.338 | 190.418 | 96 | 500 |

### Scope at freeze

The [governing matrix](../../qualification/acceptance.json) separates implementation, contract, synthetic, recorded, physical, production, integrated qualification, owner review, unsupported and blocked scopes. It records the PR revision and merge separately. Each claim is limited to its text. [Provider criteria](../../qualification/registry.json) apply independently. Reviewed Git objects, dated PR status, base branches, merge ancestry into main and source receipts. Check the snapshot timestamp before using a row for a newer candidate.

| Workstream | Repository evidence at snapshot | Qualification boundary |
|---|---|---|
| Phase 1 | #3 draft | Native public desktop and AERO observations. Original interruption remains open. |
| T0 | #2 merged | Windows counts and replay. Unresolved population difference. |
| T1 | #12 draft | Windows registration, replay and hosted display snapshot. Confirm real host limits. |
| T2 | #7 draft | SM2 exit and restart, battery and storage observations. No thermal clearance. |
| T3 | #8 draft | Six completed read-only diagnostics and three exclusions. Wake risk unresolved. |
| T4 | #11 open, #19 draft targeting #16 | Two completed AERO functional captures. No presentation or performance pass. |
| T5 | #10 and #14 merged to main, #17, #20, #22, #24 and #25 merged to T10 only | Memory events and [access review](etw-access-t5.md). Lifecycle, Disk, Network and aggregate File observed. Five other restricted outcomes and duration enforcement open. |
| T6 | #5 merged | Task cycles and imports only. |
| T7 | #6, #15 and #18 merged | Schema 3 retention and recovery checked. Desktop queue and physical writes remain open. |
| T8 | #13 draft | Independent lab, bounded comparisons and cooperative admission. |
| T9 | #9 draft on Phase 1, earlier conflict resolved | Recording, hosted WebView2 subscription and directory checks. Physical display review open. |
| T10 | #16 draft, #21 and #23 drafts on #16 | Combined hosted Windows at 5e141f6, independent disk replay at 232e516. Two interrupted Standard development attempts. Packaged desktop gate open. |

### Attended aggregate diagnostic and duration audit

The December 15 04:38:05 UTC snapshot covers 23 PRs. Main remained `04ecb5c`. [#24](https://github.com/Kgray44/Astral-Forge/pull/24) merged into #16 at `2bdb9e8` with the same tree as `e1bc677`. Draft #23 combined this with `8aa7938` at `366106a`. The earlier performance results stay attached to their original revisions. [#25](https://github.com/Kgray44/Astral-Forge/pull/25) at `bfd51a4` merged into #16 at `f604de9` after the freeze of the 366106a package. T8 checked the [Windows runner log](https://github.com/Kgray44/Astral-Forge/actions/runs/49462922017/job/152264185017) for enrollment, denial, rollback, update, removal and no service start. The disposable fixture substitutes storage inputs. No local enrollment, activation or standing privilege approval follows.

**Combined replay at [366106a](https://github.com/Kgray44/Astral-Forge/commit/366106af7edde1d70751d855aceff4eb2cdb9a2d).** With AC, the outer lease, 128 MiB C and zero D guard, T8 checked the ordinary Standard package manifest `ca7bffe247a265a23c4549103e33b69a40d9e8ea6cbb57afaa1d0b98575493fc`, all seven x64 PE files and all 17 inputs. Desktop SHA-256 `c7583e32991cd2a81f124cf873a2b71a4f37cf53bd03bca4e9fd83f7e384d14c`. The separate native test binary `96cbf123bc013d7643acd295673b3cb831bc9f413235a2cf72d46d1ee4d4866e` passed the eight dispatch scenarios, three public recordings and [eight pinned private inputs](qualification-t8-restart.json) after reopen. All 141 batches and 10,502 samples including 590 nulls matched. The three queued child/parent restart tests covered a subset of those inputs, 20 batches, 1,080 samples and 155 nulls. Scratch emptied and input hashes held. No AERO desktop or hardware benchmark pass.

**Controller review.** The 366106a controller lacked the additional journey GPU identity check and admitted negative collection durations. Keep the original package frozen. T8 verified [d4e6d5d](https://github.com/Kgray44/Astral-Forge/commit/d4e6d5d5b2117ef916b47c13f73f6ed0075b7096) against overlay SHA-256 `5de5e3605708529e211a3fffcaa29db983f52e7617a721ffc49924cb194ca649`, ten controller and test hashes, 17 effective inputs and all seven images. The new journey requires the named RTX on the same handle before the GPU reads in preflight and during monitoring, rejects non-numeric, non-finite, negative, slow or inconsistent durations and preserves First Light. T8 reran 22 focused offline tests. Exclude the [cancelled 366106a job](https://github.com/Kgray44/Astral-Forge/actions/runs/49462696842/job/152263427811) and the [failed d4e6d5d job](https://github.com/Kgray44/Astral-Forge/actions/runs/49463601298/job/152266514278). Its ETW fixture lacked `collection_seconds` and got sensor loss before contention. [0933476](https://github.com/Kgray44/Astral-Forge/commit/093347603a592cd6ab325535c7bb7d2e1e68d6b4) only corrects and extends the fixture. T8 reran ten focused lab and ETW cases successfully. No physical handoff is implied.

**Excluded handoffs after the snapshot.** The first T5 management attempt stopped at command resolution in the standard user process, before UAC. No change or service activation was reported. In a separate T2 slot ending 04:41:52 UTC, 48 First Light checks included contention, power holds and user activity. There was no start signal, producer or new delivery evidence. Neither attempt counts as a completed trial.

The tested [worker at bb48e3a](https://github.com/Kgray44/Astral-Forge/commit/bb48e3a) counts selected events in the authorized interval. The later `e1bc677` change added tests only. This profile differs from the earlier File timeline. The authorized aggregate session filtered for File read and write, omitting operation ends. It returns counts without a retained event timeline.

At 23:10 Eastern on December 14 a fresh supervised attempt matched 35 visible session names at admission. T8 verified the executable, controller and closed result and status files. File had one ordered check, activation and end. The two v1 headers and decoded totals agreed exactly. There were 1,388 reads and 255 writes, 1,643 decoded events and 1,644 callbacks. The extra callback is not a decoded event. The owned flush succeeded at 252,577 µs. Neither the early target nor the cap was reached. The result had no reported losses, successful stop and close, restoration, watchdog confirmation and session clearance. The active interval exceeded the requested two seconds. Keep the counts as observed functional evidence. This does not qualify timing, duration enforcement, raw File retention, attribution or physical overhead.

Scheduling then returned NoReport. The strict postapproval sample held on thermal conditions before dispatch. No subsequent profile started. The controller exited 1, released the outer gate and confirmed clean shutdown. T8 independently found no remaining gates, visible conflicting sessions or T5 workers at 23:10:59. The interrupted sequence stays excluded. The six-profile attempt does not replace any prior receipt. Scheduling and Interrupts still lack complete results. Faults, FrameContext and DiskRequests still lack a dispatch. None of these sessions grants ongoing elevation.

T8 rechecked the individual observed results across the four attended attempts, including counts, positive activation, end, all reported loss fields and cleanup. Signed differences use the provider's active interval and a 2,000,000 µs request. They exclude external controller and teardown time.

| Profile | Evidence | Active µs | Difference µs |
|---|---|---:|---:|
| Lifecycle | 259 retained | 2,004,098 | +4,098 |
| Disk | 296 retained | 2,001,778 | +1,778 |
| Network | 29 retained | 1,999,554 | −446 |
| File | 1,643 decoded, counts only | 2,004,547 | +4,547 |

The [active loop](https://github.com/Kgray44/Astral-Forge/blob/bb48e3a/crates/etw/src/windows.rs#L633-L669) checks the deadline before a fixed 5 ms sleep. That can overshoot the deadline. The receipts establish the overruns but do not isolate their cause. Keep duration conformance open and require independent review before further activation. Do not round the observations down, increase the admitted duration or pool any of these reports into a benchmark.

| Private input | SHA-256 |
|---|---|
| Aggregate worker | `f9ebe79744da5aefd6d9c20b0f41dda701ec453a4f6b6b46cb1356b5aff52a9f` |
| Supervisor | `3d8e501a4cffc3bfeee7e84e83e42fd633e2a8cccfa72ab15842f39365ff003d` |
| Result | `f57690b28bd55e9fdb362ba0e740f78f225e1f3d62f6ff031d2f4dcc7be3a35b` |
| Status | `465631646ee520e2f2d43563cac638841caac2b068e5974d793a8a60b0b9344f` |

### Hosted suspension and writer review

At 03:49:09 UTC on December 15, main was still `04ecb5c`. The draft [T4 bridge](https://github.com/Kgray44/Astral-Forge/pull/19) at `e9b9297` merged cleanly in a local merge-tree check against T10 `61553b5`. The earlier GitHub mergeability flag did not establish a conflict. [#23](https://github.com/Kgray44/Astral-Forge/pull/23) includes the two later checks below. Its pinned desktop package remains `1f60f74`.

**Minimized windows.** The [original timer](https://github.com/Kgray44/Astral-Forge/blob/1f60f74/probe/hosted_cost.py#L31-L48) checked the window and title after a fixed delay. The [WebView](https://github.com/Kgray44/Astral-Forge/blob/1f60f74/probe/hosted_cost.js#L82-L102) showed that title before verifying suspension. Keep all earlier minimized figures below and through `38569f4` as OS-minimized observations only. They cannot establish suspended-renderer cost. The independent [log check](../../qualification/hosted_windows.py) excluded the [1f60f74 Windows run](https://github.com/Kgray44/Astral-Forge/actions/runs/49453921238/job/152234045748) from the new comparison despite 18 complete windows. The [38569f4 rerun](https://github.com/Kgray44/Astral-Forge/actions/runs/49456326419/job/152242148783) was also excluded for the same reason. The [8aa7938 hosted controller](https://github.com/Kgray44/Astral-Forge/blob/8aa7938/probe/hosted_cost.py) waits for the current arm to report suspension before the settle period. This test-only change supplies no hardware clearance.

**Acknowledged Windows comparison.** T8 verified the [8aa7938 Windows job](https://github.com/Kgray44/Astral-Forge/actions/runs/49457721672/job/152246824266) against all 30 [cost records](qualification-t8-hosted-windows.txt). The WebView confirmed suspension in 65, 60 and 83 ms for arms 3, 5 and 7 respectively. These delays include title polling. Each minimized row appeared about 7.008 s after its acknowledgment, consistent with the one-second settle plus six-second measurement. The collector saved 27 batches, the desktop saved 85, neither dropped data, and the desktop reported zero faults. All 18 windows completed 18 work units each.

| Mode | Normalized process-tree CPU % | End-of-window RSS MiB |
|---|---:|---:|
| baseline | 0.000 ± 0.000 | 0.00 ± 0.00 |
| collector | 0.043 ± 0.075 | 20.39 ± 0.16 |
| spatial | 2.081 ± 0.676 | 473.07 ± 15.67 |
| flat | 1.236 ± 0.113 | 457.73 ± 21.62 |
| minimized | 1.410 ± 0.271 | 451.55 ± 9.40 |
| closed | 0.130 ± 0.000 | 46.92 ± 0.10 |

Mean ± sample SD across three windows per mode, with public assets and emulated motion on a disposable runner. The closed CPU SD rounds to zero. All six visible windows reported 64 callbacks/s and 15.7 ms p95. Browser callback timing and DOM state do not verify presented frames, GPU sleep, energy or AERO performance. Do not pool earlier windows with these results.

**Additional attended ETW check.** In a fresh session at 22:51 Eastern on December 14, T8 independently read the closed `1c1d290` receipt. The Disk probe completed in a 2,001,778 µs window. The report recorded four reads and 292 writes, 296 retained events, no reported loss or clock step, successful stop and close, watchdog confirmation, restored state and a cleared session. The next pre-prompt check (102) lost its session inventory. No File activation followed. The controller exited with status 1 and released its gate. The supervisor confirmed cleanup and T8 found no remaining T5 or conflicting trace. The individual Disk result stands. The sequence is interrupted and excluded from completed performance comparisons. The private result and status SHA-256 values are `905abecd3a45a2578b5def496bc59d461d13d8925350a262e2efb283fcc94e8a` and `e1cfe4c3fe33ea01fae67842129dcde5a6736a49068152a8f23ff87a2d5df9d5`.

**Seven-profile follow-up.** One earlier offline inventory mismatch was excluded. The later rehearsal matched 37 names. At 22:59 Eastern on December 14 the fresh `1c1d290` preflight matched 36 session names between the two native inventories and the intervening successful logman query. The supervisor required a standard token with Performance Log Users enabled, checked every sample with native enumeration and retained separate process and machine exclusions. [QueryAllTracesW](https://learn.microsoft.com/en-us/windows/win32/api/evntrace/nf-evntrace-queryalltracesw) omits private sessions. This result covers only the observed scope.

T8 verified SHA-256 `c9b58345773662a80e2db0cd26d882101d337cf6516dc06b0b6960bbd48227a9` for the four reports and `095e89ed2c3f4497d887b7997726c2315b2eb755e0985d0381f9f03a0fcd063b` for the supervisor log. The private controller digest began `46c88452`. Counts below are as reported. Dropped and rejected counts are distinct and are not added together. A missing count is unknown.

| Profile | Active µs | Retained | Dropped | Rejected | Decision |
|---|---:|---:|---:|---:|---|
| File | 1,013,255 | 16,384 | 168,716 | 0 | Incomplete at the retention limit |
| Network | 1,999,554 | 29 | 0 | 0 | Observed 9 TCP receives, 3 TCP sends, 8 UDP receives and 9 UDP sends |
| Scheduling | 1,020,834 | 16,370 | 44,122 | 31,608 | Incomplete, no switch count in retained output |
| Interrupts | — | — | — | — | Cancelled on a session conflict following approval and before an indexed active signal |
| Faults, FrameContext, DiskRequests | — | — | — | — | No dispatch |

All four reports showed successful stop and close, watchdog confirmation, restoration and session clearance. Interrupts also reported successful trace start. The conflict's identity is unresolved. Never infer a foreign session or assume an owned session from timing alone. The controller exited 1 after the cancellation and released its gate. Supervision reported clean and T8 rechecked the machine objects, workers and trace inventory at 23:00:24 Eastern. No competing session was visible. At this earlier checkpoint, three of the nine originally restricted profiles had individually observed results (Lifecycle, Disk, Network). The later File aggregate is separate. No completed multi-profile plan, performance comparison or unrestricted-access claim.

**Queued restart.** T8 independently repeated the [38569f4 child and parent tests](https://github.com/Kgray44/Astral-Forge/blob/38569f4/native/src/fusion/tests.rs) with test binary SHA-256 `9ac31fb9678b258fb39122f8bd2384ec060f3f72f65272fc9a40367a0ac10962`. For each of the first three [private receipt inputs](qualification-t8-restart.json), a child submitted batches through the [bounded native writer](https://github.com/Kgray44/Astral-Forge/blob/38569f4/native/src/runtime/tests.rs). A zero permit refused a write. A query saw no uncommitted sample, then returned it after flush. Drain revoked the permit. After successful child exit the parent reopened history through the series channel and checked Explorer. All 20 batches and 1,080 readings including 155 nulls matched. Original hashes remained unchanged and scratch closed empty. This covers orderly process exit with those three inputs. It leaves sustained contention, abnormal exit and a full desktop journey open. Original interruptions remain excluded.

### Dispatch and history at the December 15 snapshot

At 03:18:35 UTC main remained `04ecb5c`. Explorer `bec1a0a` merged cleanly in a local merge-tree check against `7770d5c`. The earlier conflict below is historical. [#22](https://github.com/Kgray44/Astral-Forge/pull/22) landed on #16 at `61553b5`. [#23](https://github.com/Kgray44/Astral-Forge/pull/23) includes #21 and targets #16. Its checked dispatch at `1886817` is the lab input. The `1f60f74` follow-up leaves the Sentinel and native Fusion dispatcher trees unchanged. The separate frozen AERO package `90be3f7` predates this path.

At T8 `516f55c`, [Windows](https://github.com/Kgray44/Astral-Forge/actions/runs/49452760101/job/152230065737) and [Linux](https://github.com/Kgray44/Astral-Forge/actions/runs/49452760101/job/152230066296) reproduced the [original fanout counts](qualification-t8-fanout.json) across 45 subscription trials and eight pressure controls per platform. The pressure controls ask for 192 observations on 64 active IDs. In order of increasing catalog size, the live reader saw 192, 192, 160, 96 and 58. At 100,000 the scheduler dropped 49 before dispatch and the live ring evicted another 85 before read.

The new [pressure test](../../qualification/stack/examples/discovery.rs) checks #23 against that same schedule. It requires every dispatched observation to survive an in-memory Echo round trip, including those missing from the live page. It reports `T8_COMMITTED` alongside `T8_PRESSURE` for each case. A scheduler drop still counts as missing. A successful Echo comparison leaves live gaps visible. This isolates the dispatch interface from desktop queue saturation, durable writes and actual UI sampling, which need separate evidence.

### Verified delivery under pressure

[Windows](https://github.com/Kgray44/Astral-Forge/actions/runs/49454171898/job/152234861397) and [Linux](https://github.com/Kgray44/Astral-Forge/actions/runs/49454171898/job/152234860932) at T8 `f95996f` agreed on all eight pressure controls. Each run requested 192 observations across 64 active IDs in four virtual ticks. The table uses the Fusion limits of eight jobs, 96 recent batches and 12 MiB. These are simultaneous synthetic arrivals. The totals for Echo and the live reader describe two views of the same commits.

| Discovered | Skipped before dispatch | Echo readback | Live reads | Live evictions before read | Full cadence IDs in Echo / live |
|---:|---:|---:|---:|---:|---:|
| 8,192 | 0 | 192 | 192 | 0 | 64 / 64 |
| 20,000 | 0 | 192 | 192 | 0 | 64 / 64 |
| 32,768 | 0 | 192 | 160 | 32 | 64 / 48 |
| 65,536 | 0 | 192 | 96 | 96 | 64 / 24 |
| 100,000 | 49 | 143 | 58 | 85 | 15 / 0 |

At 100,000, allowing more jobs alone delivered 192 to Echo but only 54 to the live reader. Enlarging only recent history preserved all 143 dispatched observations for both consumers. The wide control preserved 192 for both. Keep production limits unchanged. A release still needs evidence that enabled providers fit together, that required live samples survive and that the native writer queue and durable store stay within budget.

The [machine-readable receipt](qualification-t8-delivery.json) keeps the controls separate from the 45 wider trials per platform. Each trial records hot retention, virtual 1 Hz and 2 Hz counts, collector time, raw append and query time, pipe acknowledgments and frontend directory load. Node timings exclude WebView rendering. A successful checked commit alone cannot certify any other stage.

**Independent offline check of #23 at `1f60f74`.** Matched all seven x64 executables to the regular build and manifest, all 17 inputs and the test binary digest. Separately ran the eight native dispatch scenarios, three public inputs and all eight [digest-pinned private inputs](qualification-t8-restart.json). Reopened history matched across 141 batches and 10,502 samples, including 590 nulls. Of 3,020 cached entries, 905 additional numbers disappeared after simulated silence. The originals retained their hashes and scratch closed empty. No desktop launch, live sensor or new physical comparison. Replaying an interrupted input never changes its original classification.

### December 14 evening handoffs

Times here are Eastern on December 14, corresponding to December 15 UTC. Earlier times below use UTC on December 14. The AERO identity check still matched the reference model, processor, firmware and OS. The previous storage denials stand. At 19:16:51 Windows PowerShell ReserveGuard saw 414,451,757,056 bytes free on C and 1,013,199,634,432 on D. The additional 1,280 MiB C and 256 MiB D estimate passed. T10 retained its own 768/256 MiB check. Storage clearance alone cannot admit a session.

- T5 reported a running RzPresentMon session at 19:00 and left it untouched. After the owner paused the overlay the next inventory cleared. First Light held at 19:03 with an unidentified 90.05 °C zone and 42.967% CPU busy. No capture.
- T2 reported a failed session inventory followed by a separate admitted wait ending 19:06:27. No producer appeared. Both observers stopped. This does not contradict the two earlier SM2 recordings.
- T8 observed a failed session inventory at 19:15:29. A fresh inventory succeeded at 19:15:34. T5 subsequently reported admission and a worker disconnect at identity verification, exit 1 after 4,142 ms. No dispatch, stimulus or trace. The supervisor inventory failed at exit. T5 repeated it successfully and T8 independently found no matching processes, leases, SM2 map or AF, Sentinel T5 or PresentMon session at 19:16:31. This establishes no privileged event coverage.
- T3's updated [diagnostic source](https://github.com/Kgray44/Astral-Forge/commit/a96fa66) followed the six original checks. Keep the original hardware attribution at 22adce5. T4's [paired reader](https://github.com/Kgray44/Astral-Forge/pull/19) targets the Fusion branch. A complete legacy tape cannot establish membership of a newly sealed pair.

#### AERO Standard walkthroughs

T8 independently hashed the seven x64 development images, 14 source files and three frontend assets. The 8043907 desktop was unchanged. The new journey receipt SHA-256 `be2ccfd0995f8048995895863aeffedc4f5b704a61565bbff346eedd914a9161` binds controller 7cbce2f. Only native_check.py changed from the 6695135 controller input set. Admission requires 6,912 MiB of RAM before launch, 6,144 MiB throughout and an 8% job CPU limit. The separate [Phase 1 correction](https://github.com/Kgray44/Astral-Forge/commit/d9b3b54) filters NDIS copies. Exclude earlier network rates from equivalence claims.

T8 ran the [offline checkpoint reader](../../qualification/journey.py) on both closed receipt folders. Counts are cumulative. Interactive input can mask a simultaneous thermal hold in First Light's reported reason. These totals describe the reported checks only.

| Release ET | Checks | Interactive | Thermal hold | Ready | Longest ready | Outcome |
|---|---:|---:|---:|---:|---:|---|
| 19:15:13 | 120 | 113 | 5 | 2 | 2 | Interrupted before launch |
| 19:18:03 | 5 | 0 | 1 | 4 | 4 | Interrupted after Signals |

Admission log SHA-256 values in order are `2b3693e26427c8a13a74abfce01ffb4c2efb5e7bbdedd2ebd475ff99b18eb867` and `3bd73479973969cfc0d37c14ff2dd47c592cd3296eb350ed89889ceed9840f52`. Both had interruption markers and neither had pending, complete or Echo match markers. The second folder retained 354 JPEGs and eight PNGs. T10 reported live Atlas and Signals, then a timeout looking for an exact Dashboard button after pinning a series changed the label to Dashboard 4. No completion or benchmark result. Screen recording, automation and the job cap prevent attribution of apparent stutter to the renderer alone.

#### Separate Phase 1 walkthrough

The licensed d9b3b54 desktop with 692f780 controller had a different navigation path. The independent audit of its admission log (`694977c4ad21a03457a3e7f21451dccf72c50229f61094b097c1df956928c9c2`) found 12 checks, five thermal holds, one power hold and six ready checks with a longest streak of four. The WebView connected. The controller then reported a thermal stop at an unidentified zone of 89.05 °C, GPU 61 °C and APU 30.915 W. T8 verified four saved JPEGs and the interruption marker. Keep this attempt distinct from the T10 selector failure.

#### Thermal review

The unnamed ACPI zone is unsuitable for attributing CPU die temperature. Ordinary source work and offline functional checks have their own storage and exclusion requirements. A replacement live guard still needs the following evidence.

1. Bind the actual AERO source, sensor group, instance, reading and current value to documented control semantics. Keep CPU Tctl/Tdie, individual cores, SoC, GPU die, hot spot and limits separate. Use neither fixed anomalous row.
2. Verify freshness on the time scale of the proposed stop. A global update, a changed value elsewhere and a last good value are insufficient. Show loss, clock stall, exit and restart with a discontinuity and no replay of a stale safe state.
3. Verify the relevant CPU and GPU thresholds, margins and power or throttle signals independently for the hardware, driver and operating mode. Test fail-closed cancellation and response time on fixtures before any load. Validate single ownership with the watchdog active and competing engines denied. No additional workload until the revised gate passes review.

#### Additional sensor checks

T2 recorded 12 and 23 unavailable polls in the two earlier attempts. The first stopped on a failed session query. At 19:21:20 a separate preflight ended on First Light sensor loss before the reader started. No producer change can be inferred from these windows. The [T2 correction](https://github.com/Kgray44/Astral-Forge/commit/c16b582) remembers retired polls after loss or expiry. Its fixture tests cannot establish real exit and reattachment.

After a wall clock gap of more than two hours, T8 rechecked inventories and found AC offline via Windows GetSystemPowerStatus at 21:36:31. Discard earlier attendance and admission for any new physical window. No trial data is joined across this gap.

#### Partial AERO history

An interrupted journey can still test a narrow claim. T8 independently opened the closed schema 3 Echo file in immutable read-only mode with no sidecars. SQLite quick check passed. The SHA-256 before and after was `8f6cd190aa2d27da313d446b67755f7add8aa3aade4ca98b9d1ef81b895f0e38`. Verified the application ID, codec size, CRC, provider version, boot, run, generation, sequence, monotonic and UTC keys against the [store format](https://github.com/Kgray44/Astral-Forge/blob/8043907/crates/echo/src/store.rs). One run, three epochs, 42 retained batches, 2,080 samples including 481 nulls. The following are diagnostic observations from this interrupted recording. Do not include them in benchmark comparisons.

| Stream | Catalog | Retained batches | Default | Observed interval min / median / max | Observed rate |
|---|---:|---:|---:|---:|---:|
| Phase 1 | 54 in each of two generations | 38 | 1 s | 1.015 / 1.031 / 1.188 s | 0.958 Hz |
| Graphics PnP | 7 | 4 | 5 s | 10.547 / 10.625 / 11.297 s | 0.0924 Hz |

Calculate rate as the number of intervals divided by the elapsed monotonic seconds. Each Core catalog contained 42 available, eight denied and four unsupported series. Core sequences 1–38 were consecutive, with gap flags at both epoch starts. PnP sequences 1–4 each had seven Good samples and only the initial gap. A longer interval alone does not establish a missed dispatch.

The saved Signals PNG showed sample 29 as Stale at 4.2 s against the 3.1 s threshold. All three current numbers were hidden. The final saved JPEG showed Good sample 37 at 19:17:59. All three displayed GlobalMemoryStatusEx values matched the immutable history at display precision, 12,026.1 MiB available, 31,865.9 MiB usable and 62.2604% in use. This verifies a specific display and persisted sample. The controller never reached the in-app history query. There is no full walkthrough, recovery, latency or overhead pass.

At the four PnP stamps Core CPU busy was 41.46%, 20.97%, 36.71% and 31.06%, each above the [active threshold](https://github.com/Kgray44/Astral-Forge/blob/8043907/native/src/fusion.rs). The [adaptive rule](https://github.com/Kgray44/Astral-Forge/blob/8043907/crates/echo/src/runtime.rs) also considers 50 times the initial provider cost and the [scheduler](https://github.com/Kgray44/Astral-Forge/blob/8043907/crates/sentinel/src/schedule.rs) rebases on dispatch. Core stamps immediately preceding each subsequent PnP delivery were 10.265, 9.609 and 9.515 s after the prior PnP delivery. Assuming a stable period and a dispatch opportunity at each Core stamp, this is consistent with a period above 10.265 and at most 10.547 s. Connection cost and per-dispatch decisions were absent from this archive. Record both in a future candidate before attributing the delay.

To reproduce privately, check for a closed, digest-matched database without WAL, SHM or journal. Open with SQLite `mode=ro&immutable=1`, `query_only=ON` and `trusted_schema=OFF`. Check application ID 1162037327, schema version 3 and `quick_check`. Decode the checksummed catalog and payloads in cursor order. Require expected length after bounded decompression and exact stream identity. Group by run and provider, keep generations and gaps, compare same-stamp samples by ID. Inspect the original Signals PNG (`55f81304…`) and last JPEG (`6eae1023…`) at the precision each label shows. Recheck file hash and sidecar absence on close.

#### Integration branches

[T4's stacked qualification on Windows](https://github.com/Kgray44/Astral-Forge/actions/runs/49426600513/job/152140470605) and [Linux](https://github.com/Kgray44/Astral-Forge/actions/runs/49426600513/job/152140470143) at e9b9297 matched all 45 subscription trial shapes per platform and all eight pressure outcomes. T8 repinned the tested Phase 1 reader inputs, T2 and T3 sources and T4's 98ec217 package. The graphics SHA-256 dependency already appears in the audited inventory.

[Draft #21 at f6c25c2](https://github.com/Kgray44/Astral-Forge/commit/f6c25c2) includes #19, the NDIS change and a count-aware Dashboard selector. The [Windows importer job](https://github.com/Kgray44/Astral-Forge/actions/runs/49448346122/job/152215251944) failed the synthetic pair generator's temporary directory assertion before importer verification. Keep that job excluded. At [41e5e2d](https://github.com/Kgray44/Astral-Forge/actions/runs/49448821459/job/152216857074) the paired import and Explorer step passed after aligning the fixture temp directories. The hosted consumer read two synthetic tapes with 54 observations in order. The separate desktop reported 85 saved, zero dropped and zero faults. The [Windows](https://github.com/Kgray44/Astral-Forge/actions/runs/49448821468/job/152216856266) and [Linux](https://github.com/Kgray44/Astral-Forge/actions/runs/49448821468/job/152216856529) jobs again matched the 45 trial shapes and eight pressure rows. The [#20 worker handoff](https://github.com/Kgray44/Astral-Forge/pull/20) merged to #16 at 66ed600 only. T5 reported 27 local offline tests passed with one live test excluded. None of these changes apply retroactively to the physical sessions.

The [Phase 1 update](https://github.com/Kgray44/Astral-Forge/commit/7770d5c) separates offline UI review from sensor admission. Its live walkthrough additionally checks the named NVIDIA GPU. The original guard still runs before live approval. This is not CPU protection evidence.

#### Attended checks after AC returned

AC and session inventory cleared again at 21:47 ET. T8 verified the three closed T2 lifecycle files, with 12, 23 and 41 Unavailable checks, zero producers and clean Stopped replies with exit 0. The final 41 checks used the 21:47 window (SHA-256 `76161313f179711702db816f98d88d4671a399c5fc9d4694310b24600132bf6e`). The map appeared later, outside that reader's lifetime.

T5 reported attended UAC on 462eb6c. T8 checked the closed Lifecycle report (`d7cd706154ea6e2f82a6203138c5f6e092e73d3a6377388851da4531aefcd6ae`) and supervisor log (`c3304845a1a83ad756107222d68247d64723612820b0b50d1742bae4cc682093`). Worker authentication and trace activation succeeded. Start, enable, open, process, stop and close returned zero. The watchdog confirmed, with restoration and session clearance true. The supervisor applied its start criterion during capture and cancelled at 36.224% busy. Duration was null. Credit no event count, profile pass or timing.

The later release message initially suggested possible overlap. The actual log shows cancellation at 21:50:22.765, outer release at 21:50:22.824 and clean inventory at 21:50:23.478. Windows process creation placed HWiNFO at 21:50:27.146. T8 confirmed both SM2 objects at 21:51:03. No demonstrated polling overlap. The interruption still excludes the trial. Treat a late producer as a new conflict even when the previous lock is gone.

#### Subsequent attended checks

At 21:54 the next HWiNFO observation stopped on a trace inventory error. The [reader](https://github.com/Kgray44/Astral-Forge/commit/c16b582) had 16 Unavailable responses, Stopped and exit 0 (log SHA-256 `340f5dd3b8533fa9cd2b02769fbe6dd76eb08293c35e4c25783987444fc4c8db`). The owner finished exiting both launches separately. Exclude startup and do not count a disconnect test.

T2 subsequently compared two native inventories bracketing a successful logman query under its ordinary token. All 36 names matched after fixing the comparison parser. Preserve the earlier failed and inconclusive inventories. [Microsoft documents](https://learn.microsoft.com/en-us/windows/win32/api/evntrace/nf-evntrace-queryalltracesw) that QueryAllTracesW has caller-dependent visibility and omits private loggers. This comparison supports use for visible sessions only. Keep process and sensor exclusion and named leases, compare coverage during preflight and hold on failure, partial results or permission changes.

T8 verified [30cbaf3](https://github.com/Kgray44/Astral-Forge/commit/30cbaf3) uses an indexed pre-dispatch check with the running policy only on confirmed activation. Verified both closed records by SHA-256, `48efeba2476be6b96deb22934f0cc483ba7c83270fdb7724973bfa2bbabd94a1` for results and `94619e004eb6d7d35d2d585e99471f88cda7904c2a5c95ea0a2f91c219a398eb` for the supervisor. Lifecycle reported Observed for 2,004,098 µs. The probe succeeded, with 10 process starts, eight process stops, 138 thread starts and 103 thread stops. All 259 were retained, with no reported losses, clock step, rejection or rotation. Stop and close returned zero. Watchdog, restoration and session clearance confirmed. The next profile returned NoReport without an active signal after contention. The controller exited 1, released its lock and recorded clean shutdown. Count one observed functional profile. Exclude the full sequence from completed comparisons.

#### HWiNFO exit and reattachment verified

**The AERO shared feed returned across a real HWiNFO restart.** After AC recovery, T2 reconfirmed 35 visible session names across both methods and closed First Light before starting the single reader at c16b582. T8 independently verified the closed 21:59 log, SHA-256 `767017d733952a98254263dbab3092fa75784f87027bc2d0b5316e8e456c20f2`. Reproduce with [the offline lifecycle check](../../qualification/sm2_lifecycle.py). No T8 sensor engine ran alongside T2.

| Stage | T0 evidence |
|---|---|
| Initial absence | 59 Unavailable checks. No batch. |
| First producer | Generation 1, sequences 1–8 Good, initial gap. |
| Exit | Sequence 9 Gone, null value and gap. Six subsequent Unavailable checks. |
| New producer | Generation 2, sequences 10–13 Good, gap on 10. Same reader, run and boot. |
| Cleanup | Worker returned Stopped and exited 0. Independent T8 inventory at 22:03:03 ET found no SM2 map, mutex, provider, global lease or matching trace. |

Both catalog summaries give 19 groups and 1,396 series. Only `hardware.hwinfo` version `0.1.0/SM2.1`, ID `f0000501.0:01000000.current` was selected. Keep the original AMD Enhanced combined Tctl/Tdie interpretation from the full tapes. This diagnostic log has no full descriptor set. Do not reconstruct a replay tape.

**Timing correction.** T8 previously compared the SM2 ages below to First Light's 600 ms limit. That comparison was invalid. At 7770d5c, [First Light](https://github.com/Kgray44/Astral-Forge/blob/7770d5c4c7958c95ffd6fbe80f16758df52f46cc/probe/sensors.py) measures the synchronous collection call with a monotonic clock. [Admission](https://github.com/Kgray44/Astral-Forge/blob/7770d5c4c7958c95ffd6fbe80f16758df52f46cc/probe/lab.py) rejects elapsed time outside 0–600 ms. The restart log contains no such measurement. [T2](https://github.com/Kgray44/Astral-Forge/blob/d3cae15c791532dbc89156d13956cf16e2a3fa57/crates/hardware/src/lib.rs) estimates age from the whole-second SM2 poll clock and elapsed time since first seeing that tick, with a stable monotonic anchor on repeat reads. This estimate is shared by the fields. The 10 s stale rule protects the feed. It cannot establish a safe response time for an individual temperature sensor.

Phase 1 [bad425c](https://github.com/Kgray44/Astral-Forge/blob/bad425cb74a6e3f907dfc136e1b3f6c18259f2d1/probe/thermal_freshness.py) uses `collection_seconds` for the local guard and retains `age` as an output alias. For **display replay**, a 2 s SM2 period gives a 5 s horizon from two periods plus one second of clock precision, capped by the descriptor expiry. Loss clears immediately. That rule does not authorize work. Keep the matching lab and sensors modules together. The frozen T10 package retains its original controller.

**Independent timing replay.** T8 applied the [T2 timing rules](https://github.com/Kgray44/Astral-Forge/blob/07c8660020b2bcc544b932bf548bf036c435d3a4/crates/hardware/src/thermal.rs) to the two digest-checked CPU series below. For this 2 s cadence, a newly advanced tick must be younger than 3 s at delivery. Expire at 5 s even during silence, or earlier at descriptor expiry. Age an unchanged tick without advancing the count. Require an initial seed and four advances. Reseed when a step exceeds the nominal period. Immediately invalidate on loss. Neither original tape contains consumer receipt times. At nominal batch time only, 20:49 produced two Tracking observations out of six. The 20:54 sequence of 2, 2, 4, 2, 2 s steps broke the streak, producing zero. This is a proposed additional timing veto. Even Tracking would not establish CPU safety or permission to start.

T8 independently checked two **separate** companion arrays from the earlier tapes below. SHA-256 for the 20:49 and 20:54 UTC OS files was `24efb558193f73313d51641221d4e56620ae0f8e80805b7c15fe411724521a03` and `72b09534da5317be8cb585eb46572e262e15787b9c68db6c3ab6d8ac7e2614ff`, respectively. Take the minimum and maximum of `age` in seconds for each file and multiply by 1,000. At millisecond precision the 27 calls span 0–125 ms and the 34 calls span 0–47 ms, including timer-resolution zeros. All 61 satisfied this one duration test. These are separate observations, with no one-to-one match to the 12 restart values.

Every companion `ceiling` value from NVML threshold index 3 was 89 °C. In the corresponding full SM2 tapes, all 12 Good `e0002000.0:01000040.current` GPU Thermal Limit values were 87 °C. Treat these as distinct named limits. Their difference does not quantify measurement error. Neither source establishes wake-free coverage of a sleeping GPU. See the [T3 assessment](https://github.com/Kgray44/Astral-Forge/blob/7db0855d3b1ebe1dba6eb37018acd348c53a0505/docs/evidence/gpu-d3-safety-t3.md).

Good readings ranged from 86.125 to 91.250 °C. The 12 Good samples reported shared SM2 ages of 774,510–1,865,066 µs. Batch monotonic time from Gone to first recovered was 14.343485 s, including user restart time. The last and next good upstream stamps, computed as UTC minus age, differed by 17 s. Within generations the upstream steps were seven 2 s steps before exit and 1, 2 and 2 s on return. Do not interpolate across the gap or treat elapsed restart time as polling latency. This verifies delivery and invalidation for one restart only. No field-level freshness guarantee, accuracy calibration, independent CPU stop or workload clearance follows.

#### Repository and package follow-up

Repository snapshot at 03:07:13 UTC on December 15. Main remained 04ecb5c. [#9](https://github.com/Kgray44/Astral-Forge/pull/9) at 5121035 conflicts with Phase 1 at 7770d5c in `ui/native.tsx`, independently confirmed with `git merge-tree --write-tree --name-only 7770d5c 5121035`. The Explorer path in [#21](https://github.com/Kgray44/Astral-Forge/pull/21) is a separate integration. [#22](https://github.com/Kgray44/Astral-Forge/pull/22) adds the supervised ETW phases on #16. #19, #21 and #22 were drafts at this snapshot. A later push or successful CI run does not imply a merge.

All ten [T8 jobs at 3f661f0](https://github.com/Kgray44/Astral-Forge/commit/3f661f0) passed. [Windows](https://github.com/Kgray44/Astral-Forge/actions/runs/49450484534/job/152222415126) and [Linux](https://github.com/Kgray44/Astral-Forge/actions/runs/49450484534/job/152222414707) agreed with the original 45 subscription trials per platform on shapes, charged sizes, losses and retention, plus all eight pressure outcomes. The separate [Windows](https://github.com/Kgray44/Astral-Forge/actions/runs/49450244122/job/152221615421) and [Linux](https://github.com/Kgray44/Astral-Forge/actions/runs/49450244122/job/152221614958) jobs on 90be3f7 also matched. T10 reported its own offline replay at that revision matching the eight original private inputs. Keep the reduced restart log out of that set.

T8 verified the 90be3f7 Standard development manifest SHA-256 `078adcabe99f0a05b11632cb7c4f426185fdd70d56748d9bf2acf7da3375aa1c` and desktop `d0b7e696f24b35ccb09cfefaeaeb4652d4d4246fa2d0ef5aaa8ddcca23dc4ca6`. Matched the seven x64 images to build outputs, 14 source inputs to Git blobs and three public frontend assets to the build directory. This candidate exposes policy, scheduled period, observed interval and startup cost separately. It has [hosted Windows evidence](https://github.com/Kgray44/Astral-Forge/actions/runs/49450243971/job/152221614800) and no AERO walkthrough result. Do not attach the earlier 8043907 recordings to these binaries.

### Machine scope

The [T10 controller](https://github.com/Kgray44/Astral-Forge/commit/4e214ce), [T4 pair supervisor](https://github.com/Kgray44/Astral-Forge/commit/a7af83a) and First Light share the same seven-name [sensor inventory](../../probe/sensor_owners.py). T8 ran 39 offline controller tests with those sources together. The imported sensor list was the same object across all three paths. Pair tests simulated final interference, sensor cleanup failure, failed release and an interrupted second manifest. Require the sequence marker for new pairs and reject both results on any exclusion. The two historical captures retain their original evidence. The subsequent 5e141f6 T10 snapshot includes the newer T4 publication logic and the correction to native release ordering below. No new tracing.

The previous PowerShell stability wrapper missed HWiNFO, HWiNFO32 and HWMonitor. It could also dispose the process handle without waiting for the child after an error. The [offline tests](../../qualification/test_stability.ps1) now check preflight, mid-window overlap, overlap at exit, a failed inventory, a truncated report and duplicate profile rows. These checks inject the process and inventory. They do not measure responsiveness on a loaded machine.

The standalone First Light lab, cost, display, observer and sensor entry points hold the outer qualification mutex and the inner low-level mutex. The sensor lifecycle reuses the Phase 1 cleanup implementation. It checks for known external engines on entry, before each read and after close. Inventory checks cannot detect every external program or an entire session between checks. Additional inventory work changes the observer cost. Keep older timings separate.

Four offline controller tests exercised denial before storage, two interruptions on one clock tick for each file type, a new competing engine and partial initialization. The injected shutdown checks require both leases through PDH close and NVML shutdown. Three existing First Light safety tests also passed. No sensor was opened. See [reproduction](../../qualification/README.md#shared-machine-admission).

T0 Governor enforces per-instance claims. Two unrelated instances have separate lease maps. Session-local lock names, ETW name checks and a producer's SM2 copy mutex cannot serialize the whole qualification. The [shared admission protocol](../operations/qualification-t10.md#exclusive-admission-and-shutdown) therefore adds one Windows mutex to cooperating outer controllers. It keeps the existing resource-specific exclusions, T0 approvals, watchdog and safety checks. The [entry point inventory](../../qualification/README.md#shared-machine-admission) also lists gaps. Never nest guarded CLIs or infer clearance from a released mutex.

The [Windows job at 632ca16](https://github.com/Kgray44/Astral-Forge/actions/runs/49387138871/job/152001126643) confirmed a Python controller excluded a separate Sentinel Rust process, a subsequent child acquired and exited without Drop, and a new Python owner again excluded the Rust process. Private test names only. Python also refused recursion and recovered after exceptions. Windows registration and refresh, 21 T2 library tests, nine GPU lifecycle checks and six combined checks passed. No live ETW, low-level access or performance workload. Other login sessions and uncooperative programs were not exercised. See the subsequent native ownership review below.

T8 coordinated the active streams around T2's exclusive observation. T2 reported releasing both locks at 20:31:46 UTC. At 20:48 UTC T2 again held both locks, this time for live SM2 acquisition. No competing T8 work ran. The initial queue placed T4 first for two independently admitted functional windows, followed by T3 and T5. See the dated handoffs below. Phase 1, T1 and T10 received the hold. [T4 preflight](https://github.com/Kgray44/Astral-Forge/blob/8b89349/probe/graphics.py) excludes the HWiNFO process itself. Retain this hold through sensor ownership and cleanup. T3's sleeping-adapter arm lacks a compatible independent GPU safety feed. Exclude it. ETW rights and any elevated diagnostic consent require separate verification in the owning stream. Other work remains offline or hosted. Require explicit release and fresh preflight for every handoff. Recheck sensor engines, trace ownership, builds, user activity and reserves. No slot grants physical authorization.

### Physical handoffs after SM2 acquisition

T2 reported closing its reader and releasing both locks at 20:58:24 UTC, with no producer loss during the 96 checks. T8 still observed the SM2 map and producer at 21:04:50. Both were absent at 21:05:37 and 21:05:43, along with the named gates and common build processes. T8 never stopped the producer. Producer exit outside the reader session cannot prove live loss handling.

The following are controller reports from the owning streams. These attempts produced **zero completed performance comparisons**. T10 disclosed a cached offline check at approximately 21:05:44–54. T8 notified T4 to exclude any overlap, including baseline. Subsequent builds had separate slots. Never infer an uninterrupted quiet period from one process scan.

| UTC on 14 December | Scope | Disposition |
|---|---|---|
| 21:06:14 | T4 initial | User interactive and live T0 bridge missing. No trace, workload or recording. First Light closed and slot released. |
| Following T4 | T3 initial | Static audit found the same bridge gap. Released before hardware access. |
| 21:08:59–21:09:04 | [T5 at b45d310](https://github.com/Kgray44/Astral-Forge/blob/06989e4/docs/evidence/etw-uac-t5.md) | Exit 1. Empty capture and separate status retained. No inference about Windows consent. No remaining worker, slot or owned trace reported at 21:09:16. |
| 21:12:44 | [T3](https://github.com/Kgray44/Astral-Forge/blob/22adce5/crates/gpu/cost.py) after helper build | Three PnP samples, both displays D0, NPU D3. First Light held at 84.05 °C unidentified zone, GPU 60 °C, APU 39.3 W. No candidate start. Incomplete. T0 and PnP children reaped, both leases released. |
| 21:15:04 | [T4 at 4471ff1](https://github.com/Kgray44/Astral-Forge/blob/4471ff1/probe/graphics_smoke.py) after helper build | Initial zone 82.05 °C, GPU 61 °C. After inventory 85.05 °C and 62 °C. Thermal hold before grant, trace or D3D9 activation. Children, PDH, NVML and both gates released. Unrelated session left alone. |
| 21:17:43–21:20:25 | T5 at 06989e4 | Initial First Light check passed, zone 80.05 °C and GPU 60 °C. Contention stopped the attempt before activation. Native confirmation outlived its deadline. T8 still observed the waiting controller and outer lease at 21:19:35. T5 reported stopping only its expired controller, no UAC launch or trace, and confirmed cleanup. T8 saw neither controller nor lease at 21:20:32. Test automatic cancellation separately. |

The T4 First Light context now uses the same [low-level guard](../../probe/machine_lease.py) through shutdown. Its Python file matched T8 by Git blob. T3 retains low-level ownership separately in the First Light subprocess supervisor and the native vendor worker. The [Windows interop test](../../qualification/interop.py) uses synthetic conditions and actual helper pipes. It does not invoke a sensor or authorize operation. The [comparison review](../../qualification/review.py) checks both arms, receipt reuse, setup and cleanup overlap and competing intervals reported elsewhere in the same session. An honest controller and external activity inventory remain necessary.

### T3 read-only checks

T8 checked closed [T3 controller](https://github.com/Kgray44/Astral-Forge/blob/22adce5/crates/gpu/cost.py) receipts with [gpu_windows.py](../../qualification/gpu_windows.py). Private files remain with T3. Match the UTC start and first 12 SHA-256 digits below. Completed cases shared all eight build hashes. T8 compared ordered monotonic times, T0 grants and releases, both reserve readings, First Light results, per-source discovery and sequence, quality totals and power states. Both display adapters stayed D0 and the NPU stayed D3 at every check in these completed cases. One source check used three samples. These are quality counts from the controller, without raw per-counter accuracy or individual identity proof.

| UTC start | Receipt | Result |
|---|---|---|
| 21:12:39 | `d78ce87804a7` | PnP preflight thermal hold. Excluded. |
| 21:20:43 | `e4bc5e49feb5` | PnP only, ten power checks, seven good fields per check. |
| 21:21:15 | `e0d375fb07e2` | Engines, 16 power checks. 174 good, 39 unavailable, three invalid. |
| 21:21:35 | `a00acc7a5b87` | DXGI, 16 power checks. 126 good. |
| 21:21:55 | `1fd52303de34` | NVML postflight contention. All samples excluded. |
| 21:24:16 | `01933e165d4b` | Separate NVML window, 16 power checks. 120 good, 294 unavailable, nine unsupported. |
| 21:24:36 | `0c7e6a2bcbed` | NVAPI preflight contention. No candidate. Excluded. |
| 21:25:44 | `4614aacedd75` | Separate NVAPI window, 16 power checks. 33 good, three unsupported. |
| 21:26:04 | `d118b8e3343c` | ADL, 16 power checks. 15 good, 24 unsupported. |

First Light used NVML separately before and after the candidate. No concurrent vendor comparison or sleeping-display experiment. T3 reported cleanup on each handoff. Unknown activity between PnP polls, external power and transient wakes remain unresolved. Do not treat these windows as repeated overhead comparisons.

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

### T4 functional pair after cooldown

After T3 released, [T4 at f2b5d80](https://github.com/Kgray44/Astral-Forge/blob/f2b5d80/probe/graphics_smoke.py) completed two separate 2 s v2 D3D9 checks under one controller and reported release at 21:27:48 UTC. No tuning or forced state changes. T8 verified the private completed manifests, surface hashes, nonoverlapping capture intervals, eight Governor checks per recording, observed session ownership, clean console exit and reported release. Both carried a process visibility warning. Another PresentMon session was reported and left untouched. Keep both trials outside performance and interference comparisons.

| Event SHA-256 prefix | Successful calls | PresentMon rows | Distinct CPUStartQPC matches | Unmatched trailing calls | Missing fields |
|---|---:|---:|---:|---:|---:|
| `69fb62d2aeed` | 58 | 53 | 53 | 5 | 213 |
| `12db3af0fde9` | 59 | 55 | 55 | 4 | 221 |

T8 compared each reported CPUStartQPC to a distinct ordered successful API call bracket using integer ticks, preserving the task lifetime. No missing interior matches. All rows reported positive display intervals. The nine trailing calls have no matched rows. This does not diagnose trace loss, prove display timing, or measure optical presentation. The [offline verifier](../../qualification/partial_frames.mjs) checked both closed tapes through T9 and matched 3,132 fields including all 434 missing entries. The raw streams alone correctly lack a completion marker. The original five partial captures are separate.

### Fusion review

[Native source](https://github.com/Kgray44/Astral-Forge/blob/bf9cf41/native/src/fusion.rs) links Phase 1, optional workers, Sentinel subscriptions and Echo. [Policy](https://github.com/Kgray44/Astral-Forge/blob/bf9cf41/native/src/observation.rs) reserves storage and leaves diagnostic and low-level activation gated. The initial host configures available worker fields. Compare T1 registration limits and actual subscriptions before enabling more groups. Confirm single-instance ownership across logins, sensor-owner exclusions and shutdown. A production import is insufficient to pass a journey.

The [first native build](https://github.com/Kgray44/Astral-Forge/actions/runs/49386517681/job/151998937422) failed with E0509 constructing Projection. The [fix](https://github.com/Kgray44/Astral-Forge/commit/beee11c) changes the initialization. Preserve this failed build outside performance comparisons. T8 independently exercised the [actual subscriber and history reader](https://github.com/Kgray44/Astral-Forge/blob/bf9cf41/ui/explorer/stream.ts) against PSAPI, Radeon, MemoryInfo and the private battery tape. All 23 original samples and stamps matched. Synthetic transport added 2 ms backlog and 1.25 ms transit. Tests verified adjusted age and nulls, rejected replayed cursors, announced two injected losses, tracked skips and drops, excluded changed original IDs from history and cleared old channels on run change. No native IPC or rendered timing claim.

The [beee11c run](https://github.com/Kgray44/Astral-Forge/actions/runs/49387699814/job/152003130367) passed native compilation but timed out waiting for 4,100 directory matches. Both fixtures used the same boot, task ID and creation ticks, which denote one device under canonical grouping. T9 assigns distinct task IDs. Keep this failed journey separate.

[Native ownership at d5b1616](https://github.com/Kgray44/Astral-Forge/blob/d5b1616/native/src/ownership.rs) checks membership in the named controller job and retains a handle to the existing qualification object for an enrolled child. Direct starts acquire the outer lease themselves. Both paths acquire a second observation guard. The controller sets kill-on-close before resuming its assigned child. Code inspection alone cannot establish cross-login cleanup or absence of competing old binaries. The [newer Fusion source](https://github.com/Kgray44/Astral-Forge/blob/e173764/native/src/fusion.rs) holds SM2 and direct drive polling, admits a battery path separately and disables duplicate core NVML. T8 retested the actual e173764 subscriber with synthetic cursor, adapter state, pause and stale transitions and the original recordings. This does not enroll the private SM2 source into production.

The [e173764 hosted job](https://github.com/Kgray44/Astral-Forge/actions/runs/49389489027/job/152009485109) passed native tests and the offline Explorer step. Its [bounded collector](https://github.com/Kgray44/Astral-Forge/blob/e173764/native/examples/hosted_collector.rs) used the production Engine. The initial Phase 1 → Sentinel path delivered observations. Echo suspended under its reserve, lease or capacity gate, with zero saved and 14 dropped. The UI connection was refused after the collector windows. Preserve the logs and exclude the entire comparison, including those windows. This demonstrates limited host wiring and explicit loss. It leaves durable operation, actual IPC performance and a full desktop journey open.

The [1e02c81 retry](https://github.com/Kgray44/Astral-Forge/actions/runs/49391031218/job/152014984209) saved zero, dropped 14 and timed out at a view transition. The separate tray step succeeded. Keep this comparison excluded in full.

T8 then rechecked all 6,305 observations from six tapes with the reader at 61ec4d1. An unwatched process-count channel held a latest value and zero plot points. Adding it to the watch list seeded one point. With the watch active before a fresh page, all five observations matched history. Eight separate malformed subscription updates were rejected. Following each rejection, the same reset used by Session cleared provider channels and restored a clean request. Replaying the original page restored the original stamps. Five independent changes to a prior epoch (run, boot, provider version, cadence and device anchor) each excluded the altered epoch while preserving the matching points. These are [offline reader checks](../../qualification/fusion.mjs) using synthetic transport. No native IPC corruption was attempted.

### Successful hosted path at 61ec4d1

T8 reviewed [the Windows job](https://github.com/Kgray44/Astral-Forge/actions/runs/49392764464/job/152021123692), [controller](https://github.com/Kgray44/Astral-Forge/blob/61ec4d1/probe/hosted_cost.py) and [WebView assertions](https://github.com/Kgray44/Astral-Forge/blob/61ec4d1/probe/smoke.js). In a separate tray journey a Windows available-memory gauge from Phase 1 went through Sentinel and Echo series IPC. WebView2 checked generation, run, sequence, both timestamps, quality and value for equality. This supports a scoped production path for Phase 1, T0, T7, T9 and T10 on hosted Windows. The smoke build used public assets and in-memory Echo. No claim for a durable install, T2 shared memory, T3 vendor calls or all provider registrations.

The [raw window receipt](qualification-t8-fusion.json) preserves all 18 six-second windows and four synthetic directory tiers. T8 recalculated all 24 mean and sample deviation pairs in the [published comparison](https://github.com/Kgray44/Astral-Forge/blob/ba2b677/docs/evidence/fusion-t10.md) from the job log. Three windows per state, 18 work units per window. Baseline had no target process. The isolated collector saved 27 batches with zero drops. The desktop reported 85 saved, zero dropped and zero faults before close. Spatial followed the static policy. All six visible static and flat windows reported 64 callbacks/s with p95 interval 15.7 ms. The host did not measure panel presentation.

| Windows process tree | Normalized CPU % | Endpoint RSS MiB |
|---|---:|---:|
| Collector with volatile Echo | 0.022 ± 0.038 | 20.22 ± 0.26 |
| Static | 0.629 ± 0.135 | 404.11 ± 12.27 |
| Flat | 0.586 ± 0.113 | 398.57 ± 5.98 |
| Minimized | 0.629 ± 0.321 | 409.69 ± 2.41 |
| Closed to tray | 0.065 ± 0.065 | 46.67 ± 1.00 |

Minimizing retained the WebView. The collector and closed modes were measured in separate blocks. Tree RSS may double count shared pages. Do not infer matched effects, physical device behavior, or long-run drift. The separate 100,000-descriptor fixture loaded the first page in 162 ms and the directory in 1,615 ms. It mounted 13 rows and delivered eight updates to the selected subscription in 1,890 ms. This is independent of the T8 64-active pipeline. The T10 owner also reported reopening 7,362 private observations with 155 nulls in five scratch stores. Treat this as source-owner evidence distinct from T8 reader replay.

The [ba2b677 job](https://github.com/Kgray44/Astral-Forge/actions/runs/49394533109/job/152027430381) independently completed 18 windows using emulated motion in the disposable comparison document. Three Spatial windows averaged 0.304 ± 0.164% normalized CPU and 457.32 ± 13.26 MiB RSS. Flat averaged 0.607 ± 0.038% and 452.75 ± 19.33 MiB. Minimized averaged 1.236 ± 0.172% and 445.66 ± 6.00 MiB. The high minimized CPU merits investigation. Do not pool this with the static job or infer a physical regression from these separate hosts.

The same job's ordinary [WebView journey](https://github.com/Kgray44/Astral-Forge/blob/ba2b677/probe/smoke.js) recorded `display-read` after Dormant and Engineering. T8 checked the actual success branch. The live Directory projection verified sequence and one item. On switching to Standard, a new run was required and the original display sample from the prior run matched Echo by value. This supports scoped T1 production integration for a hosted display snapshot. It does not verify other T1 workers or independent display accuracy.

### Independent Fusion restart and freshness

T8 ran [the native tests](https://github.com/Kgray44/Astral-Forge/blob/232e516/native/src/fusion/tests.rs) and [Explorer projection](https://github.com/Kgray44/Astral-Forge/blob/232e516/probe/fusion_replay.mjs) at 22:01 UTC. An earlier source check stopped before launch when the tests changed. The stable revision matched the owning team's binary digest and the checked-out source inputs. The 232e516 change above bb62571 affected two test files only. See [aggregate receipt](qualification-t8-restart.json) and [reproduction](../../qualification/README.md#offline-fusion-restart).

The 30 regular tests passed. T8 then ran the three opt-in tests separately. Public tapes used memory. Each private input used its own 16 MiB schema 3 Echo store on D and was read again after close. Source digests matched before and after. Each enrolled child exited and its scratch directory was empty after the test. T8 preserved the summary separately. No collector, trace, consent prompt or desktop activation.

| Private inputs | Batches | Samples | Nulls | Final cached IDs across inputs | Newly hidden by silence |
|---|---:|---:|---:|---:|---:|
| Phase 1 × 3 | 20 | 1,080 | 155 | 162 | 150 |
| Battery × 1 | 1 | 8 | 1 | 8 | 7 |
| SM2 × 2 | 12 | 6,282 | 0 | 2,792 | 698 |
| PresentMon × 2 | 108 | 3,132 | 434 | 58 | 50 |
| Total | 141 | 10,502 | 590 | 3,020 | 905 |

Phase 1 A was previously reported aborted. B and C have interruption markers. All three remain excluded from completed comparisons. Their retained frames each crossed two catalog epochs. The separate public recordings added 11 batches, 15 observations and two nulls.

T8 rebuilt the last value per ID using the acquisition time, gap and descriptor horizon. At the last SM2 tick each tape still had 1,396 cached IDs. Only 349 had a current value. After advancing the recording clock past all horizons, T0 and T9 agreed on age, quality and hidden values. The original historical observations remained readable. These checks establish simulated silence handling. Live producer loss and physical thermal response remain open.

The native worker fixture also delivered a valid final batch before requesting rediscovery. The host withdrew that provider, preserved Core and returned a new generation with a gap. The trace reservation test kept the graphics exclusion through cancellation and released it only after owner cleanup. This exercised control flow without starting a trace.

The [separate Windows job at bb62571](https://github.com/Kgray44/Astral-Forge/actions/runs/49400667333/job/152049270416) logged 85 saved in memory, zero dropped and zero faults. T8 recomputed all 18 complete six-second windows. Mean normalized process-tree CPU ± sample standard deviation was 0.087 ± 0.038% for the collector, 0.477 ± 0.135% for emulated Spatial and 0.672 ± 0.328% minimized. Three repetitions per view on hosted Windows leave the minimized difference unresolved. Do not pool with the earlier static run.

### AERO desktop candidate held

**Frozen candidate.** At 22:30 UTC T8 independently matched the 8043907 desktop to [controller 6695135](https://github.com/Kgray44/Astral-Forge/commit/6695135), now included in [5e141f6](https://github.com/Kgray44/Astral-Forge/commit/5e141f6) with T8 d43e53d. The passive comparison uses the full replacement controller receipt SHA-256 `bd704d931a833fef174eba9e29df70f9f981e351b1eccbe3c7f270395b4998aa` with manifest `a0c459d9159339672a67d68ba87dcc76076d2d9225c2b66bd42ca835af7e5b73`. All seven x64 files and 17 inputs matched. Only native_check.py changed among the eight controller inputs. All 40 controller tests passed offline. ReserveGuard again denied the 768 MiB C and 256 MiB D desktop estimate at 22:40:22 UTC with 32,630,280,192 and 81,104,527,360 bytes free. The desktop stayed closed.

**Release ordering.** T8 reproduced early completion at 4e214ce. The offline reader already considered a matched fixture complete before release of the outer lease. The [independent test](../../qualification/test_publication.py) now passes a valid numerical match through both the frozen controller and replay reader. It checks eligibility inside both release paths and before final rename. The synthetic results below do not qualify any private attempt.

| Outcome | Files at exit | Reader sees completed comparison |
|---|---|---|
| Cancellation, sensor close failure, final conflict or inner release failure | interrupted.txt | No |
| Outer release failure or failed final rename | pending.txt and interrupted.txt | No |
| Clean release and rename | complete.txt | Yes |

All three earlier Phase 1 recordings lacked a completion marker. One also lacked the reference recording. None contributes to completed benchmark results.

**Combined hosted rerun.** The [Windows](https://github.com/Kgray44/Astral-Forge/actions/runs/49409501145/job/152080595934) and [Linux](https://github.com/Kgray44/Astral-Forge/actions/runs/49409501145/job/152080596594) qualification jobs on 5e141f6 matched the [pressure and retention receipt](qualification-t8-fanout.json) across all eight pressure checks and 45 subscription trials per host. The [desktop job](https://github.com/Kgray44/Astral-Forge/actions/runs/49409501194/job/152080596623) passed display read, ETW denial, reconnection and tray checks with volatile history reporting 85 saved, zero drops and zero faults. T8 recomputed mean ± sample SD over three six-second windows per mode. All 18 completed 18 work units each. Spatial used emulated rendering. Summed RSS can count shared pages more than once. Keep these results separate from earlier jobs and from the three additional groups of Explorer checks.

| Mode | Normalized tree CPU % | Summed RSS MiB |
|---|---:|---:|
| Baseline | 0.000 ± 0.000 | 0.000 ± 0.000 |
| Collector | 0.022 ± 0.038 | 20.301 ± 0.241 |
| Spatial | 0.152 ± 0.099 | 452.836 ± 11.438 |
| Flat | 0.282 ± 0.321 | 448.272 ± 19.132 |
| Minimized | 0.217 ± 0.075 | 445.686 ± 8.454 |
| Closed | 0.043 ± 0.038 | 46.383 ± 0.539 |

#### Superseded 4e214ce controller

At 22:16 UTC T8 verified the [8043907 Standard debug package](https://github.com/Kgray44/Astral-Forge/commit/8043907) with controller 4e214ce. The [907bbb1 T10 branch](https://github.com/Kgray44/Astral-Forge/commit/907bbb1) contains 864abc9 from T8. Both PRs remain open against main. Neither the on-disk candidate nor its separate controller receipt implies a merge.

The private desktop manifest SHA-256 is `a0c459d9159339672a67d68ba87dcc76076d2d9225c2b66bd42ca835af7e5b73`. The linked controller receipt SHA-256 is `38afdba8c6a2e38456010e60cc4b1bd3668ff7f87f63132772f00197345540eb`. The overlay changes native_check.py and sensors.py and adds sensor_owners.py. Verified all seven x64 executables against their build outputs and all 17 inputs against 14 Git blobs and three built frontend assets. All 38 controller tests passed in a separate offline slot, including T4's Governor pipe with simulated reserve withdrawal, shared sensor exclusions and conflict at final shutdown. The earlier 8043907 controller passed 37 tests before the owner-list and postflight changes. These checks did not open a sensor or the desktop.

ReserveGuard rejected the 768 MiB C and 256 MiB D request at 22:11:50 UTC. Free bytes were 32,649,576,448 and 81,104,535,552 respectively. No physical admission.

#### Previous package and controller correction

**Controller correction.** The [Windows run at 5247828](https://github.com/Kgray44/Astral-Forge/actions/runs/49399260948/job/152044293363) failed before desktop measurement. Two interrupted attempts shared a timestamp and the second directory creation failed. [bb62571](https://github.com/Kgray44/Astral-Forge/commit/bb62571) added atomic allocation and a frozen-clock regression. T8 independently checked the superseding controller receipt SHA-256 `771094fc59d77f3d622897bad99c4a25bc703615047b8922931bbd72126a18cf` and all seven control inputs. Only native_check.py changed in the manifest inputs. All seven executable hashes still matched. The 18 admission, cost and pairing tests passed locally with bb62571 and this branch's First Light modules. These isolated tests give no launch approval.

At 21:39 UTC T8 independently matched the superseding [42c1e2d development package](https://github.com/Kgray44/Astral-Forge/commit/42c1e2d) to manifest SHA-256 `1a852c3c8c431d47844fd99c1b67ad254967e0552b9f9d6fdbcdad5f826d04b3`. Verified seven x64 PE files, 13 Git inputs including the controller and three built frontend files. Standard, public plain, no smoke. No executable launched. [5247828](https://github.com/Kgray44/Astral-Forge/blob/5247828/docs/evidence/fusion-t10.md) changes only the evidence and operations documents. It includes #18 on main and #17 on T10. The T10 team reports 10,494 observations with 589 nulls across seven private schema 3 reopen tests. This is separate from T8's independent recording checks. At 21:40:41 UTC ReserveGuard denied the same 768 MiB C and 256 MiB D request with 32,623,058,944 and 81,182,572,544 bytes free. Neither file verification nor a released lock admits the desktop.

#### Earlier candidate and controller

T8 independently checked the private Standard candidate [c1f5f8a](https://github.com/Kgray44/Astral-Forge/commit/c1f5f8a). Manifest SHA-256 `9d05301c1cb77a34ac5f2c7619c027270a0218081dce6633f0ae9c00afec800b`. All seven staged files had x64 PE headers and matched their recorded hashes. Eight committed inputs matched the Git blobs and three generated frontend files matched the T10 output. This establishes file identity only. It is a debug build with public plain assets and smoke disabled.

The [revised controller](https://github.com/Kgray44/Astral-Forge/blob/1627774/probe/native_check.py) supersedes the build-time controller only. T8 matched all seven control files at 1627774 and the linked desktop manifest against the private controller receipt SHA-256 `d49eb93abac604c8ad26d7468785324504500b7a0e8f97fa1cb159722b65b3da`. It now acquires the outer lease before preflight and directory creation, then holds the inner low-level lease through sensor cleanup.

Both controllers budget 805,306,368 bytes on C and 268,435,456 on D. Windows PowerShell ReserveGuard denied this request at 21:24:26 UTC with 32,627,965,952 and 81,266,774,016 bytes free respectively. C had 415,711,232 bytes above the floor. No launch. Retain both reserves, independent thermal clearance and low-level sensor exclusion. The storage check governs participating writers only. Other applications, cloud jobs and existing writers remain outside its control.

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

The [Windows job at 4c17177](https://github.com/Kgray44/Astral-Forge/actions/runs/49399943868/job/152046702674) failed T2's fixed PowerShell exit-code fixture at 138c703. The supervisor returned Timeout where the test required Denied. It checks the eight-second deadline before inspecting child status. The log cannot distinguish a late supervisor from a slow child. The isolated shared-map loss and reconnect test passed. Neither test used a live sensor. Preserve this failed job outside completed comparisons, retaining the original timeout and assertion. The [Linux job](https://github.com/Kgray44/Astral-Forge/actions/runs/49399943868/job/152046702019) passed independently.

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

### Immediate loss at the desktop limits

**Four full synthetic catalogs exposed loss before the first read.** [Windows](https://github.com/Kgray44/Astral-Forge/actions/runs/49406841610/job/152071180839) and [Linux](https://github.com/Kgray44/Astral-Forge/actions/runs/49406841610/job/152071179860) at 864abc9 agreed on every pressure row and every retained count. The [receipt](qualification-t8-fanout.json) keeps four ticks per case and separate timing triples in repetition order. Both jobs finished. No physical provider participated.

The [desktop](https://github.com/Kgray44/Astral-Forge/blob/ef785aa/native/src/fusion.rs) uses a 96-batch, 12 MiB Hub and eight scheduled jobs. It calls `record(cursor)` after Runtime returns a vector of commit results. The [Hub](../../crates/sentinel/src/hub.rs) charges the serialized catalog and batch together for each record. At 32,768 descriptors four providers each exposed 8,192 descriptors and subscribed to 16. At 0 and 1 s, four committed together. The first cursor was gone at return both times, despite zero scheduler drops. The subscriber draining after every tick reported exactly those two missing batches. At 0.5 and 1.5 s only two providers were due, with no immediate eviction.

The lab continues after a missing cursor to account for every request. The desktop could stop that dispatch at the first unavailable record. These are counts at the Runtime boundary. The current host permits only PnP and battery platform together on this path. Core and explicit Windows reads retrieve their own records separately. No failure demonstrated on that live set. Recheck aggregate bytes before allowing new simultaneous sources. A per-provider cap and a zero scheduler-drop counter do not establish delivery.

| Descriptors | Jobs | MiB | Dropped before dispatch | Evicted observations | Read immediately | IDs with full cadence | Late reader lost / committed batches |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 8,192 | 8 | 12 | 0 | 0 | 192 | 64 | 1 / 4 |
| 20,000 | 8 | 12 | 0 | 0 | 192 | 64 | 6 / 10 |
| 32,768 | 8 | 12 | 0 | 32 | 160 | 48 | 9 / 12 |
| 65,536 | 8 | 12 | 0 | 96 | 96 | 24 | 21 / 24 |
| 100,000 | 8 | 12 | 49 | 85 | 58 | 0 | 27 / 30 |
| 100,000 | 8 | 64 | 49 | 0 | 143 | 15 | 10 / 30 |
| 100,000 | 32 | 12 | 0 | 138 | 54 | 15 | 37 / 40 |
| 100,000 | 32 | 64 | 0 | 0 | 192 | 64 | 20 / 40 |

Each row requests 192 observations for 64 IDs. Evicted observation counts follow the full-request commit contract. Late reader losses are a second view of history and cannot be added to the other losses. With 100,000 descriptors and the same byte limit, a larger job queue alone delivered **fewer** observations to this reader. No production limit was raised.

#### Independent subscription widths

The [wider lab](../../qualification/README.md#catalog-size-and-subscriptions) used a 64-batch, 64 MiB Hub and 32 jobs. All 45 trials per platform passed the per-ID schedule, exact Echo readback and directory projection. Across all five tiers 16, 64 and 256 subscriptions delivered 48, 192 and 768 observations respectively in two virtual seconds. Half requested 1 Hz and half 2 Hz. At 100,000 the catalog payload stayed at 40,560,899 bytes. Page payloads grew from 11,706 to 27,492 to 87,909 bytes. The late reader retained 20 batches at all three widths, containing 26, 96 and 384 observations spanning 1, 0.5 and 0.5 seconds.

Median milliseconds per 100,000-descriptor trial, three repetitions per host and width. Dispatch covers four ticks. Pipe columns exclude encoding. Directory is frontend model load. The whole recording view remains limited to 8,192. Never add stage medians to estimate end-to-end delay.

| Host | Active | Discovery | Dispatch | Subscribe | Append | Query | Catalog pipe | Page pipe | Directory |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Windows | 16 | 547.302 | 4.276 | 0.026 | 363.049 | 271.669 | 66.028 | 0.392 | 311.396 |
| Windows | 64 | 543.294 | 4.855 | 0.057 | 372.611 | 277.128 | 62.810 | 0.450 | 309.632 |
| Windows | 256 | 541.669 | 6.789 | 0.160 | 357.443 | 268.848 | 66.890 | 0.523 | 306.335 |
| Linux | 16 | 266.591 | 1.384 | 0.015 | 165.812 | 137.367 | 36.015 | 0.350 | 226.283 |
| Linux | 64 | 262.701 | 1.555 | 0.029 | 168.551 | 137.785 | 36.408 | 0.376 | 214.223 |
| Linux | 256 | 263.481 | 4.322 | 0.092 | 166.874 | 136.002 | 34.717 | 2.721 | 219.024 |

The separate [hosted Windows desktop at ef785aa](https://github.com/Kgray44/Astral-Forge/actions/runs/49405816347/job/152067589630) completed 18 six-second comparison windows, each with 18 work units. T8 recomputed normalized tree CPU mean ± sample SD. Collector used 0.065 ± 0.065%, Spatial 0.824 ± 0.150%, minimized 1.280 ± 0.488% and closed 0.087 ± 0.099%. Volatile desktop history reported 85 saved, no drops or faults. The elevated minimized mean warrants a separate controlled investigation. Keep the distinct background and Explorer checks outside these 18 windows.

### Earlier discovery through 100,000 series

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

#### Schema 3 on main

[Echo #18](echo-retention.md) changed storage and recovery. T8 recomputed the results from [four paired cases](echo-retention/default.jsonl), [30 traffic cases](echo-retention/traffic.jsonl) and [one repeated expiry](echo-retention/cycle.json) with [consumers.py](../../qualification/consumers.py). At 10,000 active slots with a 2 MiB cache, three accelerated cases and one paced minute per version yielded the results below. The denominators vary because the readers looped concurrently. Keep the baseline deadline misses visible. Do not pool these with the earlier #15 repeat.

| Store | Read timeouts / attempts | Late paced ticks | Closed paced bytes | Summaries / CRC |
|---|---:|---:|---:|---:|
| Schema 2 | 50 / 5,462 | 2 | 20,717,568 | 49,100 / 2107485759 |
| Schema 3 | 0 / 4,998 | 0 | 6,832,128 | 49,100 / 2107485759 |

The separate 12 MiB cache traffic set matched the older input counts and byte lengths at 1,000, 5,000 and 10,000 active slots. Its 21 file trials recorded 16,308 successful reads, no timeouts, a recovered marker after exit 23, matching retained counts and no surviving sidecars on clean close. The 240 simulated seconds in the expiry case recorded 1,320 reads, 755,744 committed observations and 14 retired streams. The last two checkpoints each used 9,879,552 bytes with 5,275 frames and 69,100 summaries. No multi-day, device or power-loss inference. The [native archive at 5247828](https://github.com/Kgray44/Astral-Forge/blob/5247828/native/src/archive.rs) still queues reads through the writer. Measure that wait separately.

#### Earlier storage and display measurements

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

Windows PowerShell ReserveGuard checked separate 32,212,254,720-byte floors. Most local estimates were 16–64 MiB on C for small operations and up to 512 MiB per bounded single-job offline build or combined staging step, zero on D. The separate 22:01 UTC offline replay used a 64 MiB C and 2 GiB D estimate with 32,652,222,464 and 81,182,482,432 bytes available respectively. It did not change the desktop budget. Monitoring cannot enforce a quota against external applications, cloud tasks or previously started processes.
