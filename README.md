<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/Kgray44/Astral-Forge/c85ca8d81c96ded9fa40eb33ab175146d8598d3b/branding/wordmark/horizontal-dark.svg">
    <img src="https://raw.githubusercontent.com/Kgray44/Astral-Forge/c85ca8d81c96ded9fa40eb33ab175146d8598d3b/branding/wordmark/horizontal-light.svg" width="540" alt="Astral Forge">
  </picture>
</h1>

<p align="center"><em>Observe. Understand. Refine. Transcend.</em></p>

**Astral Forge is a local-first system monitor for Windows.** Watch your PC respond as you work, play or render. Select a component, trace a reading back to its source and rewind to the moment something changed.

**[Windows preview source](https://github.com/Kgray44/Astral-Forge/tree/1b5154c4f28e38e5e9e29dd7e706498eedcef09a)** · [Get started](#get-started) · [What’s ready](#whats-ready) · [Roadmap](docs/roadmap/phase-plan.md)

> **Phase 1 · Ignite the Core** is in development. The Windows desktop is now on `main`. You can build the public preview from source and explore live signals and saved sessions. The licensed presentation stays private.

## Presentation universes

Choose **Presentation universe** beside the logo to switch between **Astral** and **Emberwild**. Both use the same live Sentinel session and Echo history. Astral retains Spatial and Flat. Emberwild places the readings in a woodland sanctuary with an amber Heart, engraved stones, a ruined archive, a river, a chronicle and an artificer's workshop. Use the artifact selector or click a stone, then open Details for precise readings. With motion enabled, drag in Sanctuary or Archive to look around an instrument. Release to return to the resting view. Press Escape to step back from inspection. Use the compass or Alt+1 through Alt+5 to travel. Click the water clock to unroll the signal register, or open Chronicle to scrub the ink trace. The amber seed in the Emberwild crest reopens the gallery.

The Windows build steps are unchanged. Emberwild starts at Balanced with audio off. If it detects a software renderer, it opens Folio to conserve CPU and offers **Enable 3D this session**. Choose Eco for lower cost, Gaming for on-demand draws or Folio to release the 3D renderer. Workshop remembers lighting, simulated weather, season, resource limits and accessibility preferences. Diagnostics separates drawing costs from acquisition. Review [the architecture and asset register](docs/design/presentation-universes.md) and [verification limits](docs/evidence/emberwild.md) before treating a frame limit as an achievable rate. The [completion ledger](docs/roadmap/emberwild.md#completion-ledger) separates working features from checks still needed on the reference laptop. The walkthrough film includes scripted jumps and capture stalls. The separate six-second camera study uses fixed time steps. Neither measures live display smoothness.

## A tour of your machine

**System Core** opens on a map of your hardware against drifting star clouds. Select a component to see its readings in the live inspector. Double-click a component to enter **Hardware Atlas**, or choose **Explore in Atlas** from the inspector. Isolate one disk’s traffic or see the individual logical processors behind the CPU average.

**Signals** is where you build your own view. Search the Catalog by name, device, unit or source. Pin up to six signals to a Dashboard, give the layout a name and save it. Open **Timeline** to spot interruptions or **Recordings** to explore a saved capture without starting a new trace.

**History** lets you step through saved readings while the inspector keeps showing what’s happening now. Zoom in on a time range, move between samples with the arrow keys and choose **Latest** to catch up.

### Follow a drop in available memory

1. Open **Signals → Catalog**, search for `GlobalMemoryStatusEx` and pin **Available**. Add CPU usage and disk reads alongside it.
2. Open **Dashboard** and switch from **Live** to **History**. Look for the point where available memory fell and see what else changed at the same time.
3. To revisit an earlier run, open **Prior session**, set the end time in UTC and choose **Find sessions**. Pick a retained run and open **Sample details** for the original timestamp, value and source.

## Make the view yours

In Astral, open **Startup settings** in the header. In Emberwild, use the sliders below the lantern. Mix either Astral centerpiece with either layout.

| Setting | Version 1 · Default | Version 2 |
|---|---|---|
| Centerpiece | **Starforge** at the center of the orbital map | **Globe** you can drag and release |
| Interface depth | **2D** with the instruments on a single plane | **3D Spatial** with raised instruments, an angled inspector and a wraparound console that responds to pointer movement |

Try **3D Spatial + Globe**. Tug the planet to one side, spin it across the night side and let go to watch it coast. The atmosphere catches the sunlight while the cloud layer drifts over oceans and mountain ranges. Choose **Starforge** to put the emblem behind an optical lens. Select a reading to light its cable and socket on the metal deck. These effects use WebGL 2 and fall back to vector artwork when unavailable. The planet is artwork. Its weather and lights don’t represent PC readings.

The licensed presentation adds the detailed 2D globe, falling beads in the usage meters and a score for **First Ignition**. The public preview uses a wireframe in 2D, static meters and a silent opening. Skip the opening with **Esc**, choose **Instant** for future launches, or switch the map to **Flat** for a simple list. Pausing motion leaves collection running.

## Choose what to observe

Open **Signals → Observation**, select a profile and choose **Apply profile**. Only one profile runs at a time. Start with one of these three.

| Profile | What you see |
|---|---|
| **Standard** | The default view tracks CPU, memory, disk and network activity, plus basic power and graphics state. |
| **Graphics** | Inspect GPU engine activity, dedicated and shared memory, NVIDIA power in watts and GPU temperature where supported. Astral Forge checks the adapter’s PCI identity before displaying its readings. |
| **Windows** | Explore processes, threads, displays, audio and events. The collector rotates through small groups to limit overhead. Short-lived tasks can pass between readings. |

For NVIDIA power, plug into AC, leave competing sensor tools closed and wait for the adapters to be awake. Select the wattage to inspect the driver’s original milliwatt reading. Temperature can be unavailable even when power is present. These figures come from the driver. CPU die temperature remains unavailable.

## How collection works

Your readings stay on your PC. **[Sentinel](docs/design/sentinel-v1.md)** collects readings independently of the window. Each one carries its source, time and quality. **[Echo](docs/design/echo-t7.md)** keeps a bounded local history in SQLite. A gap stays visible when a reading is missing. **Observation** shows delays and dropped samples so you can tell when the record is incomplete.

- **Close the window** to leave the native collector running in the system tray, including any active Graphics or Windows profile.
- **Pause Sentinel** in the tray to stop sampling temporarily. Choose **Exit Astral Forge** to shut down fully.
- **Manage history** locally. The default limits are seven days and 128 MiB for the database. Windows observations can include process and device metadata. See [storage and deletion](docs/operations/ignite-the-core.md#storage-and-recovery) before sharing records or clearing history.

## What's ready

| Stage | Progress |
|---|---|
| **Foundations on main** | First Light, the Sentinel telemetry contract, Echo replay and retention, opt-in Windows tracing, and on-demand profiling tools. |
| **Desktop on main** | Native tray collection, System Core, Hardware Atlas, searchable Signals, saved dashboards, prior-session history, customizable 3D views, and the Graphics and Windows profiles. A live memory reading matched after a full app restart. On the test laptop, the scene stopped animating while minimized and the collector kept sampling. The [hosted recovery and cost checks](docs/evidence/ignite-the-core.md#hosted-recovery-and-overhead-on-the-same-desktop-revision) cover the public Windows build. |
| **Windows tracing** | [Eight of nine profiles](docs/evidence/etw-uac-t5.md#earlier-functional-observations-on-the-aero-x16) have delivered events on the laptop. The session inventory check passed. Full Faults still needs a clean run with allocation and free events enabled. |
| **In progress** | Measuring frame pacing and battery impact on real hardware, checking accessibility and recovery after sleep or interruption, and reducing sample loss in very large inventories. The [verification ledger](docs/evidence/ignite-the-core.md) separates checks on the laptop from hosted Windows tests. The public preview ships as source. |
| **Next · Phase 2** | Crucible will add repeatable workload recipes and controlled performance comparisons. Automatic tuning is a later goal. Observation profiles leave hardware settings unchanged. |

The [telemetry roadmap](docs/roadmap/telemetry-plan.md) describes how Sentinel, Echo and the Explorer fit together. The [qualification guide](docs/design/telemetry-qualification.md) explains how to check a provider on real hardware.

## Get started

**Windows desktop preview** · [Download the source](https://github.com/Kgray44/Astral-Forge/archive/1b5154c4f28e38e5e9e29dd7e706498eedcef09a.zip) or browse [the preview revision](https://github.com/Kgray44/Astral-Forge/tree/1b5154c4f28e38e5e9e29dd7e706498eedcef09a). This is a source build for Windows x64. Follow the [Windows prerequisites](docs/operations/ignite-the-core.md) and [desktop and worker setup](docs/operations/fusion-t10.md#build-and-reproduce). The public version builds without a React Bits Pro license.

**First Light** · For the original browser prototype, see [Windows setup](https://github.com/Kgray44/Astral-Forge/blob/99ff7261b51874260c725463cab2943710f06f1b/README.md#run-first-light). Close its dedicated browser to end collection.

[Documentation](docs/README.md) · [Safety and privacy](docs/governance/safety.md) · [Desktop progress](https://github.com/Kgray44/Astral-Forge/pull/32) · [Independent evaluation](https://github.com/Kgray44/Astral-Forge/pull/13)

Private recordings, credentials, licensed components and production media stay outside Git. Public access to this repository does not grant redistribution rights.
