# T9 · High-cardinality discovery

2026-12-14 · [Explorer PR #9](https://github.com/Kgray44/Astral-Forge/pull/9) on [First Ignition #3](https://github.com/Kgray44/Astral-Forge/pull/3). The production frontend and offline replay are locally verified. Hosted measurements use synthetic providers. Production registration, physical performance and owner visual acceptance remain open.

## Try it

Open **Signals → Directory → Local catalogs → Add files**. Select one Sentinel v1 file per provider. Read the accepted total and any rejections. Type words from the display name, device, original ID, source, class or unit. Choose **Topology** and drill through domain, device and family. Group by provider, unit, source, class or capability and select a row to add a filter. Remove a filter with its chip or use **Clear**. Page buttons cover the whole result. Arrow keys, Home and End move within a page. Choose a row for details and raw provenance. **Discard**, switching source or leaving Directory releases the local index.

Local catalogs show metadata. Open the corresponding file in **Recordings** for observations. The directory reads a standalone discovery envelope, the latest catalog in a single-provider response stream or the catalog in a tape. That step does not certify the observations or tape closure. The file reader also recognizes the original T1 reply archives. A raw T4 Catalog followed by Batch envelopes stays **INCOMPLETE** without verified capture completion. No physical benchmark result is inferred from that stream.

**Registered** shows providers supplied by the native host. It starts empty without T10 registration. The existing System Core chart continues on the right until selection. Choose one available signal to request its live values. Clear the selection to stop. The chart uses the existing Plot component and visual clock. The same shell, licensed motion, First Ignition startup and replay, reduced motion, suspend handling, Phase 1 collector and local storage remain in place. The worker is bundled locally. No new service, external asset, privilege or sensor dependency is required.

## Where the old ceiling belonged

| Scope | Decision |
|---|---|
| [Sentinel v1](../design/sentinel-v1.md) | Keep 8 MiB per frame, 8,192 descriptors and 8,192 devices per provider, 8,192 samples per batch. An individual provider may still omit tasks at its own limit. Directory counts only descriptors returned. |
| Scheduler, Hub and subscription transport | Keep 256 pending jobs, Hub limits of 64 MiB and 65,536 batches, cursor pages up to 256 batches subject to frame size. Explorer discovery does not fill the Hub with observations. |
| Aggregate discovery | Remove the accidental one-catalog limit across providers. The worker and native registry each admit up to 256 current sources, 131,072 series and 128 MiB of encoded input. The first exhausted budget wins. These are explicit backstops beyond the requested scale. Decoded objects and application RSS can exceed the encoded byte budget. Oversize or invalid input fails visibly. |
| Search and rendering | The original Catalog keeps its small facet menus (150 choices), 24-group hardware pages and 64 px virtual rows. Directory instead pages every group and metric in blocks of 128, with the same virtual row height and four rows of leading overscan. Search text is limited to 150 characters. |
| Live retention | Phase 1 still sends its whole snapshot. Its book covers 8,192 native signals plus six UI signals, six dashboard lanes and an inspector, up to 601 retained points per watched series and 256 timeline entries. Directory retains a separate single selected trace, up to 601 points. Only metadata is indexed for other providers. |
| Replay | Keep two open recordings, 8 MiB, 65,536 lines, 8,192 series and 65,536 observations per file, 4,096 batches per closed SDK tape. Larger inventories belong in Directory. It never automatically replays all opened provider files. |

A worker validates one provider at a time, normalizes searchable text and device keys once, and caches one match list for paging. A query or catalog change replaces the cache. Searches and picks each coalesce to the latest pending request. Only the current page, brief provider summaries and selected provenance cross back to React. Closing the view terminates the worker. A newer local generation replaces its entire predecessor after validation. Registration changes invalidate stale targets. Device filters follow the canonical T0 anchor across sources. Task creation ticks and boot identity separate reused IDs. Absence from the latest catalog retires a series. An explicit Gone sample, missing data, stale readings, denial and unsupported capabilities remain distinct.

## T10 handoff

Use [Directory::register](../../native/src/directory.rs) from the existing native host with a validated v1 Catalog and a bounded, nonblocking reader for one requested ID. Supply the existing host's age-adjusted latest Batch with exactly one sample, or return no data or an explicit fault. Keep the provider's exact ID, version, generation, anchor, source, timestamps, sequence and gap flag. The adapter checks these against T0 before forwarding a reading. Live replies remain v1 envelopes. Raw numeric counts outside JavaScript's safe integer range remain strings and never produce rounded chart coordinates.

Only native code can register or remove providers. Repeated identical discovery reuses the registration. Increase generation on descriptor or device changes. Call `remove` on disconnect. A new registration gets a fresh revision even if a worker restarts at generation one. The visible directory checks the small manifest every three seconds, transfers changed catalogs as binary IPC responses and hands buffers to its worker. A selected read waits at least 250 ms or the provider's default cadence, whichever is longer, after each response. Repeated latest sequences never reset freshness. This is a presentation read budget. T10 owns scheduling, access policy, health, cancellation and sampling. Do not run an adapter or wait on hardware inside a UI request. The webview has no registration or control commands.

The T10 integration branch at `beee11c` uses this registration API. A temporary combined Git tree with `26d976e` merged cleanly. Its Explorer TypeScript checks and all 22 combined Explorer tests passed, including generation restart, stale age, lost cursors, Echo history boundaries and shared anchors. This check did not start the production workers or qualify a combined native build.

## Reproduce

Use the normal [Windows setup](../operations/ignite-the-core.md) and check local storage admission before writes. For the frontend run `npm run check`, `node build.mjs --native --plain` and `python -B probe/explorer_check.py` with the repository Playwright dependencies. The functional journey covers two files totaling 8,196 series, keyboard access on the final page, exact task creation ticks, unsupported rows, filter drilldown, replacement, rejected downgrade and discard. Unit tests cover all four sizes, the 131,072 boundary, 300 task generations, malformed frames and removal. Native tests use `cargo test --locked --manifest-path native/Cargo.toml` in the Windows workflow.

With authorized private captures, pass the twelve T1 group JSONL paths to `node probe/directory_replay.mjs`, excluding the separate PDH inventory. Run it again with the five T4 events files. It reads existing files and checks each observation, stamp and sequence. The receipt prints counts only. Keep source files and any private UI captures out of Git.

| Existing input | Observed result |
|---|---|
| [T1 inspection](https://github.com/Kgray44/Astral-Forge/pull/12) · Windows 11 AERO X16 | 12 original group files unchanged, 18,011 descriptors in 141 pages, largest file 7,533,762 bytes. The licensed file picker reached the final row and found 8,190 thread and 6,920 process series. Replay matched all 35,395 observations in 18 batches. These are sequential snapshots. |
| Interrupted T4 recordings | Five files, 257 batches and 7,453 observations matched. Each retained incomplete status. No new capture or live trace was run. |

Private functional evidence under `output/playwright/t9-1797280734415355400/` includes the synthetic directory and the existing First Light, Phase 1 and SDK tape journey. Node 24.18, Python 3.12, Playwright 1.59 and Chromium 147.0.7727.15, licensed production asset build. The separate check of the original 12 T1 files ran offline with capture disabled. No provider identities or readings were uploaded.

## Hosted WebView2 scale test

The Windows observatory workflow builds the same desktop executable with the smoke feature. On an isolated Windows runner, `python probe/directory_ci.py` loads [the scripted journey](../../probe/directory_smoke.js). Production builds omit the synthetic provider, test commands and title reporting. No live stress workload, new driver, hardware scan or second collector is part of this test.

[Windows run 49387292510](https://github.com/Kgray44/Astral-Forge/actions/runs/49387292510/job/152001687710) passed on `5debd18` including First Ignition, tray startup and continuous collection across window destruction and reopening. The table uses the directory step from that run. The [sanitized numeric receipts](explorer-scale.json) also include the earlier directory step from [run 49385729078](https://github.com/Kgray44/Astral-Forge/actions/runs/49385729078/job/151996133503) on `d48d4a5`. Its separate tray test had failed on a Windows helper window before the Phase 1 fix. With direct unfiltered paging, the canonical device index and page-only group formatting, the measured 100,000-series topology path went from 140 to 62 ms across these two runs. Runner variation and the small sample prevent attributing the entire difference to one change.

| Synthetic series | First page ms | Full load ms | Search ms | Filter ms | Page ms | Topology ms | p95 frame interval ms | Long tasks |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 20,000 | 271 | 549 | 32 | 31 | 32 | 63 | 18.1 | 0 |
| 32,768 | 245 | 838 | 32 | 31 | 32 | 62 | 17.8 | 0 |
| 65,536 | 244 | 1,650 | 32 | 31 | 32 | 62 | 18.0 | 0 |
| 100,000 | 236 | 2,499 | 32 | 31 | 32 | 62 | 17.8 | 0 |

| Series | Page heap MiB | Native RSS MiB | Child RSS sum MiB | Catalog MiB/s | Selected observations/s |
|---:|---:|---:|---:|---:|---:|
| 20,000 | 10.6 | 59.4 | 469.7 | 14.96 | 4.00 |
| 32,768 | 12.8 | 69.0 | 457.7 | 16.09 | 4.23 |
| 65,536 | 11.8 | 93.2 | 539.0 | 16.36 | 3.79 |
| 100,000 | 11.4 | 118.1 | 563.8 | 16.50 | 4.16 |

Each tier opens a fresh directory worker in the same running app. A debug native host prepares independent v1 catalogs of up to 8,192 descriptors with eight series per process or thread anchor. The load clock runs from opening Directory through observed DOM completion plus a frame, excluding fixture construction. Effective IPC throughput divides serialized bytes by full load time, including native serialization, transport, worker validation, indexing and display. Each tier mounted 13 rows initially.

Five passes per tier run while a selected live synthetic gauge updates. Values are median wall times including frame waits for a near-tail ID search, selecting Unsupported, jumping to the last page and navigating from domain grouping into devices. The test also enters a family and verifies the leaf. It requires the plotted series to advance during the interactions and at least eight new observations per window. Rates use short windows and include display batching, so they can slightly exceed the nominal 4 Hz. They describe delivered throughput for one subscription. The 500 ms UI publication clock is separate.

Frame intervals come from animation callbacks during loading and interaction. The long-task observer counts tasks of at least 50 ms, leaving shorter stalls unmeasured. Chromium reports the page JS heap with precise-memory reporting requested. Worker allocations are outside that figure. psutil reads host RSS and the sum of child working sets at each receipt. These include the WebView runtime and shared pages, can double-count memory, and are neither peaks nor isolated directory costs. No inference about hardware sampling capacity, GPU presentation or sustained game impact follows from this synthetic check.

The remaining costs are full binary transfer and revalidation of each changed provider, retained descriptors and normalized keys, and linear scans on new free-text queries or broad grouping. Unchanged registrations avoid retransmission. High-frequency rediscovery should coalesce at the producer. A single oversized provider still needs a deliberate upstream partition or filter. No recording or IPC safety cap was raised.
