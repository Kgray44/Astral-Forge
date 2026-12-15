# T9 · Telemetry Explorer

**LOCALLY_VERIFIED for the frontend and replay paths** · 2026-12-14 · AF-001, AF-009, AF-010, AF-011, AF-012. [Draft PR 9](https://github.com/Kgray44/Astral-Forge/pull/9) stacks on [Phase 1](https://github.com/Kgray44/Astral-Forge/pull/3) including First Ignition through `6a2f4ee`. The [Sentinel v1 contract](https://github.com/Kgray44/Astral-Forge/blob/ec56e67/docs/design/sentinel-v1.md) landed in main via #2. Phase 1 acceptance, physical qualification and owner visual review remain open.

See [high-cardinality browsing and the T10 registration port](explorer-scale.md) for the separate discovery budget, full Windows inventory, hosted measurements and acceptance checks.

## Walkthrough

1. Follow the [native build guide](../operations/ignite-the-core.md). Open **Signals**. Search by device, metric, source or quality. **Hardware** drills through domain, device and family to the filtered catalog. Use the selectors to refine unit, source and capability. **Clear** returns to all signals. Arrow keys, Home, End and Page Up/Down move within the metric list.
2. Select a name for its latest observation, age, unit, quality, origin, verification and **Raw provenance**. The clock beside a native signal opens the existing single-series History reader. Plus pins a trace. A dash means no displayable reading. Zero is a value. Unmapped thermal zones retain their own identity.
3. **Dashboard** compares up to six signals on a shared time axis with independent scales. Pick a 30–300 s span, line or point display and refresh period. Select a graph or move the keyboard slider to freeze the end time. Each lane reports its nearest actual observation inside its freshness tolerance. **Live** resumes. **History** queries committed Phase 1 samples one lane at a time, with previous and next windows. Missing or damaged data remain explicit. The native archive cannot serve browser-only metrics.
4. Name and save up to 12 dashboards. They store IDs and display preferences locally, without readings or paths. Restore with the saved dashboard selector. Update by name or delete the selected collection. **Providers** shows reported dependencies, privileges, conflicts and health where supplied. Set a live source's trace cadence independently to every sample or 2, 5 or 10 seconds. Save the dashboard to keep the setting. This configuration samples the observed stream for plotting. Latest readings remain current. Physical polling, pause and shutdown stay under native ownership.
5. **Timeline** shows latest exceptions and the last 256 events, including quality changes, collection gaps, loss and structured events. Open a finding to inspect its signal. Findings describe observed conditions and do not assert causes.
6. **Recordings** reads user-selected local files into memory. Select two completed repetitions of the same First Light case for result deltas and observation means with sample counts. Two Sentinel tapes compare matching gauges, scoped by provider, version, device, source, class, original ID, semantics and unit. Check workload and environment manually. The UI makes no causal or improvement claim. **Explore recording** opens its separate catalog, timeline and synchronized charts. The header always labels collector state. **Return to live**, then **Close file**, releases a recording. Leaving Signals releases imported files.
7. **Overhead** reports collector counters alongside six frontend signals. Select one to inspect or pin it. Input events contribute timing only. No input contents are captured. There is no hardware control, elevated operation or additional sensor engine.

## Sources and limits

| Source | Interpretation |
|---|---|
| Phase 1 snapshot and history | Existing Tauri commands. Millisecond batches normalized once for comparison. Map keys, units, source, quality, device aliases and available timestamps retained. Attribution before Phase 1 normalization is unavailable. Gaps, resets, replacement, clock discontinuities and missing data break lines. |
| Sentinel v1 | Separate microsecond reader for closed SDK Tape JSON, response-envelope JSONL and discovery plus subscription page envelopes. First discover the exact generation. Cursor loss breaks continuity. Responses without provider identity, such as Health, require a single provider. Re-discovery starts a fresh series for the new descriptor. The latest catalog is shown. |
| First Light | Lab JSONL from the repository's Python harness, with PDH, NVML index zero and psutil. Selected result fields only. The sample clock is UTC seconds. Per-sensor intervals and durable device identity were never recorded. |
| Astral Forge UI | Local v1 catalog and batches. Web Performance timestamps measure ingestion, publication through a React layout effect, arrival through that effect, and input to the next animation callback. Also reports p95 callback spacing and the optional Chromium JS heap estimate. No process RSS or GPU presentation inference. |

The Phase 1 and replay views keep a bounded current catalog, visible rows plus overscan, and at most 601 live points per subscribed series for six lanes and the inspector. The separate scene buffer keeps only the 30-second topology inputs. The WebView still receives the Phase 1 snapshot as a whole. The monitor and display clock stop when hidden or minimized. In-flight history responses are ignored after cancellation. Collection continues independently. The browser reader permits two files up to 8 MiB each, 8,192 series, 65,536 observations per file and 4,096 batches per SDK tape. Oversize imports fail explicitly. Non-numeric observations and unsigned counters outside safe JS integer range retain their exact representation in provenance. No lossy counter plot or interpolated reading is generated.

The existing private React Bits Pro Astral Shell, Staggered Text and Particle Chart composition remains available. Explorer uses the heading reveal and the real CPU/GPU/RAM load chart only with valid data and animation enabled. Workspace changes reuse the 360 ms entry transition. Selection replaces the old reveal. Pause, flat view, reduced motion and visibility suppress decorative motion. No second WebGL scene or dependency was added. Keep vendor source, bundles and captures private. Public CI uses the plain fallback.

## Validation

Frontend source `1bc7243` on Windows, Node 24.18.0, Python 3.12.10, Playwright 1.59.0, Chromium 147.0.7727.15. Run the following from the checkout after admitting disk use.

```powershell
npm run check
node build.mjs --plain
node build.mjs --native --plain
python -B probe/explorer_check.py
# With preexisting authorized assets and private recording paths
node build.mjs --native
python -B probe/explorer_check.py --video --lab $lab --native $native --tape $tape
```

All 16 Node tests and type checks passed, including the full 8,192-entry native catalog plus six interface signals, subscription loss, exact counters, denied and unsupported readings, provider disappearance, recovery, stale data, malformed imports, bounded retention and shutdown. The provider contract fixture is [psapi-process-count.json](https://github.com/Kgray44/Astral-Forge/blob/ec56e67/crates/sentinel/tests/fixtures/psapi-process-count.json). The other inputs are existing, private, unmodified reference captures.

The licensed frontend journey used a clearly labeled synthetic snapshot/history transport. It exercised hardware drilldown, search, keyboard focus at the last row, at most 24 mounted rows in the 6,010-entry case, save and restore, history scrub, provider cadence, findings, overhead, reduced motion, 640 px width, 2× DPI, suspend and restore. Local screenshots and motion are under `output/playwright/t9-1797277059025012100/`. Actual recordings were opened through the file picker in that journey.

| Replayed evidence | Observations and boundaries |
|---|---|
| First Light lab, suffix 1797272672569182200 | 27 metrics, 3,942 observations, 33 completed runs. Checked paired results and replay. |
| Phase 1 native, suffix 1797275551450486500 | Six batches with 54 metrics each. CPU die, fan, iGPU and NPU utilization unsupported. The original [reference-laptop capture](ignite-the-core.md) was incomplete. Replay does not complete hardware qualification. |
| T0 Windows process-count tape | Five recorded observations for one operating-system gauge. No live process enumeration in Explorer. |

## Measured costs

[Windows workflow 49373570531](https://github.com/Kgray44/Astral-Forge/actions/runs/49373570531) at `d5f12d3` passed Rust tests, native compilation and WebView2/tray smoke. Its separate synthetic timing step used the public frontend and headless Edge 158.0.4370.61. Three consecutive 1.19–1.20 s Overhead windows per catalog, 1 Hz feed, 500 ms visual setting. Values below are observed ranges. Input was missing in one small-catalog window. The first run preceded the hardware tree, scene-buffer reduction, sampling and timestamp refinements.

| Catalog | Publish to layout effect | Arrival to layout effect | Input to callback | p95 callback interval | CDP layout per window | CDP used JS heap |
|---|---|---|---|---|---|---|
| 10 | 0.2–0.4 ms | 107.9–483 ms | 11.5–12 ms | 16.7–16.8 ms | 0.71–0.90 ms | 6.55–7.01 MiB |
| 6,010 | 0.4–0.6 ms | 107.1–357 ms | 12–14.1 ms | 16.7–16.8 ms | 0.75–1.01 ms | 10.84–22.33 MiB |

Large-catalog ingestion took 3.5–4.1 ms in these windows. Browser heap estimates were rounded to 9.54 MiB in every window. CDP heap readings above show the variation. Timing samples are emitted by the interface provider and read from the Overhead view. CDP independently samples layout and heap. The step runs on an isolated hosted worker after compilation, without starting local benchmarks. See the same step on the latest PR run for results after subsequent changes.

These short measurements include the observer itself. They cannot establish native display frame time, power cost, game impact or a physical performance baseline. No new physical sensor engine, connected-peripheral test or tuning was run. The directory now has a T0 read adapter. Production provider registration and Echo retention for provider generations still need integration. Keep Phase 1 as the sole polling owner until adoption. Rollback is the preceding Phase 1 UI build. No database migration is involved.
