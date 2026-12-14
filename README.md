# ASTRAL FORGE

**Adaptive Performance Intelligence & System Observatory**

*Observe. Understand. Refine. Transcend.*

Astral Forge is a Windows-first, local-first workstation intelligence platform designed to understand how a computer is actually used, measure its behavior, and improve performance through reproducible engineering experiments.

> **Phase 0 · First Light** is locally verified on the reference Windows laptop. It includes a live read-only observatory, bounded synthetic probes and a portable AC baseline. The broader experience below is the product direction. Phase 1 remains planned.

## The experience

Open a living, spatial command center driven by real hardware telemetry. Explore the CPU, GPU, memory, storage and thermal system; investigate historical workload sessions; build synthetic benchmarks; compare optimizations; and select specialized performance profiles or let Nexus AutoTune adapt continuously within verified safety boundaries.

Astral Forge distinguishes an application merely being open from active foreground use and productive background work. It learns the machine's operating environments, including external cooling, and treats uncertain observations honestly.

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

[T8 qualification lab](qualification/README.md) exercises Sentinel and pinned provider revisions without starting hardware workloads. The [independent results](docs/evidence/qualification-t8.md#immediate-loss-at-the-desktop-limits) separate catalog size, subscriptions and history loss, including an immediate eviction with four full synthetic catalogs. See the [acceptance matrix](qualification/acceptance.json) for physical gates and the [T10 procedure](docs/operations/qualification-t10.md) for exclusive admission and full-system validation.

## Design principles

- Real measurements, never fabricated telemetry.
- Reproducible experiments before optimization claims.
- Local deterministic safety and control; optional cloud reasoning.
- Continuous evaluation, selective and reversible action.
- Cinematic, ethereal motion designed into the product from the first vertical slice.
- Minimal monitoring overhead, especially while gaming.
- Private operational data stays local by default.

## Documentation

Start with the [documentation index](docs/README.md), then the [governing charter](docs/governance/charter.md), [phase plan](docs/roadmap/phase-plan.md), and [experience design](docs/design/experience.md).

## Run First Light

From the repository root on the configured AERO X16, run `python probe/observe.py open`. Select a node, enter Hardware Atlas or search Signals by metric or source. Tab and Enter operate the controls. Flat view and pause limit motion. Close the dedicated browser to end collection. No listener, startup task or tuning service is installed.

For a fresh Windows checkout use Python 3.12, Node 24 and Playwright Chromium. Check storage headroom first. This feasibility build has reference-machine labels and English counter paths.

```powershell
python -m venv .venv
.\.venv\Scripts\python.exe -m pip install -r requirements.txt
.\.venv\Scripts\python.exe -m playwright install chromium
npm ci --ignore-scripts
# Licensed users only, with REACTBITS_LICENSE_KEY already in the private environment
npm run licensed
npm run build
.\.venv\Scripts\python.exe probe/observe.py open
```

Skip the licensed command for the public fallback. The build automatically uses local licensed assets when present. Keep dist, restricted-assets and all captures private. The existing laptop checkout uses an ignored project-local Python dependency directory instead of a venv.

## Verify and reproduce

- `python -m unittest discover -s probe` runs the isolated safety tests. `python probe/observe.py journey` captures the live walkthrough under output/playwright. `python probe/display_check.py` checks high DPI and a labeled missing-sensor fixture. `python probe/cost.py` compares observer modes.
- Run `probe/inventory.ps1` locally for capability checks. Inspect the [evidence and bounds](docs/evidence/first-light.md) before testing. The lab assumes this reference laptop, AC, checkout on C, writable D and the local ReserveGuard. Keep the terminal visible. Stop with Ctrl+C or create `captures/STOP`. Input cancels the current case and subsequent cases wait for idle.
- Reproduce the baseline only in a quiet window with `python probe/lab.py --start storage-C storage-D development mixed idle single dual burst memory raster compute`. Use `python probe/report.py <completed-jsonl>` and `python probe/storage.py <completed-jsonl>` on the resulting private file in captures.
- See the [stack decision and Phase 1 recommendations](docs/decisions/0001-first-light.md). Owner review and connected home hardware calibration remain open.

## Repository scope

This repository contains source and engineering documentation. Credentials, personal telemetry, machine-specific captures and restricted third-party assets must not be committed. Public visibility is not an open-source license; licensing and redistribution decisions remain with the owner.
