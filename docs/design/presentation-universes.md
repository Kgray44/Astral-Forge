# Presentation universes

A universe owns the way a person sees and navigates the same computer. The first two are Astral, the orbital observatory, and Emberwild, a woodland built around a fractured amber seed. This extends the [experience direction](experience.md) while retaining Astral as the default. The Windows native entry point is the integration target. The historical First Light browser prototype remains unchanged.

## Ownership and lifecycle

| Owner | Responsibility |
|---|---|
| Rust Engine, Sentinel and Echo | Measurement, device identity, policies, permission boundaries, recording and history. Only the existing observation controls can change collection. |
| Native App | One Session and useFeed for both universes. A snapshot keeps its original keys and batch clock. Charge IPC and pending projection time before publishing a new batch. Suspend presentation on host and document events. |
| [Universe registry](../../ui/universes/registry.ts) | Identity, route labels, capabilities, alternatives, budgets, settings validation, presentation input, diagnostics and mount/update/dispose contracts. |
| [Gallery](../../ui/universes/Gallery.tsx) | Choose with a native dialog. Remember independent modes and validated presentation settings under astral.universes.v1 in local WebView storage. Bad or future fields fall back individually. Storage failure leaves a temporary selection and a notice. First Ignition keeps its existing keys and skip behavior. |
| Shared tools | Keep Explorer and Archive at stable positions across switches. Preserve dashboard, provider views, replay selection, history window and scrub position. The header, startup controls, warnings, caption, collector counters and diagnostics remain accessible. |
| [Emberwild](../../ui/universes/emberwild/Experience.tsx) | Physical stage, route set pieces, text equivalents, device selection and settings. Receive the binding from App. The renderer has no path to invoke commands. |

Mount a stage only for the selected spatial environment. The public build embeds the module in the offline bundle and defers its execution and geometry allocation until needed. Stage updates reuse the same renderer across all five locations. A structural budget change replaces it. Time of day, weather, season, light, fog, readings and camera goals are in-place updates. Invalidate outstanding imports on removal. Stop timers and animation callbacks, disconnect resize and pointer listeners, delete timer and sync objects, dispose instances, buffers, maps, materials, environment target and shadow, then release the WebGL context and remove the canvas. Sound uses its own optional, bounded Web Audio graph and closes on suspension or exit.

Astral keeps its existing composition and renderers, including the Spatial optics integrated in #35. Preserve compatible focused nodes between universes. Additional Emberwild devices have no invented Astral equivalent. Suppress focus when the source, device, name or unit changes. Hardware without stable identifiers retains the discovery limits of its provider. Workshop returns to Core when changing to Astral. Presentation cannot stop the native sampler or delete history.

A future universe should register a manifest and local preference namespace, map shared routes at the shell, and mount its own component with a read-only projection. Use the same lifetime contract for any continuous renderer. A DOM-only universe needs no camera or GPU. Add a gallery illustration, keyboard alternative, profile ceilings, failure tests and a resource register. Do not branch the collector, fork Explorer or issue a new acquisition on each frame.

## Art and interaction

On a recognized software renderer the stage releases its initial context before allocating the scene. Folio opens immediately. The user can opt into CPU rendering for this desktop session. A visible window that loses focus keeps live readings and stops ambient motion and sound. A hidden or minimized window suspends rendering. This keeps tray controls and acquisition independent of frame scheduling.

The breached gate and stream establish scale. An ochre stone foundation, split-leaf seal, broken bronze circles, moss, moving water and the directional sun connect the locations. The warm seed and cool leaf shadows separate light sources from numerical inlays. The [woodland register](emberwild-woodland.md) and [relic register](emberwild-relics.md) cover the shaders, envelopes and artistic decisions. The [binding specification](emberwild-bindings.md) defines supported mappings, attribution, gaps and interpolation. There is no game extraction or supplied game artwork.

| Location | Operation |
|---|---|
| Sanctuary | Select a stone by ray or device index. Hover damps drift. Open Details for exact precision, source, quality, device and UTC. Escape or Overview returns. Heart of the Forge isolates the seed. |
| Ancient Archive | Arcades receive the instruments. Inspect channels on the paired slab and in the scrollable ledger. Processor marks follow available labels. Open a recorded signal or the full catalog. |
| River of Time | A brass waterwheel and stream carry present readings. The full existing Signals workspace below handles scaled charts, pins, comparisons, replay, timeline, cursor, gaps, diagnostics and observation. Its live and replay labels remain authoritative. |
| Chronicle | A book on a lectern follows the selected committed sample. The chart keeps the entire chosen window. Jump between recorded runs within that window or locate a marked gap. Cross-window and prior session comparisons remain in the River dashboard. No fictitious benchmark or warning events. |
| Artificer's Workshop | The solar dial tracks illumination. Labeled brass controls adjust the scene in place. Opening the existing sensor settings is explicit. Graphics choices do not change the observation profile. |

The title uses a serif face and a leaf flourish. The licensed build uses the existing Staggered Text adapter on animated entry. Calm states go directly to the title. The graphic gallery emblems are original SVG illustrations. Data text uses dynamic masks with the local font stack, never decorative leaves over numbers. The keyboard path uses the same selection and focus camera as a pointer. High contrast, text scaling, reduced motion and Folio provide alternatives. A context loss, failed shader, failed initialization or resource fault leaves a visible reason and a retry action. Explicit Folio releases the 3D scene. The full engineering tools remain available in either mode.

Dawn, midday, sunset and night form a loop. Local time anchors them at 06, 12, 18 and 00. Cycle uses three minutes of presentation time per interval while animation runs. Rain is a local simulation. Winter and autumn modify the surface and particle response independently. Motion-off changes settle immediately. Audio starts disabled. Filtered noise provides wind and water, selection adds a short decaying note and optional activity adds a quiet resonance. No microphone, sample downloads, alert synthesis or recurring notifications.

## Asset rights and accounting

Original source includes the scene geometry, textures, camera, shaders, inlay masks, sound synthesis and SVG art. No new binary asset, font, network dependency, paid service or separate third-party rights grant. Redistribution follows project permissions. Existing Three.js and React dependencies retain their upstream terms. System Georgia is a font-family request only. The packaged IBM Plex Mono and Space Grotesk keep their existing font licenses. React Bits Pro remains a private build input. Public checks select the plain adapters. Do not distribute licensed sources, local bundles, score or production recordings.

The three landmarks share lathed posts, a torus, stones and wood primitives. A 512 × 128 oak grain, a 128² mineral map, a 64² contact mask, a 768 × 384 clock and two curved 768 × 704 vellum pages total approximately 7.43 MiB at RGBA8 with mipmaps. Static joinery and dial markings are instanced. The optional 256 × 128 sky probe uses 128 KiB before filtering. The mono sound buffer is five seconds of 32-bit samples at the Web Audio rate, about 0.92 MiB at 48 kHz. All are generated in memory. See the linked registers for geometry, texture dimensions and lower detail tiers. Source byte sizes are reproducible with `git ls-tree -rl HEAD -- ui/universes`. Diagnostics report generated arrays and estimated texture bytes separately. They exclude driver overhead, shader memory, shadow targets, loaded fonts and compositor surfaces.

See [verification and budgets](../evidence/emberwild.md) and the [delivery plan](../roadmap/emberwild.md).
