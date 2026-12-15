# ASTRAL FORGE

**Adaptive Performance Intelligence & System Observatory**

*Observe. Understand. Refine. Transcend.*

Astral Forge is a local-first Windows observatory. Follow a reading from a hardware component to its source, inspect gaps in the data, and compare live behavior with saved history.

**Phase 1 · Ignite the Core is in progress.** The native desktop is available for review. The default branch still runs the First Light browser prototype. Both focus on observation. Automatic tuning belongs to a later phase.

| Start here | What you can do |
|---|---|
| [First Light on `main`](#run-first-light) | Explore live readings on the reference laptop and review the [portable baseline](docs/evidence/first-light.md). |
| [Sentinel and Echo on `main`](#replay-a-sample) | Inspect a recording without launching the UI or polling the machine. |
| [Native desktop source](https://github.com/Kgray44/Astral-Forge/tree/2e9ee1904c8d4e9cf78bd384f9a8a14e38531967) | Review the integrated Windows build with a tray collector, local SQLite history and Telemetry Explorer. |
| [Phase 1 follow-up #28](https://github.com/Kgray44/Astral-Forge/pull/28) | Follow the latest desktop review and offline visual checks. |

## Explore the native desktop

Use the [Windows build and recovery guide](https://github.com/Kgray44/Astral-Forge/blob/2e9ee1904c8d4e9cf78bd384f9a8a14e38531967/docs/operations/ignite-the-core.md) from the same revision as the desktop. The public build uses `node build.mjs --native --plain` before the Rust build. Licensed React Bits Pro components and local production media stay outside Git.

1. Select a component in **System Core**. Open **Hardware Atlas** to inspect individual signals.
2. In **Signals → Catalog**, search for `GlobalMemoryStatusEx` and pin **Available** to the Dashboard.
3. Switch **Dashboard** to **History** to inspect committed memory samples. Check **Timeline** for gaps and **Observation** for collection intervals and dropped batches. Treat missing readings as gaps.
4. Pause motion to keep collecting with fewer visual effects. Close the window to keep the native collector in the tray. Choose **Exit Astral Forge** in the tray to stop collection.

The [integration PR #16](https://github.com/Kgray44/Astral-Forge/pull/16) and [delivery PR #23](https://github.com/Kgray44/Astral-Forge/pull/23) track the desktop. The [provider matrix](https://github.com/Kgray44/Astral-Forge/blob/2e9ee1904c8d4e9cf78bd384f9a8a14e38531967/docs/operations/fusion-t10.md#dependency-and-ownership-matrix) explains which readers are active, opt-in or unavailable. Standard uses passive graphics discovery. It leaves direct GPU temperature collection off.

[Hosted Windows checks](https://github.com/Kgray44/Astral-Forge/actions/runs/49473266006/job/152298613545) exercised the public desktop, replay and rendering suspension. [Independent qualification](https://github.com/Kgray44/Astral-Forge/pull/13) tracks the remaining work, including recovery on real hardware, display smoothness, whole-system overhead, sensor accuracy and owner review. Phase 2 has yet to start.

## Replay a sample

With Rust and Cargo installed, check storage headroom and run this in PowerShell at the repository root on `main`. Cargo may download dependencies on the first run.

```powershell
$sample = 'crates/sentinel/tests/fixtures/psapi-process-count.json'
Get-Content -Raw -LiteralPath $sample | cargo run --locked --manifest-path crates/echo/Cargo.toml --bin echo-report
```

Echo reads the [recorded Windows process count](crates/sentinel/tests/fixtures/psapi-process-count.json) into memory and prints a JSON report. The [five readings](docs/evidence/sentinel-v1.md) range from 457 to 475 processes. Check the series, units and quality counts before comparing values. The [replay guide](docs/design/echo-t7.md#inspect-a-recording) shows how to select one series.

<details>
<summary>Historical status at the <a href="https://github.com/Kgray44/Astral-Forge/pull/1">First Light handoff</a></summary>

> **Phase 0 · First Light** is locally verified on the reference Windows laptop. It includes a live read-only observatory, bounded synthetic probes and a portable AC baseline. The broader experience below is the product direction. Phase 1 remains planned.

</details>

## The experience

Open a living, spatial command center driven by real hardware telemetry. Explore the CPU, GPU, memory, storage and thermal system; investigate historical workload sessions; build synthetic benchmarks; compare optimizations; and select specialized performance profiles or let Nexus AutoTune adapt continuously within verified safety boundaries.

This is the long-term design. The [phase plan](docs/roadmap/phase-plan.md) puts observation and local history first, followed by repeatable experiments, workload recognition, thermal modeling and reversible performance profiles.

| System | Purpose |
|---|---|
| Sentinel | Hardware and process telemetry |
| Spectrum | Workload recognition |
| Helios | Thermal and environmental intelligence |
| Echo | Automatic sessions and replay |
| Crucible | Synthetic workload laboratory |
| Overdrive | Controlled optimization experiments |
| Nexus | Profiles and continuous AutoTune |
| Oracle | Optional OpenAI-assisted analysis and API observatory |
| Horizon | Longitudinal performance intelligence |

## Echo history and analysis

The [T7 retention follow-up](docs/evidence/echo-retention.md) compares snapshot reads and compressed rollups with the previous storage format, including interruption and storage pressure tests.

Use [Echo T7](docs/design/echo-t7.md) to inspect a Sentinel recording locally, query retained evidence and compare matched trials. The [validation record](docs/evidence/echo-t7.md) covers replay and failure recovery. The [durable history study](docs/evidence/echo-durable.md) measures 1,000–10,000 active synthetic series with simultaneous readers and retention. The [T10 handoff](docs/design/echo-t7.md#t10-storage-handoff) describes one Echo writer, read-only queries and owner-configured reserves.

## Sentinel v1

The [T0 integration guide](docs/design/sentinel-v1.md) covers provider contracts, isolated workers, replay and the Phase 1 bridge. The [local evidence](docs/evidence/sentinel-v1.md) separates Windows observations from synthetic tests. From the repository root after checking storage headroom, run `cargo test --locked --all-targets --manifest-path crates/sentinel/Cargo.toml`. The library has no startup task or hardware controls.

[T5 diagnostics](crates/etw/README.md) adds opt-in Windows event tracing and Sentinel replay. [Local results](docs/evidence/etw-t5.md) distinguish memory captures from access-denied providers and simulated event analysis. The [permission matrix](docs/evidence/etw-access-t5.md) covers all 11 profiles and single-session admission for T10.

[T6 on-demand profiling](crates/profiling/README.md) reads Windows task cycles and imports selected Intel PCM and Nsight Systems exports. The [feasibility matrix](docs/design/profiling-t6.md) and [verification results](docs/evidence/profiling-t6.md) explain coverage and hardware limits.

## Design principles

- Real measurements, never fabricated telemetry.
- Reproducible experiments before optimization claims.
- Local safeguards and control with optional cloud reasoning.
- Continuous evaluation, selective and reversible action.
- Cinematic, ethereal motion designed into the product from the first vertical slice.
- Minimal monitoring overhead, especially while gaming.
- Private operational data stays local by default.

## Documentation

Start with the [documentation index](docs/README.md), then the [governing charter](docs/governance/charter.md), [phase plan](docs/roadmap/phase-plan.md), and [experience design](docs/design/experience.md).

## Run First Light

First Light is the locally verified read-only prototype. Start only when the native collector and competing sensor readers are inactive. From the repository root on the configured AERO X16, run `python probe/observe.py open`. Select a node, enter Hardware Atlas or search Signals by metric or source. Tab and Enter operate the controls. Flat view and pause limit motion. Close the dedicated browser to end collection. No listener, startup task or tuning service is installed.

For a fresh Windows checkout use Python 3.12, Node 24 and Playwright Chromium. Check storage headroom first. This feasibility build has reference-machine labels and English counter paths.

```powershell
python -m venv .venv
.\.venv\Scripts\python.exe -m pip install -r requirements.txt
.\.venv\Scripts\python.exe -m playwright install chromium
npm ci --ignore-scripts
npm run build -- --plain
.\.venv\Scripts\python.exe probe/observe.py open
```

The command above selects the public visuals. Licensed users can run `npm run licensed` with `REACTBITS_LICENSE_KEY` supplied privately, then `npm run build`. Keep the key, `dist`, `restricted-assets` and all captures private.

## Verify and reproduce

These commands describe the original First Light setup. Keep live collection and physical tests separate from the native desktop. Review the [safety and privacy requirements](docs/governance/safety.md) and confirm current hardware, storage and stop conditions before any live run.

- `python -m unittest discover -s probe` runs the isolated safety tests. `python probe/observe.py journey` captures the live walkthrough under output/playwright. `python probe/display_check.py` checks high DPI and a labeled missing-sensor fixture. `python probe/cost.py` compares observer modes.
- Run `probe/inventory.ps1` locally for capability checks. Inspect the [evidence and bounds](docs/evidence/first-light.md) before testing. The lab assumes this reference laptop, AC, checkout on C, writable D and the local ReserveGuard. Keep the terminal visible. Stop with Ctrl+C or create `captures/STOP`. Input cancels the current case and subsequent cases wait for idle.
- Reproduce the baseline only in a quiet window with `python probe/lab.py --start storage-C storage-D development mixed idle single dual burst memory raster compute`. Use `python probe/report.py <completed-jsonl>` and `python probe/storage.py <completed-jsonl>` on the resulting private file in captures.
- See the [stack decision and Phase 1 recommendations](docs/decisions/0001-first-light.md). Owner review and connected home hardware calibration remain open.

## Repository scope

This repository contains source and engineering documentation. Credentials, personal telemetry, machine-specific captures and restricted third-party assets must not be committed. Public visibility is not an open-source license; licensing and redistribution decisions remain with the owner.
