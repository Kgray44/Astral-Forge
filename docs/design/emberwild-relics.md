# Emberwild · the broken seal

The Heart is an amber seed caught between two halves of a copper leaf. The ribs bend around a bright fissure. Two stone rings carry interrupted cuts of the same inscription. Roots and ferns grow into the old mechanism. Instruments surround it at four depths. Tall, leaning standards rise behind low carved cups in the clearing. In the Ancient Archive, the instruments fit into brass-bound masonry niches.

## Heart of the Forge

The [Heart](../../ui/universes/emberwild/relics-heart.js) has one closed, curved amber shell with a slight twist and a furrow between its copper ribs. Its seven courses share vertices along twelve meridians. This gives the polished skin continuous normals while retaining the previous 168 triangles. Six tapered tendrils curl over the shoulders.

The shader bends a viewing ray through an ellipsoid fitted to the seed. A longer path attenuates blue and green more strongly than red. Near the front, small bubbles catch the light on one edge. Deeper in the seed, folds in the resin cross a luminous vein. The smooth stone field already shared by the instruments supplies the mineral detail at three depths. The moving sun catches the skin, with softer highlights in rain. Transmission and canopy reflections are approximations in a single opaque pass. There is no second scene capture or added light.

Erosion crosses the broken rings and their bindings. Uneven chips interrupt the plinth's projecting rims. The rock grain follows the broadest plane of each face, including the exposed ends of the broken seal. Damp stains, lichen and worn lips use the existing vertex colors. The [geometry test](../../ui/emberwild-relics.test.mjs) checks the shell's winding and closure, a front ray, shared texture identity and the response to weather, absent activity and warnings. Visual quality and GPU cost require a rendered run.

## Physical language

| Family | Instrument and response |
|---|---|
| CPU | A meridian cage carries an azimuth wheel with graduated copper teeth. Processor time changes its pace and the cadence of the Heart. |
| GPU | Emerald splinters rise from broken obsidian. A matching temperature stone on the current shelf warms only its own adapter's inclusions. |
| Integrated graphics | A hammered crescent cradles three moonstones. Its outer rim turns with activity. |
| Memory | An amethyst fan opens above a tapered seat. The lit region spreads outward with occupancy. |
| Storage | Two bronze hoops bind the outer slate layers. A fluted drum turns in a pair of bearings on the right edge. |
| Network | A blue-green tuning fork flanks the central inscription. Cyan points travel from the Heart toward a receiving or reading instrument. Gold points return from a writing or transmitting instrument. |
| Battery and power | Amber lanterns have fluted eaves and a pointed drop. Only measured signed pack rates can add directional flow. |
| Thermal | Broken basalt vents and a brass collar surround a mineral fire. |
| Cooling and NPU | A wind rose, a pierced neural seal. Watt readings remain labeled as meters. |
| Unassigned | Neutral mineral and bronze. An unidentified zone cannot drive a processor temperature indication. |

[Binding semantics](emberwild-bindings.md) govern every number. The amber pilot light, idle glints and decorative engraving have no engineering scale. A warning can change the Heart's color. The shared shell also provides the actual warning text, independent of the 3D scene.

## Selection and inspection

Each instrument has a curved insert, a casting, mineral inclusions and a movable mechanism. The [sculptures](../../ui/universes/emberwild/relics-instruments.js) use a family-specific profile, fixed world position and relief. Their upper and lower inscriptions follow the arch of the casing. Picking any part selects the device. Hover steadies the instrument. Over about 417 ms selection brings it out of its socket into a pool of warm light. The other standards descend into the floor. Their instruments leave the pointer hit list immediately and stop repainting once hidden. The Heart stays above ground when opened on its own. The focused face bears the source, quality, compact reading and observation time in UTC. A spindle on its right unfolds up to four channel lenses over about 476 ms. Opening the field journal folds the lenses away. Switching to the Archive seats the same devices in niches over about 455 ms. Motion-off resolves each change immediately.

An explicit Windows core index and matching LP key identify the core and logical processor on a channel lens. A processor group number alone cannot establish shared topology. The journal retains access to additional channels and the underlying numeric precision.

Each channel has a different mineral, hinge depth and inclination. A shared leaf profile shapes both the stone and its folded bronze bezel. Four corners of each bezel reach inward to hold the stone. The petal colors identify the settings and have no quality or severity meaning. Two sprung straps connect the spindle to the back of the primary stone. The shared bronze mesh starts with the hub and straps. Each leaf adds its own pair of hinges and a 28-sector, three-band rim. The draw range ends at the last occupied socket on this page. A single lens hangs closer to the centre. An unsupported channel keeps its lens and status. A channel that does not exist gets no empty rim.

While a 3D instrument is selected, the selector names it and shows the current quality. The stone and water clock show the last submitted sample. The accessible readings, timestamped journal and Folio follow the feed independently. This avoids a second number in the selector advancing ahead of the engraving when rendering is capped.

## Cutting a changed digit

[Inscriptions](../../ui/universes/emberwild/relics-stone.js) use a canvas mask on the instrument surface. The mask stores pigment multiplied by coverage so small mip levels retain fine serifs. The surface shader samples coverage on both sides of each groove along the direction of the inspection lamp. The near lip casts a narrow shadow, the far wall catches a glint and the recessed shape perturbs the surface normal. The same treatment cuts the small split leaves above and below the text. The canvas is redrawn when the inscription changes. Hover and focus can change its layout or finish. A changed reading never regenerates the instrument geometry.

[The cutting shader](../../ui/universes/emberwild/relics-etch.js) shares one 320 × 48 single-channel texture across the primary instruments and channel lenses. It encodes elapsed stroke distance along ten hand-drawn numeral paths at 32 × 48 texels each, using the nearest segment to assign times. At publication the presenter compares the displayed characters from the right and provides the changed digit indices, measured text advance and cap bounds. During the next 340 ms a warm cutting point follows each affected numeral, deepening its groove and lifting a few grains at its edge. The gold settles into the shadow of the cut. The paths approximate the typeface, while the actual glyph mask determines the final shape. This is a lighting approximation, without destructive mesh edits.

The full number appears immediately as an illuminated guide. A moving burr lifts the edge and the groove behind it sinks into the surface normal. The wall receives the inspection light only after the tool passes. A small negative bias on the pigment mip and a partial coverage curve retain the hairlines and tighten the numerals without raising the resolution of the entire scene. The tool samples the single-level path atlas explicitly so the slope calculation can run outside the moving tip.

Unchanged digits, separators and units remain steady. First samples, changed devices, changed sources or quality, unavailable data and reduced motion resolve immediately. A newer reading supersedes an unfinished stroke. A zero effect strength suppresses cutting. The presentation clock controls the effect, independent of acquisition and recording.

## Materials and lifetime

### Shadow and depth

Each stone face, casting and crystal is an opaque depth-tested mesh. A channel lens or vine in front of it can hide the surface. The inscription travels in the face UV coordinates and receives the same perspective division as the mineral bed. The type has a bounded light contribution so a dark canopy does not hide a reading. The material outside the cut responds to incident lighting, grazing angle, moisture and mineral grain. The shaft sits in two bearings and the stones close at their own sockets.

The storage drum turns about its own spindle. Turning the entire compressed hoop about the origin used to bring its back edge through the reading. The thermal collar turns about a vertical axle under the number. A family change resets the displaced pivot and both rotation axes. The geometry fixture aims 1,458 rays at nine points on the two writing surfaces from three directions through a revolution and a half-turn inspection hold.

A sample of the same woodland texture used by the soil and water follows each moving point up to the canopy. Daylight at the casting, bezel, seed, mineral and incised stone varies from cool shade to warmer openings. Dusk and rain reduce the pattern. The reflected terms receive a stronger tint in direct light than in indirect light. The luminous numeral guide, cutter, crystal charge and warnings keep their own intensity. The simplified horizon on each mineral uses the world's vertical even when the viewer tilts. The change costs one filtered texture lookup on these surfaces, with no new draw, light or texture.

With shadows enabled on hardware, face, casting, crystal, stand and chipped masonry enter the directional shadow pass. Compared with 4564538 the eight castings, eight crystals, floating fragments and stand hardware can add up to eighteen caster draws per shadow refresh. The crystal shaders receive the same filtered shadow as the housings. Rapid movement may outrun the periodic directional refresh.

With occlusion enabled, the [canopy model](../../ui/universes/emberwild/relic-shade.js) also follows up to eight actual world transforms. The soft darkening under each object broadens with height above a receiving vertex. The bright opening in the canopy changes direction through the day. The effect crosses sloping forest soil, rock cups and ledges, including during a camera move. It adds no shadow texture, draw or timer. This is an approximation of indirect light blockage. A software adapter omits the separate directional shadow map.

Drag horizontally or vertically over the Sanctuary or Archive to change perspective. Let go to return to the settled view. A drag beyond the click threshold never activates a device, even if the pointer returns to the starting point. Reduced motion, a disabled effect and Gaming leave the camera steady. Ordinary keyboard selection still brings each device to the same inspection position.

### Construction

The [mesh tools](../../ui/universes/emberwild/relics-mesh.js) build radial profiles as packed triangle arrays. [The seal](../../ui/universes/emberwild/relics-heart.js) and the instruments share a seeded texture for diffuse grain, bump perturbation and roughness. The crystal shader approximates internal light with refracted coordinates, mineral striations, an edge term and a narrow glint. A point light hits nearby surfaces and an additive sprite softens the center.

The opaque instruments pack a smooth layer of the stone into the grain texture's alpha before the fine pores accumulate. Each insert cuts the bedding at a different angle. Quartz follows the edge of a dark seam, with chalk and copper deposits concentrated near the bezel. Bronze tool marks cross the patina at a second scale. Rubbed metal reflects more of the canopy while oxide scatters the light.

The insert shader reuses the three former bump samples for the two groove edges and the second stone section. Roughness comes from the green channel of the first sample, saving a texture lookup. The shader divides changes in depth by the surface distance covered by a pixel before perturbing the normal. This lets an incised edge catch the outdoor key light and then the inspection lamp as it approaches. The stone and bevel use incident light. The reading guide and the cutting point retain their bounded light contribution.

Each main face stores four vertices and six 16-bit indices per quad. The two triangles share the diagonal, with separate normals across adjacent bevels. This takes 188 bytes per face quad, down from 264 bytes for six 44-byte vertex records. The castings and mechanisms share their diagonals too. Instrument crystals use local positions and omit the unused UV stream. One sample lattice serves successive octaves during grain generation. These changes preserve the texture dimensions, triangle count, shadow casters and light rig. Startup time, driver allocation and frame time require measurement on the target renderer.

| Resource | Eco | Balanced | Immersive | Showcase |
|---|---:|---:|---:|---:|
| Shared grain, square pixels | 128 | 256 | 384 | 512 |
| Per-instrument inscription, pixels | 384 × 256 | 512 × 341 | 640 × 427 | 768 × 512 |
| Per-channel inscription, pixels | 256 × 184 | 384 × 276 | 448 × 323 | 512 × 369 |
| Maximum flow points | 0 | 96 | 160 | 224 |

These are ceilings at each profile's default texture and particle settings. The halo is 96 × 96. [The scene](../../ui/universes/emberwild/relics.js) owns eight primary and four channel canvases plus the shared textures. A family change disposes superseded geometry immediately. The renderer disposes all remaining scene resources when the universe closes. No separate animation loop, sampler or timed subscription exists here.

The listed meshes, cut paths, materials, shaders and generated textures are original Astral Forge work. They ship as source in this repository, with no separate downloaded asset, third-party artwork, private library copy or new attribution requirement. The inscriptions use the existing IBM Plex Mono installation and system serif fallback. No system font file is distributed. Memory diagnostics estimate generated array and texture bytes separately from actual driver allocation.

The [synthetic geometry tests](../../ui/emberwild-relics.test.mjs) cover raycasts across both arrangements and four tiers, finite coordinates, stale labels, geometry recycling, device-specific temperature, explicit topology, channel pages, flow direction, return to the physical mount and digit-cut timing. They use a canvas command recorder, Three.js CPU geometry and shader source inspection. Runtime rendering, actual device behavior and visual acceptance require separate evidence.
