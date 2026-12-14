# 0001 • First Light runtime and motion

Accepted for planning, pending native proof. [Local results](../evidence/first-light.md) establish which adapters and interactions worked on the AERO. Phase 1 has not started.

## Decisions

- Keep the shipping target Rust + Tauri, React and TypeScript on WebView2. Cargo 1.99.1 and WebView2 158.0.4370.61 are present. The .NET runtime here exposed no SDK. Rust can share typed Windows bindings across a separate collector and desktop shell. C# remains a reasonable fallback if native counter work dominates. Bundling a browser via Electron or keeping the current Python + Playwright transport is easier for experiments but the measured browser tree warrants a smaller deployment trial. WebView2 cost, native build and installer feasibility still need measurement.
- This probe passes allowlisted values to a dedicated offline file page once per second. No listening socket, generic command handler, control broker or privileged service. The UI holds 30 seconds and marks a feed stale after 3.1 seconds. Missing fields retain gaps. Phase 1 should own the collector independently, with a bounded latest-state channel secured to the current user, versioned descriptors, monotonic sequence, boot epoch, UTC, source quality and drop counts.
- Start with PDH, Windows power APIs and dynamically loaded NVML. Use localized counter resolution and adapter LUID matching before reporting hybrid engine load. Enumerating ETW providers does not prove access, event accuracy or safe overhead. Reserve content-free, bounded traces for opt-in event investigations. Do not poll vendor CLIs or compete with PowerGear.
- Prefer SQLite with indexed batch time bounds and compressed payloads. SQLite 3.49.1 took 53,248 bytes for 96 JSON rows versus 16,384 for six zlib level 3 batches. Six durable commits in both cases. Three alternating comparisons took 24.21–26.55 vs 24.31–25.21 ms to write and 0.168–0.253 vs 0.249–0.272 ms to recover. All byte comparisons passed. Small, warm experiment. Validate range queries, crash recovery, bounded WAL and retention before committing to the codec.

## Motion contract

Private Pro account and authenticated starter registry verified on the laptop. Compared Astral Shell, Binary Orbits, Horizon Bloom and Luminous Filaments. The sphere supports a persistent topology without a second WebGL background. Registry CSS variants stay in ignored storage, bundled only for local use. No redistribution permission assumed.

| Trigger | Composition and timing | Interruption and fallback |
|---|---|---|
| First sample view | React Bits Pro Astral Shell, 1,250 nodes, custom corona and seeded sky. One second assembly. Fiber demand adapter requests rotation at 30 Hz, independent pointer updates. Drops to 540 nodes below 130 callbacks in 4 s | No blocking intro. Pause, lost focus, hidden, flat or reduced motion remove WebGL. Static orbital artwork remains in spatial mode |
| Live node activity | Original quadratic paths and compositor particles. One cycle per 6 s at baseline, up to 5× playback rate. Fraction of 100 for percentages and zone °C, 250 MiB/s disk read, 16 MiB/s receive and 10 W NPU. Display scales only | Browser updates rate without resetting position. Zero and missing values have no particle. Direction is schematic. No traffic link or safe limit implied |
| Selection and Atlas | 200 ms control state, 780 ms camera, 700 ms core scale, selected trace in focus. React Bits Pro Staggered Text reveals the heading over 360 ms with 45 ms word offsets | Last selection wins. CSS retargets, keyed heading replaces the previous transition. Text and samples remain immediate in still mode |
| Signals | React Bits Pro Particle Chart shows only real CPU, GPU and RAM percentages on a shared 0–100 scale, autoplay off. Exact table updates at sample time | Filtering, missing values or still mode remove particles. Search and source rows remain usable |

Graphite and indigo separate depth planes. Cyan denotes navigation, blue CPU, emerald discrete GPU, violet memory, turquoise storage and amber thermal. Labels, units, pressed state, outlines and focus carry meaning without hue. Space Grotesk and IBM Plex Mono are bundled locally. Costs below are scene-level. Component attribution and owner visual review remain open.

## Phase 1 work package, in order

1. Reproduce PDH/NVML side by side with the reference trace. Resolve units, counter resets, clock validity, localized paths, denied access and adapter identity. Show unavailable fields without substituting readings. Require boot, sensor-loss and unplug tests.
2. Deliver independent tray lifecycle, read-only IPC and bounded durable storage. Prove restart, corruption isolation, migration, pressure handling on both drives, deletion and time gaps.
3. Port Core, Atlas and searchable signals into the native shell. Retain a private licensed build path and keyboard / flat alternatives. Compare UI closed, open and hidden over longer matched windows with hardware frame traces and engineering throughput. Prioritize render cost and resident memory. Require owner walkthrough before visual acceptance.
4. Keep home qualification separate. With the actual OLED record connector, EDID-derived modes without identifiers, HDR/VRR, scaling, idle behavior and GPU routing. For the tray compare absent, connected-off and active speed steps with placement, ambient, AC and fan behavior matched. Verify whether it enumerates. On the home router identify link conditions locally, then measure approved LAN latency, jitter, loss and throughput under load. No external identity, cooling benefit or router result inferred here.
