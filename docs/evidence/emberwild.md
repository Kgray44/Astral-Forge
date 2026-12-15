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

## Limits and targets

Profile limits are independent of activity. No scene component changes sensor rate. The renderer caps the drawing buffer, rejects input drags, observes visibility and uses one outstanding WebGL fence. It samples nonblocking GPU queries when available, discards disjoint results and estimates generated resources separately. Slow draws reduce dynamic scale to a floor of 60% of the requested value, with slower recovery. Static settings redraw on input, layout changes and sample delivery. Recognized software rasterizers suppress dynamic shadows and the sky probe and cap continuous rendering at 2 FPS. They use smaller buffers. Select Folio to remove the renderer completely. Gaming is an explicit choice. High utilization alone never classifies a game.

| Limit | Eco | Balanced | Immersive | Showcase |
|---|---:|---:|---:|---:|
| FPS ceiling | 15 | 30 | 60 | 120, initially 60 |
| Maximum pixels | 850,000 | 1,700,000 | 3,200,000 | 5,300,000 |
| Shadow side, px | off | 1,024 | 1,536 | 2,048 |
| Software pixels | 270,000 | 390,000 | 480,000 | 580,000 |

The following gates are proposed for repeated, matched accelerated runs. The initial collector and Astral figures above establish the scale of the UI cost. They cannot establish a thermal safety limit. Target collector CPU below 1%, incremental Balanced CPU below 3 percentage points, GPU engine usage below 15% above baseline, incremental RSS below 700 MiB, and less than 256 MiB incremental resident graphics allocation. Target Balanced median draw spacing near 33 ms, p95 below 50 ms, main-thread work under 8 ms, interaction to next frame below 100 ms, cold scene under 2 s and warm switches under 1 s. Require zero ongoing hidden draws, zero new losses, faults or unexplained gaps and no increase in acquisition p95 above 5 ms beyond baseline. Compare at least three matched windows and reverse order. Investigate a reference-work slowdown above 5%, an incremental sustained 5 W or a 3 °C rise on a validated matched sensor. Actual safety stop conditions come from the [independent procedure](../operations/qualification-t10.md). No general acceptance is granted by these targets.

## Local boundary

Read-only inventory showed a Ryzen AI 7 350, 31.1 GiB reported memory, a GeForce RTX 5070 Laptop GPU with 2560 × 1600 at 165 Hz and AMD Radeon Graphics with 2560 × 1440 at 240 Hz. AC was reported with 98% charge. This inventory establishes neither render-adapter choice nor display technology. No GPU wake, panel, cooling-tray, battery or thermal result follows from it.

Local replay admission first saw a competing Cargo build, then 5,899 MiB available against the offline monitor's 6,144 MiB minimum. A running Astral Forge desktop also held the global qualification lease. The controller refused entry. That desktop and its history were left alone. The local observation, private licensed playback, thermal guard, physical overhead, sustained stability and owner walkthrough remain separate gates. Retry the [attended procedure](../operations/qualification-t10.md) with an independently available slot and adequate memory. Use the matched current binary, verified workers and independent sensor coverage before physical performance comparisons.

The AERO reserve is 32,212,254,720 bytes **per drive**. ReserveGuard admitted the scoped worktree, locked offline dependencies, local frontend checks, bounded private evidence and Git operations. This is an instruction and monitor. It cannot constrain external applications, existing writers that did not load the rule, or cloud jobs.
