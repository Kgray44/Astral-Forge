# Emberwild · verification record

2026-12-15 · [Delivery](https://github.com/Kgray44/Astral-Forge/pull/36) · [Plan](../roadmap/emberwild.md) · [Design and asset register](../design/presentation-universes.md)

## What was measured

The native shell contains one Session and the existing Rust Engine. The [Windows job](../../.github/workflows/windows.yml) compiles the regular application and workers, tests them, and builds a separate smoke binary. Only that last binary includes [the WebView2 probe](../../probe/emberwild_hosted.js). A [hosted-only controller](../../probe/emberwild_hosted.py) samples the disposable process tree and a fixed paced Python compile workload. The collector uses real Windows counters and in-memory Echo. Motion preference is controlled for comparison. There is no DevTools connection to a user's desktop. Numbers on this worker do not characterize the AERO.

Each arm uses a one-second settle followed by six seconds of sampling and 18 paced units. CPU is a share of all logical processors. Process-tree RSS counts shared pages more than once. A changing process tree invalidates CPU deltas. Compare the same job's collector with the UI modes. The baseline arm measures the reference workload alone. The UI arms include acquisition. Report observed variation, including missed windows and slow draws. Browser callback spacing and submitted WebGL draws are two different measurements. Neither establishes displayed hardware frames.

### Initial comparison

The [first Windows run with the merged Spatial changes](https://github.com/Kgray44/Astral-Forge/actions/runs/49598007982) at f010f88 failed in Emberwild's first Immersive window. It verified two distinct live memory readings with their UTC stamps before profiling. Initial entry took 1,934 ms. The interrupted trial did not complete Echo reconciliation. This is evidence of an overhead problem.

| View | Windows | Mean CPU % (range) | Mean tree MiB | Draws in 6 s | Draw interval p95 |
|---|---:|---:|---:|---:|---:|
| Collector | 3 | 0.087 (0.065–0.130) | 20.8 | — | — |
| Astral Flat | 3 | 1.150 (1.041–1.236) | 477.8 | — | — |
| Astral Spatial | 3 | 1.084 (0.716–1.301) | 498.2 | — | — |
| Astral minimized | 3 | 0.933 (0.716–1.301) | 472.5 | — | — |
| Closed desktop | 3 | 0.108 (0.065–0.130) | 48.3 | — | — |
| Woodland Eco | 1 | 92.587 | 646.6 | 68 | 158.9 ms |
| Woodland Balanced | 1 | 96.033 | 717.4 | 16 | 552.2 ms |
| Woodland minimized | 1 | 0.195 | 671.2 | 0 during suspension | — |

The reference compile median observed in each window averaged 1.022 ms alone and 0.938 ms with the collector. It reached 43.296 ms in the first Eco arm. The two most recent acquisition durations sampled in the Eco and Balanced arms were 42.356 and 3.084 ms. The first [Linux review](https://github.com/Kgray44/Astral-Forge/actions/runs/49598008124) produced a film but timed out on the Sanctuary screenshot. A frame from that film informed changes to carving depth, leaf coverage, bark relief and artifact scale. An earlier setup failed before launch on Ubuntu 26.04. The review job now pins Ubuntu 24.04.

### Software rasterizer comparison

The [second Windows trial](https://github.com/Kgray44/Astral-Forge/actions/runs/49600361540) at 2bbb104 detected software rendering. A fence, pixel ceilings, a two-frame-per-second limit and removal of the sky probe, dynamic shadows and multisampling let all four profiles complete once. The next Immersive arm failed the combined live, visibility and renderer check. The tray journey also failed to reflect a pause after losing focus. This run cannot certify continuity. The separate Astral cost probe recorded 85 saves, zero drops and zero faults.

| Mode | Mean CPU % | Tree MiB | Reference median ms | Draw p95 ms | Last acquisition ms |
|---|---:|---:|---:|---:|---:|
| Collector, three windows | 0.174 | 20.6 | 1.774 | — | — |
| Astral Flat, three windows | 0.477 | 476.7 | 1.778 | — | — |
| Astral Spatial, three windows | 2.451 | 495.6 | 2.067 | — | — |
| Eco | 17.698 | 561.0 | 1.948 | 550.0 | 4.214 |
| Balanced | 28.695 | 598.5 | 2.100 | 552.3 | 5.387 |
| Immersive | 43.203 | 596.5 | 2.172 | 667.7 | 4.262 |
| Showcase | 54.586 | 636.3 | 2.168 | 608.0 | 4.020 |
| Woodland minimized | 0.065 | 546.2 | 2.010 | — | — |

Each visible Emberwild window submitted 12 draws. Entry took 2,849 ms. Switching to Astral took 79 ms and returning took 950 ms. Suspension took 54.3 ms. The compile median alone averaged 1.800 ms. These costs rule out automatically running the 3D scene on an identified CPU rasterizer. The revision after this run defaults that device to Folio before compiling scene shaders, offers explicit per-session 3D, measures the automatic path separately, and distinguishes focus loss from minimization. The probe reports non-live checks separately and fails if any occur. Follow [the delivery PR](https://github.com/Kgray44/Astral-Forge/pull/36) for results on the final revision.

## Visual review

[Linux browser run 49600361567](https://github.com/Kgray44/Astral-Forge/actions/runs/49600361567) at 2bbb104 completed the offline public shell journey with Chromium and Playwright 1.59.0 on Ubuntu 24.04. The synthetic transport is visibly labeled. The checks cover route and instrument continuity, keyboard return, reduced motion, atmosphere changes, preferences after reload, suspension, three disposal cycles and WebGL loss and retry. These screenshots and the WebM film come from the working renderer. They cannot validate a Windows sensor, the licensed title treatment, accelerated performance or owner acceptance.

Review of these frames found that Chronicle overlapped the book, the compass crossed the footer at 680 px and three world-space inscriptions had invalid transforms. The revised layout places history below the scene, measures the available height and adds collision checks. Landmark tests check real Three.js meshes and instrument matrices, sample quality, missing observations and page changes with a synthetic text surface. The browser review adds ray selection, expanded instruments and the narrow Workshop.

The [Windows run at 4caab37](https://github.com/Kgray44/Astral-Forge/actions/runs/49604588370) failed before the regular debug build's first capture. The loopback debugging connection was refused. No regular screenshots resulted. The later [desktop visual probe](../../probe/emberwild_native_review.py) starts the instrumented public desktop with real Standard counters and in-memory Echo. A [smoke-only script](../../probe/emberwild_native_review.js) preserves the drawing buffer in that process and exports up to four JPEGs of its own WebGL canvas, never the OS screen, DOM, inspector or traces. It checks a live memory value, unit and timestamp and restarts with the same disposable profile. Timing trials use a different process and a normal drawing buffer. The browser probe also requests a simulated 125% display. Both artifact sets have five-day hosted retention. Keep local copies with the revision and job references.

### First complete instrumented comparison

Despite the separate capture failure, all timed arms in [run 49604588370](https://github.com/Kgray44/Astral-Forge/actions/runs/49604588370) completed. Windows reduced motion was overridden in the probe to exercise animation. CPU is the mean percent with the observed range in parentheses. RSS and per-window compile medians, draw counts and p95 intervals are averaged across the stated number of six-second windows. The CPU rasterizer is opt-in. Do not use these numbers for accelerated hardware.

| Mode | Windows | CPU % (range) | RSS MiB | Compile ms | Draws / 6 s | Draw p95 ms |
|---|---:|---:|---:|---:|---:|---:|
| Sentinel and Echo | 3 | 0.108 (0.065–0.130) | 20.7 | 1.650 | — | — |
| Astral Flat | 3 | 1.106 (0.911–1.366) | 474.5 | 1.716 | — | — |
| Astral Spatial | 3 | 1.388 (0.976–1.692) | 497.8 | 1.790 | — | — |
| Automatic Folio | 1 | 1.236 | 460.4 | 1.765 | — | — |
| Emberwild Eco | 2 | 17.892 (17.567–18.218) | 565.5 | 2.061 | 12.0 | 576.0 |
| Emberwild Balanced | 2 | 28.855 (28.499–29.211) | 602.1 | 1.764 | 11.5 | 583.0 |
| Emberwild Immersive | 2 | 43.688 (43.657–43.718) | 599.3 | 1.783 | 12.0 | 635.6 |
| Emberwild Showcase | 2 | 56.861 (56.409–57.313) | 646.6 | 2.407 | 12.0 | 681.0 |
| Woodland minimized | 1 | 0.065 | 549.3 | 1.699 | — | — |
| Astral minimized | 3 | 0.325 (0.195–0.521) | 465.1 | 1.645 | — | — |
| Closed to tray | 3 | 0.087 (0.065–0.130) | 48.3 | 1.650 | — | — |

The first draw after enabling software 3D took 1,551 ms. Switching to Astral and back took 80/945 and 79/558 ms. The active measurement observed no non-live checks. There were 110 saves, zero reported drops or faults, and 108 consecutive Core records in the checked window, including one gap marker. The probe verified both endpoints against live samples. A continuous sequence does not rule out a marked time break. Automatic Folio incurred about 1.13 percentage points over the collector while software Balanced added about 28.75. A single Folio window and two passes per 3D profile are insufficient for sustained cost or leak qualification.

## Limits and targets

Profile limits are independent of activity. No scene component changes sensor rate. The renderer caps the drawing buffer, cancels activation after a drag, observes visibility and uses one outstanding WebGL fence. It samples nonblocking GPU queries when available, discards disjoint results and estimates generated resources separately. Slow draws reduce dynamic scale to a floor of 60% of the pixel-bounded starting scale, with slower recovery. The pixel and side limits apply before this reduction on high-DPI displays. Static settings redraw on input, layout changes and sample delivery. Recognized software rasterizers suppress dynamic shadows and the sky probe and limit draws to 2 FPS in Eco and Balanced, or 1 FPS in Immersive and Showcase. They cap vegetation and particles at Balanced, geometry at Balanced for Immersive and at Immersive for Showcase. The requested texture and inscription quality remains available. They use smaller buffers. The software limit also applies to Gaming mode and rapid pointer input. Select Folio to remove the renderer completely. Gaming is an explicit choice. High utilization alone never classifies a game.

| Limit | Eco | Balanced | Immersive | Showcase |
|---|---:|---:|---:|---:|
| FPS ceiling | 15 | 30 | 60 | 120, initially 60 |
| Maximum pixels | 850,000 | 1,700,000 | 3,200,000 | 5,300,000 |
| Shadow side, px | off | 1,024 | 1,536 | 2,048 |
| Software pixels | 270,000 | 390,000 | 405,000 | 440,000 |

The following gates are proposed for repeated, matched accelerated runs. The initial collector and Astral figures above establish the scale of the UI cost. They cannot establish a thermal safety limit. Target collector CPU below 1%, incremental Balanced CPU below 3 percentage points, GPU engine usage below 15% above baseline, incremental RSS below 700 MiB, and less than 256 MiB incremental resident graphics allocation. Target Balanced median draw spacing near 33 ms, p95 below 50 ms, main-thread work under 8 ms, interaction to next frame below 100 ms, cold scene under 2 s and warm switches under 1 s. Require zero ongoing hidden draws, zero new losses, faults or unexplained gaps and no increase in acquisition p95 above 5 ms beyond baseline. Compare at least three matched windows and reverse order. Investigate a reference-work slowdown above 5%, an incremental sustained 5 W or a 3 °C rise on a validated matched sensor. Actual safety stop conditions come from the [independent procedure](../operations/qualification-t10.md). No general acceptance is granted by these targets.

[Follow-up browser run 49604588362](https://github.com/Kgray44/Astral-Forge/actions/runs/49604588362) at 4caab37 passed all 30 screenshot checkpoints and saved the runtime film. The desktop tray test also progressed through both window cycles. Inspection confirmed that the book and clock carried text, the chart was clear of the book and the 680 px controls cleared the footer. The automatic Folio image still showed a light abandoned canvas, and Workshop displayed the requested FPS limit while software rendering was active. The follow-up hides the released surface, distinguishes the active limit and adds narrow high-contrast and large-type checks.

### Live Windows capture and restart

At 35888cf the [Windows journey](https://github.com/Kgray44/Astral-Forge/actions/runs/49608961201) produced four canvas captures. The Sanctuary and Archive showed live CPU, memory, disk and network readings. This worker had no usable GPU temperature or pack reading. The focused Heart and Workshop were checked separately. The memory inspection matched the host value, unit and UTC sample, and a new desktop process restored Emberwild with explicit Folio. This checks presentation persistence with a disposable WebView profile and memory-only Echo. It cannot establish disk history recovery.

The [browser walkthrough](https://github.com/Kgray44/Astral-Forge/actions/runs/49608961213) at that revision saved 34 labeled synthetic checkpoints and 91.8 seconds of silent WebM video. The recording is 1440 × 900 at 25 FPS. Its encoding rate does not describe presentation performance. Later runs also sample the public diagnostic panel at each quality level and after three Gaming remounts. The Windows cost probe reports the worker's Windows build, processor count, memory, logical display dimensions, client area and plug state if a battery interface exists. These measurements never identify the physical laptop. See the [PR](https://github.com/Kgray44/Astral-Forge/pull/36) for the tested revision of each follow-up.

## Local boundary

Read-only inventory showed a Ryzen AI 7 350, 31.1 GiB reported memory, a GeForce RTX 5070 Laptop GPU with 2560 × 1600 at 165 Hz and AMD Radeon Graphics with 2560 × 1440 at 240 Hz. AC was reported with 98% charge. This inventory establishes neither render-adapter choice nor display technology. No GPU wake, panel, cooling-tray, battery or thermal result follows from it.

Local replay admission first saw a competing Cargo build, then 5,899 MiB available against the offline monitor's 6,144 MiB minimum. A running Astral Forge desktop also held the global qualification lease. The controller refused entry. That desktop and its history were left alone. The local observation, private licensed playback, thermal guard, physical overhead, sustained stability and owner walkthrough remain separate gates. Retry the [attended procedure](../operations/qualification-t10.md) with an independently available slot and adequate memory. Use the matched current binary, verified workers and independent sensor coverage before physical performance comparisons.

The AERO reserve is 32,212,254,720 bytes **per drive**. ReserveGuard admitted the scoped worktree, locked offline dependencies, local frontend checks, bounded private evidence and Git operations. This is an instruction and monitor. It cannot constrain external applications, existing writers that did not load the rule, or cloud jobs.

## Instrument and woodland revision

[8ca27f4](https://github.com/Kgray44/Astral-Forge/commit/8ca27f421d5333fb1237384978cb9ad5ec2038b2) was the runtime revision for the instrument review. The [earlier browser run](https://github.com/Kgray44/Astral-Forge/actions/runs/49627870419) exposed a Diagnostics hit area covering Startup settings. The [earlier Windows run](https://github.com/Kgray44/Astral-Forge/actions/runs/49627870403) captured a correct live memory reading but failed its separate timed inspection. The latter failure did not identify its precise cause. The new check compares the journal to observed batches by UTC and requires two different observations with matching full value and unit.

- [Public Chromium](https://github.com/Kgray44/Astral-Forge/actions/runs/49631700504) passed type checks and 102 Node tests. The synthetic journey saved 37 screenshots, 209.4 seconds of silent video and eight resource snapshots. Browser display scaling and software rendering differ from the owner's Windows desktop.
- [Spatial regression](https://github.com/Kgray44/Astral-Forge/actions/runs/49631700411) and [Dashboard disk restart](https://github.com/Kgray44/Astral-Forge/actions/runs/49631700589) passed independently. The latter compared one restored Dashboard point and checked both closed Echo files.
- The private frontend passed the same 102 tests and a separate 32-view offline Chromium replay of archived measurements with simulated IPC. The 46.64-second film shows the engraving in motion. The clock paddles reach the stream, surrounding instruments withdraw on selection and the River search controls are legible. Foliage and distant forms remain stylized. Narrow layouts truncate some option labels and the field journal can require scrolling.
- The private native desktop and workers compiled with Cargo locked and offline. Copy verification first stopped at a missing PowerShell command. A separate fresh stage verified all 27 entries by SHA-256. The interrupted copy stays separate. Both jobs reported zero active children before release. This stage has no physical, accelerated or owner acceptance. Local private inputs and footage stay outside Git.

The [Windows trial at 8ca27f4](https://github.com/Kgray44/Astral-Forge/actions/runs/49631700740) failed the freshness check. Its software renderer reached 52.46% process-tree CPU in the first Immersive window and one quarter-second poll found a non-live status. The two Showcase windows used 68.02% and 67.88% CPU. The first had a 49.00 ms median for a small concurrent compile. Echo showed 120 saves, zero drops and zero faults. The 115 checked records had matching endpoints and no marked gaps. Recording continuity does not excuse the missed display check. The next change bounds CPU rasterization separately, avoids a temporary list of HDR bytes and keeps the full accelerated budgets and the same freshness requirement. The next Windows result belongs to the revision linked in the [delivery PR](https://github.com/Kgray44/Astral-Forge/pull/36).

## Software rendering and ordinary preview at 1c6bc66

The [Windows trial](https://github.com/Kgray44/Astral-Forge/actions/runs/49635746668) passed at [1c6bc66](https://github.com/Kgray44/Astral-Forge/commit/1c6bc66a503f1a6ba14dcc3ad969e4effde61935). The hosted software renderer averaged 22.188% process-tree CPU for opt-in Balanced, 0.781% in the single automatic Folio window and 0.087% for the collector and recorder. The 28 short windows used six seconds of paced work each. Echo reported 110 saves, zero drops, zero faults and one marked gap. These results support retaining automatic Folio for software rendering. They do not establish accelerated cost or gap-free recording.

[Chromium](https://github.com/Kgray44/Astral-Forge/actions/runs/49635746678), [Spatial](https://github.com/Kgray44/Astral-Forge/actions/runs/49635746777) and [disk restart](https://github.com/Kgray44/Astral-Forge/actions/runs/49635746555) passed. Chromium captured 37 synthetic stills. The separate private archived replay used simulated IPC and saved 32 views. An independent review checked the licensed stage against its build inputs. The ordinary Standard process started with the owner present. The initial combined foreground and lease check timed out. The owner reported finishing and using tray Exit. Independent cleanup confirmed shutdown. No timed physical measurement, confirmation of individual screens or visual acceptance follows from this visit.

The subsequent canopy, manuscript and history changes require fresh evidence. The hosted walkthrough records post-collection Chromium heap and DOM counters at three comparable Gaming remounts, releases each test handle and checks canvas replacement. Treat them as a short retention check. Driver memory, long-running growth and thermal limits require separate observation.

## Restore and lighting at 4144d4e

Both hosted Windows jobs used the same revision. Each measured two passes of the four animated profiles on a software renderer. Automatic Folio, minimized Emberwild and the public baseline windows were separate. The application processes were instrumented builds on disposable workers. The following are means as a percentage of total logical CPU capacity.

| Windows job | Sentinel and Echo | Folio | Eco | Balanced | Immersive | Showcase | Status and recording |
|---|---:|---:|---:|---:|---:|---:|---|
| [First](https://github.com/Kgray44/Astral-Forge/actions/runs/49726729715/job/153182947243) | 0.087 | 1.757 | 9.694 | 16.684 | 22.202 | 25.766 | Failed one live check after restore in the first Immersive arm. 120 saves, 116 consecutive checked records, one gap marker. |
| [Unchanged repeat](https://github.com/Kgray44/Astral-Forge/actions/runs/49726729715/job/153190697090) | 0.195 | 0.846 | 5.140 | 11.029 | 12.460 | 13.762 | All live checks passed. 110 saves, 108 consecutive checked records, two gap markers. |

Neither run reported dropped saves or recording faults. The last acquisition sampled after the second Immersive arm on the repeat took 77.578 ms. That individual observation cannot establish p95. The first miss establishes neither its duration nor a connection to a particular gap. A later passing worker cannot explain it. Software 3D exceeded the provisional target. No accelerated cost, thermal stability or display timing follows from these measurements.

A separate offline synthetic component test used the eight inlays, eight castings and eight crystal meshes over a matte plane. A transparent render without the receiver identified uncovered pixels. With a fixed light and camera, a 1024² PCF shadow map and an 800 × 500 software context, turning on those 24 casters darkened 3,439 uncovered pixels by at least eight mean RGB levels. None brightened by that much. Restoring the casters reproduced every uncovered pixel within one level per channel. The full application omits this directional pass on software. The [browser journey](https://github.com/Kgray44/Astral-Forge/actions/runs/49726729708) separately exercises changing the viewing angle, warning, stale withdrawal and recovery.

## Follow-up checks

The shared view now retires a pending snapshot across suspension. The integrated [request controller](../../ui/feedRequests.ts) retires old generations at suspension and on a pending restore. While the document is visible, the timer can discover a restored window even if its notification was lost. A failed request reports the error and keeps a suspended renderer asleep. Only a new non-minimized reply may resume drawing. Data that has aged through IPC and projection remains stale. A visible, unfocused window keeps its readings and drops ambient motion. The acquisition service keeps its own cadence. A synthetic transport holds two replies in sequence and checks that the first cannot republish or wake a suspended canvas. The hosted Windows probe requires a new visible publication after restore. It still fails on any non-live observation and records the first status, elapsed time, displayed age, previous IPC transit time and interval between checks. The probe uses a nine-second watch with 250 ms timers. The external six-second sample begins after one second of settling. Subsequent results belong to their own revision on [PR #36](https://github.com/Kgray44/Astral-Forge/pull/36).

## Inspection and display cost at 1554093d

The [synthetic journey](https://github.com/Kgray44/Astral-Forge/actions/runs/49748035660)
stepped the selected CPU through 30% and 41%. At 6e8b6b5 an earlier frame
had mixed both readings in two locations. The selected 3D picker now shows
the instrument identity and quality. The stone carries the number, and the
accessible reading continues to update on every publication. Both the
browser and [Windows worker](https://github.com/Kgray44/Astral-Forge/actions/runs/49748035650)
passed 127 frontend tests. The Windows worker also ran a live Standard
journey, locked Rust tests and the Python suite (99 tests, five skips).

On that four-logical-processor software worker, mean process-tree CPU was
0.087% for the collector, 2.017% for automatic Folio and 17.372% for
opt-in Balanced. Balanced added 762.6 MiB of summed RSS over the collector.
Its mean per-window p95 submission interval was 1,057 ms. A minimized
Emberwild stopped submitting after 56 ms. Echo reported 120 saves, zero
drops and zero faults. The checked 115 consecutive records included a gap
marker. The two six-second Balanced windows missed the provisional budget.
These results do not establish power, thermal impact or accelerated cost.

The next comparison keeps the paced workload and default optics unchanged.
Check that the still Workshop holds through two actual publications,
a warning leaves Retry reachable after context loss, and the study keeps
the inscription sharp while reducing distant contrast. The diagnostic
drawer now distinguishes acquisition, snapshot round trip and projected
batch age. Pauses, camera cuts and rate changes retire the interval history.
A new interval requires two submissions at the same cadence. Compare
subsequent jobs by revision on [PR #36](https://github.com/Kgray44/Astral-Forge/pull/36).

## Close focus and recording boundaries

At [d495f129](https://github.com/Kgray44/Astral-Forge/actions/runs/49755918910)
the controlled Chromium journey passed 44 checkpoints, including restoration
of the study lens after simulated window blur. At 100% strength with still
Immersive, local contrast fell 27.9% over the distant trees. The CPU stone
region retained 91.1% of the initial contrast. The metric is the mean sum
of absolute differences to the right and lower green-channel neighbors in
two fixed regions. It cannot establish legibility at every size.

The [Windows worker](https://github.com/Kgray44/Astral-Forge/actions/runs/49755918911)
measured 0.043% process-tree CPU during collection, 1.822% in automatic Folio
and 12.135% in opt-in software Balanced. Balanced added 748.9 MiB summed
RSS. Draw submission p95 averaged 1,026 ms and the compile reference rose
from 1.905 to 2.129 ms. Two short windows on a four-thread runner miss the
proposed budgets. Echo reported 115 saves without drops or faults. Its 114
checked records had one marker whose origin was not recorded.

The revised hosted probe takes three six-second samples per animated
preset. The second pass reverses the first. A separate Gaming sample uses
the on-demand renderer. The external process-tree interval and the browser
observer each settle for one second on their own clocks. The existing 250 ms
monitor now reports the largest displayed batch age and last snapshot round
trip observed within its six-second window. These are sampled maxima of UI
state. Neither establishes physical sensor freshness or an acquisition p95.

After timing, compare the memory points with their source Echo batches in
30-second pages. History is projected from the same archive. This checks
identity, units, quality, values and boundaries across two reader paths.
Separate sequence one, a changed catalog generation, Standard intervals
outside 500–2,100 ms and UTC disagreement above 500 ms. Counts can overlap.
Use a predecessor window and reject missing or unexplained gap context.
The Phase 1 adapter records zero sample offset within the batch. That zero
cannot establish the age of a sensor reading. Preserve the original gap
flags and fail on missing data, including a stale or absent gauge. The new
classification applies only to runs containing this evidence.

### Shared lighting and remount checks

At [49d17b9c](https://github.com/Kgray44/Astral-Forge/actions/runs/49760938049) the Windows worker matched all 161 memory samples in the checked range. The single marked boundary coincided with a catalog change. There were 165 saves, no drops and no faults. The maximum observed batch age was 1,129 ms in 312 scheduled observations. Software Balanced used 9.997% process-tree CPU across three windows against 0.108% for the collector. The reference compile median averaged 1.595 ms in Balanced and 1.413 ms alone. The elevated CPU and compilation costs remain open. These measurements precede the lighting and bearing changes.

The [browser journey](../../probe/emberwild_review.py) now holds the disk reading through a change of perspective. Compare the capstan, angled capstan and basalt collar frames. Separately the [component study](../../probe/emberwild_light.mjs) renders public meshes with fixed synthetic inputs under a 1,024-pixel directional shadow map in software. It masks the silhouettes, disables only the 24 instrument casters and restores them. Count exposed matte receiver pixels darkened by at least eight mean RGB levels. Inside the silhouettes, compare with a neutral canopy at a four-level threshold. A separate flat-color depth test measures how much of the storage mounting the stone hides from two angles, in both draw orders. That diagnostic uses replacement colors. Only the lit cast and control frames are saved. This study cannot establish live GPU performance.

At [738ccbcf](https://github.com/Kgray44/Astral-Forge/actions/runs/49766585070/job/153314453841), 146 frontend tests passed. The storage and thermal checks kept the inlay foremost along all 1,458 sampled sightlines. The matte study counted 3,427 darkened receiver pixels and none brightened. No uncovered pixel differed by more than one channel level on restoration. Neutralizing the canopy changed 27,552 foreground pixels by at least four mean RGB levels. The storage face hid 4,673 and 5,651 pixels of its mounting from the two viewpoints. Another 1,899 and 2,318 remained visible. Neither order reversal changed the overlap classification.

Each of the six Gaming remounts showed nine handlers on the active canvas and none on the retired one. After collection the connected document had 746 nodes and browser counters rose from 4,132 to 4,177. All six old canvases remained reachable through weak references while no retired application roots remained. This observation warrants an isolated control.

The [follow-up at 3a8772d4](https://github.com/Kgray44/Astral-Forge/actions/runs/49769911612/job/153325793383) sampled handlers on the first canvas only. The five later switches kept explicit inventory handles inside the page. All six retired canvas wrappers and their WebGL contexts survived. None of the bare WebGL controls, empty canvases or old page roots did. The snapshot reported a path through global handles for every tagged scene canvas. Clearing the synthetic console did not free them. Compare the scene canvas and its context with an empty element and a bare WebGL canvas using the same context loss sequence. After two collections, count connected document nodes and surviving weak references separately from whole-browser counters. If canvas wrappers survive, [the synthetic reader](../../probe/emberwild_lifetime.py) reports one shortest path by category, ignoring weak edges. It processes the disposable page once in memory, emits only fixed categories and counts, and never runs on private recordings or a desktop. Separate any collection after snapshot and console release from earlier counts. Neither collection nor a short path establishes complete ownership, driver use or long-term stability.

The pinned [Python locator implementation](https://github.com/microsoft/playwright-python/blob/v1.59.0/playwright/_impl/_locator.py) awaits [the frame selector](https://github.com/microsoft/playwright-python/blob/v1.59.0/playwright/_impl/_frame.py#L361-L372) without returning the element handle to the caller. A visible match can therefore stay rooted in the browser. The fixture now obtains and disposes every visible-canvas wait handle explicitly. A positive control holds the first handle across disposal and collection, confirms the retired element is still reachable and then releases it. Keep the six settled measurements separate from the held control. Require collection of all retired objects that have had at least one additional remount and record the most recent one separately. This change affects the test harness alone.

### Preference preservation

[The attempt at 8957bc91](https://github.com/Kgray44/Astral-Forge/actions/runs/49771190649/job/153330107636) reached Gaming, then showed Astral and all defaults after a browser reload. The run stopped before the lifetime experiment. The storage observation followed application startup, when the old hook automatically wrote back its initial state. It cannot distinguish a missing value, an unreadable store or a parsing failure.

The gallery now writes only on an explicit choice and reports inaccessible storage. When the initial read throws, edits remain temporary for that session to avoid replacing an unread choice. The synthetic journey compares the saved universe, profile, time and season immediately before reload, the full stored value before application code and the value after rendering. A separate injected read error checks that Astral reports temporary preferences, that the saved bytes survive and that the next normal reload restores the high-contrast Emberwild Folio. Neither probe seeds the presentation key. The Windows process restart remains a separate check.

[The eefe778c journey](https://github.com/Kgray44/Astral-Forge/actions/runs/49772775474/job/153335503991) passed the ordinary browser reload and preserved all saved bytes. The first lifetime control counted the active Astral camera among retired objects while Astral was still on screen. That assertion stopped the run before the settled counts and the injected read error. The fixture now registers the Astral camera immediately before the return to Emberwild. It still requires every retired view to be disconnected.

### Suspension during setup

A stable draw count alone cannot show that a hidden scene skipped allocation. Check visibility before requesting WebGL, after loading the map scripts, after image decoding and before the light probe and instrument assembly. The [startup tests](../../ui/emberwild-woodland.test.mjs) count context requests with a hidden document and with a suspended native input, then release one pending scene. They also check cancellation before image and HDR processing. Work already submitted to a decoder or a synchronous build step can finish. Later steps wait for a visible scene update or exit on disposal. An existing scene stays mounted across suspension. These checks cover control flow. They cannot measure power or prove the driver has released memory.

## Integration and trace recovery

The [Windows run at a68652d4](https://github.com/Kgray44/Astral-Forge/actions/runs/49811131650/job/153468176373) followed integration of the telemetry standard and scoped Faults changes. It matched 164 Core records, including one new-generation boundary, with 165 Echo saves and zero drops or faults. The [browser check](https://github.com/Kgray44/Astral-Forge/actions/runs/49811131698) and Windows worker ran 151 frontend tests. These are earlier results. The next revision also gates numeric samples as they enter the River trace. A recovered sensor must retain a break at an earlier stale reading, even when the earlier payload contained a number. The keyboard journey now exercises Enter, Escape, pointer activation and Overview with an explicit focus assertion at each end.

## Camera pacing and two kinds of recording

A walk through all the controls has deliberate cuts, waits and short pointer
jumps. Its wall clock also includes the work of taking stills and recording
the page. The private Chromium replay at be71c598 used a capped Windows job.
Its 1,226 video packets had uniform 40 ms spacing. Of 1,225 adjacent pairs, 47 had identical encoded payloads. Pixel equality would require decoding the frames. The 8% CPU job cap covered the browser and encoder together. The script advanced through 33 checkpoints in about 50 seconds and returned the pointer in one jump. The file does not establish
the render adapter or the cadence of distinct images on a display. The hosted
software path limits ambient draws to one a second. Keep the original films
as records of what happened in those sessions.

The production renderer now leaves the next slot intact after an early
callback. If a fence is still busy, the accelerated path checks again at
the next animation callback. The software path keeps its 120 ms backoff.
Neither advances the scene while the GPU is busy. A missed slot restarts the
schedule without a burst. After a stall, camera and engraving time advances
at most 50 ms or 1.25 frame periods, whichever is greater, on the accelerated
path. The software limit stays at 350 ms. Readings, acquisition timestamps
and pacing diagnostics retain elapsed time. Synthetic clock tests cover 42
display and frame-cap combinations, a busy fence, reset and recovery.

The [hosted study](../../probe/emberwild_motion.py) renders a separate
**synthetic-motion-study.webm**. The isolated bundle sets a fixed 40 ms
animation interval and retains the real software geometry budget, scan maps,
depth test, camera response and engraving shaders. Six synthetic snapshots
arrive a simulated second apart. A camera drag, CPU selection and return
play over six seconds. The writer requires 150 distinct source images and
150 output blocks in order. A label stays on every frame. The test reports
elapsed generation time separately. Neither this study nor the ordinary page
recording measures accelerated frame delivery. Verify that separately with
the reference display, independent thermal controls and a matched workload.
