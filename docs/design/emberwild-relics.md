# Emberwild · the broken seal

The Heart is an amber seed caught between two halves of a copper leaf. The ribs bend around a bright fissure. Two stone rings carry interrupted cuts of the same inscription. A broken socket of basalt and bronze sits under the seed. Roots and small ferns grow into the old mechanism. Each nearby tablet has the same split rim, even when moved to its niche in the Ancient Archive.

## Physical language

| Family | Surface and movement |
|---|---|
| CPU | Granite and oxidized copper. The processor channel changes the cadence of the Heart. |
| GPU and integrated graphics | Faceted green veins in obsidian and a smaller pale moonstone crown. A matching temperature stone on the current shelf warms only its own adapter's inclusions. |
| Memory | A gathered amethyst crown. The animated lit region spreads from the center with occupancy. |
| Storage and network | Striated slate and blue-green lichen. Cyan particles travel from the Heart to the receiving stone. Gold particles return from a writing or transmitting stone. |
| Battery and power | Amber tips and molten inclusions. Only measured signed pack rates can add directional flow. |
| Thermal, cooling and NPU | Basalt with red fractures, a green wind-worn edge and a violet cut seal. Watt readings remain labeled as meters. |
| Unassigned | Neutral mineral and bronze. An unknown zone cannot drive an identified processor's temperature. |

[Binding semantics](emberwild-bindings.md) govern every number. The normal amber pilot light, idle movement and mineral glints carry no measurement. A generic alert can change the Heart's color. The shell supplies the actual warning text, independent of the 3D scene. The secondary tablet shows the selected source and time, then up to four related rows. If Windows reports physical core indices, up to eight hewn blocks each show up to two logical processors from that core. A processor group number alone cannot identify a core. The device ledger exposes the complete set of channels and original precision, including remaining cores and unassigned processors.

## Geometry, material and lifetime

The [mesh tools](../../ui/universes/emberwild/relics-mesh.js) build radial profiles as packed triangle arrays. [The seal](../../ui/universes/emberwild/relics-heart.js) and the [instruments](../../ui/universes/emberwild/relics-stone.js) share a seeded texture for diffuse grain, bump perturbation and roughness. Colored vertex bands mark recesses and metal fittings. The crystal shader approximates internal light with a refracted lookup direction, mineral striations, an edge term and a narrow glint. It avoids a second scene render. A warm point light hits nearby surfaces and a depth-tested additive sprite softens the center. These effects approximate transmission and scattering.

The inlay texture combines serif device names and tabular figures. Its alpha channel describes the chiseled recess and its dark wall. The surface shader uses that mask to shade the cut, vary roughness and vary gold highlights with the grain. It updates on changes to the displayed string, warning or focus, independent of the movement of the stone. No geometry rebuild accompanies a value change. Hover suppresses drift. Selection grows the focused stone from 82% to full scale, advances the pair by 1.27 scene units and lifts the adjacent slab over 377 ms, or snaps into place with motion off. A 455 ms slide moves the tablets into the Archive alcoves. Camera and input remain under the common renderer. The inspector intercepts hits through its surface.

| Resource | Eco | Balanced | Immersive | Showcase |
|---|---:|---:|---:|---:|
| Shared grain, square pixels | 128 | 256 | 384 | 512 |
| Per-stone inscription, pixels | 384 × 256 | 512 × 341 | 640 × 427 | 768 × 512 |
| Paired tablet, square pixels | 512 | 768 | 896 | 1024 |
| Maximum flow points | 0 | 96 | 160 | 224 |

These are ceilings at each profile's default texture and particle settings. The halo is 96 × 96. Eight inscription canvases, one secondary inscription and the shared textures remain available to [the current scene](../../ui/universes/emberwild/relics.js). Changes of family or block count dispose superseded geometry immediately. The renderer disposes all remaining resources when the universe closes. No separate animation loop, sampler or timed subscription exists here.

All listed meshes, cut patterns, materials, shaders and generated textures are original Astral Forge work. They ship as source in this repository, with no separate downloaded asset, third-party artwork, private library copy or new attribution requirement. The inscriptions use the existing IBM Plex Mono installation and system serif fallback. No system font file is distributed. Memory diagnostics count generated array and texture bytes separately from any actual driver allocation.

The [synthetic geometry test](../../ui/emberwild-relics.test.mjs) exercises all eight center raycasts across both arrangements and four tiers, finite coordinates, stale labels, geometry recycling, scope of the core topology and flow direction. It uses a canvas command recorder and real Three.js CPU geometry. Runtime visual and hardware evidence must be assessed separately.
