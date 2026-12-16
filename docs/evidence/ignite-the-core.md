# Ignite the Core · verification ledger

**IN_PROGRESS** · [Desktop integration #32](https://github.com/Kgray44/Astral-Forge/pull/32) landed on `main` at `c85ca8d`. The initial [Phase 1 draft](https://github.com/Kgray44/Astral-Forge/pull/3) and [Phase 0 evidence](first-light.md) document earlier milestones. Owner visual acceptance is recorded separately from hardware performance and recovery.

## Hardware and hosted checks · 2026-12-16

**The real restart check passed.** The tests of the licensed laptop app and public Windows build below establish different parts of that result. Physical performance, safety margins and recovery remain open.

| Check | What the evidence supports | What remains |
|---|---|---|
| Faults | The [full attempt](etw-uac-t5.md#attended-faults-attribution-on-december-16-2026) exceeded the callback budget and dropped 2,018 selected events. The [narrower check](etw-uac-t5.md#attended-page-fault-check-on-december-16-2026) decoded 190 page faults without reported loss. | **Eight of nine.** The shell check failed on that attempt. The [replacement inventory](etw-uac-t5.md#windows-inventory-and-full-worker-checks-on-december-16) passed separately on the laptop. Full coverage requires a clean run with allocation and free events enabled, fewer than 131,072 callbacks and no loss. |
| Physical safeguards | The [Windows watchdog drill](https://github.com/Kgray44/Astral-Forge/pull/49) on the laptop stopped five separate sleeping children and verified empty jobs. The injected conditions were a slow read, missing zone, thermal hold, loss of AC and wrong GPU. Parent-observed row-to-exit times were 3.224–3.997 ms. | The row-to-exit interval excludes sensor publication, polling and detection delay. Each condition ran once. No upper bound or OEM thermal margin follows from these times. |
| Native compositor | A [hosted WebView2 check](https://github.com/Kgray44/Astral-Forge/actions/runs/49722639960/job/153169643983) linked 1,110 of 1,110 renderer submissions to surface aggregation, buffer swap and acknowledgment over 20 seconds. | This measures the software path. The presenting swap chain, actual scanout and matched laptop pacing still require independent evidence. |
| On-disk overhead | A [Windows Server 2022 comparison](https://github.com/Kgray44/Astral-Forge/actions/runs/49640707229/job/152886529747) alternated idle and standalone Standard Core in three pairs. Mean endpoint working set was 17.89 MiB. Windows recorded about 201.78 million process cycles per active interval (sample SD 9.61 million). | The process CPU time counter showed no increase. System busy time changed by +0.156 percentage points with sample SD 0.353. These data cannot establish a laptop CPU cost or energy use. |

### Keyboard and desktop checks

The [public Windows run](https://github.com/Kgray44/Astral-Forge/actions/runs/49849070293/job/153603077448) exercised keyboard navigation in the production interface with a synthetic feed. Tab and Shift+Tab moved focus through Astral and Emberwild. Escape returned focus to the gallery opener. The test also checked selection across Core, Atlas, Signals and History. It ran at 1440 × 900 at scale 1 and 1028 × 780 at scale 1.5 with forced colors. Both runs used reduced motion. Screen reader behavior and physical display performance remain open.

The hosted harness checks the window owner and requires two identical reads. The [title reader](../../probe/emberwild_titles.py) validates the types and number of fields before the harness accepts a report. Of 158 compared Core records, two carried gap markers. One marked the initial sample and one marked a new generation. Echo reported 160 saves, zero drops and zero faults. The earlier malformed title still has no established cause.

### Source and packaging review at the full Faults revision

At [64603ae1](https://github.com/Kgray44/Astral-Forge/commit/64603ae1c68a746dd2ca6a8e3bbeb853371285ad), the 11 Cargo locks contained 426 distinct external identities. All 426 checksums, all 76 npm identities with their integrity values and declared license expressions, and all five direct Python pins matched the [source inventory](../../qualification/licenses.json). Its remaining nine records cover five historical Rust versions and four Python transitives. The Python version pins lack artifact hashes.

The private preview keeps the licensed components separate from public source. The [React Bits Pro terms](https://pro.reactbits.dev/license) distinguish use in an application from sharing a reusable component collection. Public distribution still needs a review of the actual bundled files, fonts, media, notices, runtime and installer. The source audit does not clear an installer.

The separate Emberwild desktop build stopped during compilation when available physical memory entered the proactive stop range above 6,144 and at or below 6,400 MiB. The supervisor closed the owned job and the independent check found no remaining worker. The 427 source inputs, 11 assets and 668 cache inputs were unchanged. No licensed desktop package resulted. Keep the previous restart and suspension evidence attached to its original builds.

### Private frontend and dependency checks

On December 16 the private build reproduced all nine files from the earlier licensed `1b5154c` frontend. The [`c19d6c6` revision](https://github.com/Kgray44/Astral-Forge/commit/c19d6c6f7de1d471b7b70987bdc2a33ebfa14a89) passed TypeScript and all 67 frontend tests. A separate reader verified the 134 tracked inputs and all nine output hashes. Only the JavaScript bundle changed from either `1b5154c` or `0546283`. During the first offline native build of that revision, the process observer reported Windows error 87. The call site and cause were unresolved. Windows recorded 97 lifetime job associations and zero active processes at closure. Independent inspection found 49 compiler artifacts and no executable or completed build. This attempt remains excluded.

[The subsequent diagnostic change](https://github.com/Kgray44/Astral-Forge/pull/57) changes the Explorer approval text and the tracing worker. Its [Windows tests](https://github.com/Kgray44/Astral-Forge/actions/runs/49807864442/job/153456725607) passed 53 library and three CLI tests. The opt-in logger test was skipped. The private web build at [`29b9c74`](https://github.com/Kgray44/Astral-Forge/commit/29b9c74ce3980c73181be6029c50dfbba0e5b492) reproduced the earlier `1b5154c` and `c19d6c6` asset sets, passed TypeScript and all 67 tests, then changed only the JavaScript bundle. The revised frontend explains the scope of the one-time check and warns that an older installed service can include virtual allocation. This verifies the web build only.

All 431 distinct external Cargo identities across 11 locks, 76 npm identities and five direct Python pins matched the [source inventory](../../qualification/LICENSES.md). The npm declarations matched as well. The other four inventory entries describe previously observed Python dependencies. The build used 32 installed npm packages. These checks leave the actual binary notices and distribution review separate.

### Laptop suspension check

**The licensed Standard desktop suspended the scene while collection continued.** This was a functional test of [the 1b5154c desktop](https://github.com/Kgray44/Astral-Forge/pull/35) on the AERO X16. The visible scene had two moving cloud layers and a live memory reading. After the native suspension event, the app reported a minimized window and suspended rendering. The scene had no canvas or running cloud animation at both the initial and final checks. Repeated Windows checks found the same window minimized throughout a 4,094 ms interval measured with GetTickCount64. The browser reported `document.hidden === false`. The evidence covers the application’s response to minimization only.

The controller selected Exit from the same process’s tray menu while the main window remained minimized. The process exited normally, its job emptied and both controller cleanup checks passed. An additional independent trace inventory returned `0x80071068`. A separate full shutdown check subsequently succeeded with no conflicting traces, remaining workers, locks or database side files.

Two readers checked the same sealed record and immutable copy of the closed Echo database. The independent reader first expected the initial schema, then repeated the check against the [migrated schema](https://github.com/Kgray44/Astral-Forge/blob/1b5154c4f28e38e5e9e29dd7e706498eedcef09a/crates/echo/src/store.rs) without modifying the copy. Both readers verified database integrity, record checksums and the original displayed memory value. They identified the minimized snapshot by its run, sequence and both timestamps. Six consecutive Core batches shared the same run and generation with no gap. Three consecutive acquisition starts fell more than 150 ms inside both edges of the minimized interval on both uptime and UTC clocks. The readings survived shutdown. The test did not establish when the readings reached disk, the scene’s presentation cost, its GPU workload or energy use.

**Restoration is unresolved.** Four separate recovery attempts are excluded. The first stopped at a combined guard after restore was requested. The next detected another suspension while returning to the foreground. An operator activity check stopped the third before restore. The fourth recorded two transitional suspension signals before a stable visible endpoint could be verified. The successful minimize-only test exited directly from the tray and never requested restoration.

### Hosted native measurement

The compositor trial used the public Standard Core desktop, real disk-backed Echo, no optional worker and a dedicated WebView2 profile. The hosted smoke feature supported supervised shutdown. The scene used the public frontend with original IPC and no injected smoke driver. Playwright set preferences in an isolated profile, observed the scene and placed the timing marks. The globe reported WebGL ready at 1028 × 780, DPR 1, with compact mode off. The foreground and process checks passed at both endpoints. The active scene observer reported no interruption. Echo’s saved count increased by 20 between checkpoints, the app exited normally, its job emptied and the closed file passed SQLite integrity checks.

| Spacing in milliseconds | Median | p95 | Maximum |
|---|---:|---:|---:|
| Submissions | 17.583 | 29.689 | 49.693 |
| Matched acknowledgments | 17.625 | 21.696 | 30.492 |

The clock mapping bound was 996 µs under the common-rate assumption. Each row describes a separate distribution of adjacent intervals. Subtracting the percentiles would not give frame latency. Earlier attempts that missed a field name or a tray popup are excluded.

### Hosted recovery and overhead on the same desktop revision

On [the #53 test merge](https://github.com/Kgray44/Astral-Forge/actions/runs/49736831944/job/153215847456), the public compact scene recovered three times after minimization. Each cycle recorded four suspend and four restore notifications. Windows accepted one foreground request per cycle from the test's second window. The original desktop regained focus, showed data newer than a fresh native snapshot and resumed motion. The document reported visible at every minimized acknowledgment. These were assisted restores on a hosted worker. The licensed laptop attempts above remain excluded.

The [merged job](https://github.com/Kgray44/Astral-Forge/actions/runs/49739101337/job/153223235644) used the same source tree to compare resource use with public assets and in-memory Echo. The test measured three six-second windows per mode, with 18 reference compile units per window. Each table entry gives the mean and sample standard deviation. CPU is normalized to the host's logical processor count. Memory is summed process working set at the end of each window and may count shared pages more than once.

| Mode | Process tree CPU (%) | Endpoint RSS (MiB) |
|---|---:|---:|
| Collector alone | 0.087 ± 0.038 | 20.59 ± 0.27 |
| Spatial | 1.518 ± 0.150 | 497.68 ± 14.37 |
| Flat | 0.542 ± 0.164 | 476.16 ± 22.91 |
| Minimized | 0.759 ± 0.334 | 472.43 ± 8.01 |
| Window closed | 0.152 ± 0.099 | 48.00 ± 0.35 |

Only Spatial, Flat and Minimized rotated together. The three minimized measurements began after verified suspension and a separate settling period. Acknowledgments took 56, 58 and 57 ms. [Replaying the public events](../../qualification/README.md#hosted-windows-cost-log) gave minimized minus Spatial CPU differences of −0.390, −1.301 and −0.585 percentage points, mean −0.759 with sample SD 0.480. The same comparison in [the pre-merge job](https://github.com/Kgray44/Astral-Forge/actions/runs/49736832202/job/153215881057) gave +0.195, −0.781 and −0.195 points. Both jobs used the emulated motion policy. The size and even the sign of the difference varied. These results do not establish a guaranteed saving or identify how much of the CPU time went to rendering.

Both jobs also compared the isolated Standard Core tray process against pause with the window closed. Across three alternating pairs, collection added 0.077 percentage points of CPU (sample SD 0.033) on the merged job and 0.104 (SD 0.011) before merge. These comparisons exclude optional workers and disk-backed history.

### Residual renderer activity while minimized

In the [Windows Server 2022 job at 484112aa](https://github.com/Kgray44/Astral-Forge/actions/runs/49748470119/job/153253753272), the public Standard desktop used WebView2 131.0.2903.86 at 1028 × 780, DPR 1. The [first 20 seconds](https://github.com/Kgray44/Astral-Forge/pull/54) linked all 1,276 selected renderer submissions to compositor acknowledgments. Submission spacing had median 14.984 ms, p95 25.131 ms and maximum 33.878 ms. Acknowledgment spacing had median 15.098 ms, p95 19.886 ms and maximum 26.061 ms. Neither measures scanout or input latency.

The same desktop then ran three separate minimize and restore cycles. Each cell counts submissions from its original renderer during the three seconds beginning 500 ms after the corresponding start mark. Each hold lasted at least four seconds. The largest observed gap spanning adjacent native state checks was 132.91 ms. Every cycle used one moving cloud layer in both visible windows and one accepted foreground request on restore.

| Cycle | Visible | Minimized | Restored |
|---|---:|---:|---:|
| 1 | 169 | 3 | 188 |
| 2 | 191 | 3 | 192 |
| 3 | 192 | 3 | 192 |

At each minimized acknowledgment, the document reported visible, the app had removed the canvas and cloud motion had stopped. Core sampling advanced. The six within-window intervals between minimized submissions ranged from 972.553 to 1,021.432 ms. The trace identifies residual submissions without identifying the cause. The app exited cleanly, its process group emptied and the closed Echo file passed integrity checks. Counts cannot establish GPU sleep, battery drain or licensed laptop behavior.

Two earlier attempts remain excluded. The [first reader](https://github.com/Kgray44/Astral-Forge/actions/runs/49746160506/job/153246190980) stopped on a missing pipeline payload. The [next attempt](https://github.com/Kgray44/Astral-Forge/actions/runs/49747239251/job/153249729330) lost scene verification in the first cycle and could not confirm shutdown. The revised reader checks flow records separately and closes the trace stream on observation errors.

### Chart freshness while suspended

[The updated desktop](https://github.com/Kgray44/Astral-Forge/pull/55) shows the Core batch time in UTC while the application view is suspended. A changing relative age would otherwise update the same label every second. The polling interval, stale-data checks and collector stayed unchanged.

A [separate hosted run](https://github.com/Kgray44/Astral-Forge/actions/runs/49751311696/job/153263166954) used the same measurement controller, WebView version, viewport and compact policy. In each of three cycles it counted 192 submissions while visible, **one while minimized** and 192 after restore, over three seconds per state. All three restores used an accepted foreground request. The document reported visible at each minimized acknowledgment. Core sampling advanced, the job emptied after normal exit and the closed database passed integrity checks. One submission gives no spacing estimate. Its cause remains unknown.

The initial 20-second comparison linked all 1,280 selected submissions to compositor acknowledgments. Submission spacing had median 15.626 ms, p95 24.727 ms and maximum 26.621 ms. Acknowledgment spacing had median 15.518 ms, p95 19.786 ms and maximum 25.650 ms.

The [test merge](https://github.com/Kgray44/Astral-Forge/actions/runs/49751311606/job/153263166412) and [main](https://github.com/Kgray44/Astral-Forge/actions/runs/49753935423/job/153271918797) had identical source trees. Their in-memory comparisons recorded markedly different Spatial CPU means of 8.046% and 3.165% (sample SD 5.038 and 0.457 percentage points). Minimized means were 0.824% and 0.716% (SD 0.418 and 0.284). Each mean covers three six-second observations with emulated motion. These separate hosts cannot isolate the effect of the change on CPU, energy or laptop performance. Both general jobs held their disk-backed Dashboard checks for lack of capacity.

The [dedicated Windows Server 2022 job for #56](https://github.com/Kgray44/Astral-Forge/actions/runs/49757045072/job/153282335386) had enough free space. A second process displayed the first process’s exact Dashboard point as a prior reading alongside a new live run. Both processes exited normally and left empty jobs. Each closed Echo file passed integrity checks. This public smoke build used the same WebView profile across launches. The two earlier capacity holds remain excluded.

### Dependency review

At [d93ed4af](https://github.com/Kgray44/Astral-Forge/tree/d93ed4afc756e903cfc3be0f906e203d6f84af70), all 431 external Cargo identities across eleven lockfiles, 76 npm identities and five direct Python pins matched the [reviewed source inventory](../../qualification/licenses.json). The other four entries cover Python transitives. Cargo checksums and npm integrity values were compared. Python pins have no artifact hashes. The dependency manifests, locks and public artwork matched the [licensed desktop inputs](https://github.com/Kgray44/Astral-Forge/tree/1b5154c4f28e38e5e9e29dd7e706498eedcef09a). Changes to native code require a fresh package comparison before shipping. Through [the #53 merge](https://github.com/Kgray44/Astral-Forge/tree/054628315df85dc8f82db9ce321e745f7529afdf), the dependency locks, manifests, inventory and artwork stayed unchanged. All 76 npm license expressions matched the lockfile. No installer or vendor binary is cleared for public distribution here.

### What blocks the physical comparison

The [matched measurements](../operations/qualification-t10.md#matched-performance-measurements) need an identified temperature source, a defensible age bound for each critical reading and enough thermal margin for the observed response time. A shared publisher tick cannot establish when each field changed. The [battery comparison](qualification-t8-sessions.md) still needs matched discharge intervals and an independent calibrated reference. The [GPU sleep study](gpu-d3-safety-t3.md) needs a safety source that can monitor the correct adapter without waking it. Prior D0 samples only describe the states observed at those checks.

The [acceptance matrix](../../qualification/acceptance.json) records the disposition of proposals through #63. The owner approved the [telemetry program](https://github.com/Kgray44/Astral-Forge/pull/4). [Emberwild](emberwild.md) merged separately after the worker update. The earlier visual acceptance applies to the presentation reviewed at the time.

[The worker update](https://github.com/Kgray44/Astral-Forge/pull/59) aligned four standalone locks with the desktop’s serde_json 1.0.157 and Serde 1.0.230. The 11 Rust locks then contained 426 distinct external identities, all covered by the existing inventory. All 17 hosted checks passed before and after merge. The 134 frontend inputs matched the licensed 29b9c74 build exactly. An independent review verified all nine original assets and the separate equivalence record. This finding applies to 03cf8c35 and excludes the later Emberwild changes.

## What survived a restart · 2026-12-15

The [Windows Server 2022 test](https://github.com/Kgray44/Astral-Forge/actions/runs/49613201712/job/152787886833) in [#41](https://github.com/Kgray44/Astral-Forge/pull/41) followed a single **Available** memory reading from Live to Prior session. The second process had a new start time and a different collection run. The test checked the visible local time, microsecond remainder, quality, value and unit against the selected reading. It also checked the original typed sample and source identity. Both processes shut down, both process groups emptied and both closed Echo files passed SQLite integrity checks.

This public test used a disk-backed store and a test-only exit handler. It did not independently decode the row in both closed files. The [separate Windows smoke test](https://github.com/Kgray44/Astral-Forge/actions/runs/49613201712/job/152787940988) exercised tray behavior and in-memory replay. Its disk check stopped before launch because the system drive lacked space.

On the reference laptop the licensed Standard desktop at `1b5154c` displayed an **Available** reading in Signals → Dashboard. The verifier froze its identity and queried a one-microsecond window ending at the original receipt timestamp. It waited only on a nontruncated empty result. The eighth check matched. After a normal tray exit and independent cleanup, two readers found exactly one matching sample in the closed copy. They checked the database identity, integrity and record checksum, then compared the provider, device, descriptor, generation, sequence, timestamps, gap, quality and value. No screenshots, video or raw readings are published.

Earlier attempts stopped during startup on contention or returned an unexpected history result. Those attempts remain excluded. The successful run kept the original thresholds and required two additional quiet observations after the automation driver started. This change separates the startup intervals. It cannot identify which process caused the earlier CPU excursions.

The first two replay attempts with verified inputs stopped during startup on CPU contention. Both ended before a prior-session reading could be compared. A later run waited 2.5 seconds before connecting the automation client. A distinct process and run displayed the same original reading in Prior session and a new reading in Live. The app exited normally through the tray and its process group emptied. An external Windows inventory command then failed. An independent follow-up inventory was clear. The run remains interrupted.

A separate data-only audit verified the original point in the first immutable copy and both points in a later immutable copy. Independent review confirmed the displayed prior reading and the two stored records. This establishes persistence across restart on the reference laptop. The audit leaves the interrupted status unchanged. A subsequent supervised check stopped on user activity before launch. Both interrupted attempts remain excluded from the completed result below.

### Completed laptop check

A fresh replay on the same licensed build passed. The app reopened in a new process with a distinct start time and collection run. **Prior session** displayed the original reading and **Live** displayed a new reading. The seventh check confirmed that Echo had saved the new live point. The verifier checked the original run, device anchor, descriptor, value, units, quality and microsecond time against the first session. Both sessions ended through **Exit Astral Forge**. No workers remained. The replay's final Windows inventory succeeded on the first check.

After shutdown, the test and an independent reviewer verified the integrity of both closed copies. They each found the original sample exactly once in both copies and the new sample exactly once in the second. The checks included the record checksum, generation, sequence, both clocks, sample age and gap. This verifies one live-to-disk-to-replay path on the laptop. Crash recovery, other providers and sustained performance require separate evidence.

## How to read the performance checks

| Question | Result | Scope |
|---|---|---|
| What does tray collection cost? | [Three paired trials](https://github.com/Kgray44/Astral-Forge/actions/runs/49595774291/job/152725221344) measured an average increase of 0.0644 percentage points of normalized CPU while collecting compared with pausing. The sample standard deviation was 0.0294 points. | Public Standard Core on a hosted Windows worker. The window was closed, Echo ran in memory and the optional PnP worker was absent. The earlier full-package run failed the process stability check. |
| Can we time renderer submissions? | [Two Edge fixtures](https://github.com/Kgray44/Astral-Forge/actions/runs/49606465099/job/152763641659) recorded 1,200 and 791 submissions in separate 20-second windows. | Different workloads. The clock mapping assumes a common rate. These counts establish submission tracking only. They cannot tell us when a frame reached the display. |
| Can we isolate battery cost? | The [offline analysis](qualification-t8-sessions.md#analysing-a-separately-approved-discharge-study) checks the source identity, units, timing and uncertainty of paired discharge records. | Synthetic tests exercise the calculations. A physical comparison still needs matched conditions and an independent reference. |
| Does observing a sleeping GPU wake it? | All 90 cached Windows observations across six [active trials](gpu-power-t3.md) reported both GPUs in D0. Transitions between observations remain unknown. | An [independent observer that leaves the GPU asleep](gpu-d3-safety-t3.md) is needed to verify residency and wake behavior. |

## Spatial materials · 2026-12-15

[Revision 1b5154c](https://github.com/Kgray44/Astral-Forge/pull/35) draws the instrument plane and optical bezel in WebGL 2. A separate pass bakes a spherical texture for the ocean world. The globe rotates independently and slows its idle animation in compact mode. This revision leaves the telemetry sources, storage and dependency locks unchanged from the licensed 5023814 build.

The [hosted software rendering job](https://github.com/Kgray44/Astral-Forge/actions/runs/49595237155/job/152723293509) used synthetic Graphics data in the plain frontend. Both centerpieces rendered at 1440 × 900. Dragging the globe left the deck draw count unchanged. The resized scene rendered at 1152 × 720. Simulated context loss restored the vector instruments and the globe grid, and the globe stopped issuing draw calls. These checks do not measure physical presentation, battery drain or driver wake behavior. Owner visual review and hardware qualification are tracked separately.

The private desktop passed an independent comparison of all nine executable images, 85 package inputs, 13 controller inputs and nine embedded web assets. Only JavaScript and CSS changed in the licensed web payload. The internal notice archive now references the new manifest and preserves the 5023814 dependency inventory. All eight companion images were identical, all nine image import tables matched and the x64 static WebView2 loader matched the reviewed SDK. The scope remains private use.

The [public Windows job](https://github.com/Kgray44/Astral-Forge/actions/runs/49595237320/job/152723357455) passed 60 frontend tests. The isolated deck pixels stayed stable at both sampled times for three pointer positions in each of the two modes. The Graphics fixture passed resize and History checks. The same-process prior-session check passed, and the cost run reported 85 desktop saves with no drops or faults. A separate restart harness passed mocked control-flow checks. The later on-disk comparison is recorded above.

## Integrated desktop review · 2026-12-15

**IN_PROGRESS** · Desktop source [5023814](https://github.com/Kgray44/Astral-Forge/commit/50238140961d43bb3d7f6f1bb777a551bb3ee45e) combines #16, #23, #28 and the #30 offline frame reducer. The integrated review keeps the published #31 product guide. The source preview and the private licensed Windows package have separate receipts. No restricted adapters, binaries, owner samples or access tokens belong in this review.

### Graphics, layout and persistence

* The last closed licensed Graphics session at `df16807` added one run to Echo. An offline read of immutable copies verified 81 PnP batches, 62 engine summaries, 22 successful NVIDIA driver power reports, and one 42-field DXGI batch with two Windows node temperatures. That first DXGI batch arrived about 69 seconds after PnP started. These are persisted observations. They cannot demonstrate that the exact point rendered in a live Dashboard and survived a later restart.
* The replacement uses one existing, PCI-bound NVIDIA visit for power and GPU temperature. Each has its own query receipt. An unsupported temperature leaves watts available. Windows KMT keeps its own adapter identity. Driver-reported temperatures have no safety authority. The five-field recordings do not acquire additional fields on replay.
* The History tab keeps the separate live inspector subscribed. Its GPU plots use the original provider, descriptor, boot and active run in Echo. One-shot reports appear as points. A new run needs explicit prior-session selection in the Dashboard.
* The licensed source export passed type checking and 60 frontend tests. The [hosted Windows job](https://github.com/Kgray44/Astral-Forge/actions/runs/49577373154/job/152659016731) exercised a synthetic Graphics session, including eight viewport transitions between 640 × 600 and 1920 × 1080 at 125% scaling. The fixture checked inspector and document overflow, live updates during History, and recorded watts, temperature and memory conversions. These observations are separate from calibration on a physical GPU.

### Packaging and license review

The private preview uses the Pro entitlement, with the [React Bits Pro agreement](https://pro.reactbits.dev/license) reviewed for the application and the restriction on sharing component sources. The public build retains plain adapters. The [First Ignition production record](../design/first-ignition.md) documents the custom artwork, scene and score. The private web payload contains the HTML, CSS, JavaScript, three sky layers, two score cues and an approach still. It does not ship the registry or standalone source components.

The [T8 inventory](https://github.com/Kgray44/Astral-Forge/blob/ef7d7aa/qualification/LICENSES.md) covered the preceding desktop's declared dependency identities, including 431 Cargo, 76 npm and five direct Python identities. The new GPU implementation adds no dependency. This is a source and private-use review. Before public binary distribution, freeze the actual installer and linked components, collect required notices and source offers, verify font and media rights, and check [WebView2 loader and Runtime handling](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution). Keep vendor DLLs external. The preview has no approved redistribution package.

For the private `5023814` desktop, a local notice archive covers the conservative build inventory of 246 Rust and 32 npm dependencies, both font notices and the corresponding MPL source packages. The static x64 WebView2 loader matched [Microsoft.Web.WebView2 1.0.3800.47](https://www.nuget.org/packages/Microsoft.Web.WebView2/1.0.3800.47). Its license and notices are in the private archive. This inventory applies to that build only.

### Acceptance checks at the 5023814 milestone

1. Compare an exact on-screen Live Available point against the closed store and an explicit prior-session render in a different process and run. Keep the recorded identity and both clocks. Verify interrupted recovery independently.
2. Eight of nine event profiles have functional observations. Faults overflowed the callback budget. Subsequent preflight holds provided no trace. Require a clean isolated observation before accepting that profile.
3. Measure paired overhead, delivered frames and background behavior against the reference under independently admitted conditions. The T4 reducer is offline. Synthetic frame sequences and browser callback times cannot prove physical presentation.
4. Check battery impact with a separate discharge procedure. Natural GPU sleep and wake need independent non-waking evidence. Real-device accuracy, thermal margins and fault-to-stop response remain unqualified.
5. Keep the published high-cardinality skipped and evicted counts in [T8 evidence](https://github.com/Kgray44/Astral-Forge/blob/ef7d7aa/docs/evidence/qualification-t8.md). A full catalog does not imply full-rate live delivery.

## Licensed integration review · 2026-12-15

**OWNER_ACCEPTED** for the visual direction and presentation reviewed in the licensed desktop through `6f6e58c`. The owner explicitly closed visual review. Keep technical accessibility, presentation timing and physical qualification separate. The current [integration PR](https://github.com/Kgray44/Astral-Forge/pull/28) builds on #23 and #16. See the [operating guide](../operations/fusion-t10.md) for the additional profiles.

* T10 and T8 matched the licensed desktop and six companions, 24 inputs, 13 controller files and embedded payloads for `6f6e58c`. One ordinary Standard launch was visible and responsive. The owner interacted with that build and exited. It predates the later Graphics and Windows policies.
* After that review the single endpoint canvas was carried into both centerpieces. Private offline playback used recorded snapshots and simulated desktop IPC at 1024 × 660. All four complete startup paths reached the expected centerpiece and depth. The two globe layouts accepted pointer capture, displacement and release. Spatial lighting uses colored paths and the background extends behind the inspector. These checks establish state transitions and geometry only. An interrupted larger recording and a separate memory-pressure interruption are excluded.
* After the owner authorized live NVIDIA wattage, Graphics gained a dedicated PCI-bound power worker, with the original Core NVML reader disabled. The added checks exercise the five-field schema, owner conflict, cancellation, cleanup and display conversion. Driver wattage requires a live response from the selected board. Fixture values confer no hardware validation.
* The Windows profile schedules rotating pages under native limits. It does not claim the simultaneous collection of 18,011 descriptors. Latest live pages replace earlier registrations. A reused task ID cannot identify an earlier task. The Graphics projection requires fresh, compatible observations and distinguishes adapter memory, power state, busiest engine, and node temperature. No physical Graphics or Windows qualification follows from fixtures.
* T5's separate installed diagnostic service returned four additional functional observations in one attended batch with no Windows elevation prompt. Scheduling, Interrupts, Frame Context and Disk Requests join Lifecycle, Disk, Network and File aggregate. Faults had 1,004 application drops and exceeded its callback budget. The final controller also reported a disconnect. Exclude the overall run from acceptance. A later attempt stopped before launch. The service was verified stopped. This does not demonstrate the packaged desktop diagnostic path or physical overhead.
* A versioned Echo recording can now be viewed by explicit prior session. A recording replay or synthetic run change alone cannot establish a live pre-exit Dashboard match after restart. AERO physical measurements, fault recovery, source accuracy, hardware transitions, sustained cost, matched Phase 0 comparison and independent qualification remain open. Phase 2 has not started.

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

The AERO comparison, walkthrough and cost attempts during the initial controller review timed out before admission. Preserved interruption records privately. Held further physical checks for T2 and T4. Adopted the exact shared Python lease from T8 `bb082cb` in the native trial controller. Eight local Python tests passed, including private-name Windows contention and release, an existing unowned mutex, simulated access denial with an interruption receipt, and competing observer detection before sensor construction and before the first read. These tests use no production slot or live sensor. A successful test does not qualify a physical run.

[Windows CI on bfea0cb](https://github.com/Kgray44/Astral-Forge/actions/runs/49373200415) passed 13 Rust tests, both public frontend builds, native link, TypeScript and three Node checks. Its actual hosted WebView2 reached Core, Atlas, Flat, Signals, unsupported search and History. It observed suspended rendering on minimize and recovery on restore, tray pause and resume, window close with the process alive, single-instance reopen and tray exit. The earlier minimize failure at `99bb13c` led to checking native window state as well as subscribing to events. See PR checks for subsequent revisions. A hosted run does not qualify local AERO performance. Local Python safety tests passed 3/3. The public executable used for the original AERO smoke predates the reopen and minimize changes.

Earlier local live attempts were interrupted by the monitor or failed to reach a cool, idle start. Recorded causes include loss of a required sensor, user activity, overlapping work, elevated unmapped zone temperature and APU power. The licensed executable linked and its pre-Ignition WebView and tray were reachable. Neither this nor offline design replay establishes native visual parity. Require a quiet interval with the safety observations available.

No privileged service, hardware setting, security change, active display reconfiguration, vendor driver installation, autostart entry or workload recipe. Concurrent development activity and elevated unmapped zone readings caused holds. An independent low-priority build monitor paused compilation repeatedly and stopped when ReserveGuard's CIM query was cancelled. Later guard checks succeeded. No lower reserve was used. A reserve check is monitoring, not a quota on other applications, cloud jobs or processes that did not load it.

First Light reported .027% collector CPU and 64.5 MiB process-tree RSS including Python. It used 6-second browser windows. These numbers do not qualify the native collector or imply any native speedup. Require quiet AC trials, repeated windows with variance, actual frame traces, no dropped data, minimized and closed behavior, observed recovery, full licensed screenshots and motion review before claiming the exit gate. No performance or owner acceptance claim.
