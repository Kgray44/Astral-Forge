# The breached gate · Emberwild woodland

See the [scan and lighting register](emberwild-scans.md) for the additional Balanced, Immersive and Showcase assets. The procedural system below also runs on its own at texture level zero. The far dome, when present, adds one draw and 1,520 triangles. The albedo derives from measured material photographs. The sun, sky and moving rain remain artistic simulations.

The left side of the arch has fallen, opening a path for dawn light. Roots catch the surviving stones and a branch spans the stream. The same trees, gate and river bend frame the instruments, book and workbench as the camera moves around the clearing.

## Grove asset register

The [woodland modules](../../ui/universes/emberwild/) generate the grove on mount. The repository terms cover the original meshes and shaders. Poly Haven provides the documented CC0 scans. Three.js remains the existing MIT dependency. The grove uses no extracted game assets or React Bits Pro source.

| Asset and authoring source | Method and scope |
|---|---|
| Terrain and composition · woodland.js | A shared elevation field keeps the instrument footings on the surviving foundation, cuts the stream bed and raises distant slopes. The grid uses finer spacing at the banks and wider spacing in the distance. Rocks and ground cover follow the rendered triangles, including on coarse banks. Close trees have buttress roots, vines and wind-bent boughs. Secondary branches grow from the shoulders of the near boughs. Distant crowns lean toward gaps in the canopy. Coppiced hazel and ferns follow the exposed bank behind the wheel. |
| Gate and vegetation · woodlandForms.js | Weathered blocks use chipped corners, recessed caps and irregular bevels. Paving and fallen fragments follow the terrain. Tree ridges share shading normals at the bark seam. The broad trunks blend the radial normal into the fluted surface. Each shoot spirals along a curved stem. Three pairs of edge vertices describe each leaf, from its rounded shoulder to its tapered tip. Surface derivatives supply the lighting normals along the midrib and across the cupped margins. Small bracket fungi with concentric ridges grow from the old trunks. Compact fern leaflets use two pairs of edge vertices and the same curved lighting model. Instanced sedges arc outward from their roots. |
| Surface detail and shade · woodlandSurface.js | A tileable texture stores stone grain, dappled light and a warped field of bark plates. The bark shader uses these plates for crevices, including over photographic albedo. Leaf veins fade when a blade is too small to resolve, including at grazing angles. Opaque leaf geometry gives the shadow its outline. Distant haze darkens under the canopy and speckled lichen breaks up the scanned stone. A second texture, enabled by occlusion, stores contact shade. One channel holds permanent shadows under rocks, plants, roots, columns and the plinth. Another holds the shadows of the Sanctuary instruments at their shared footing coordinates. The latter fades as the instruments leave, or switches immediately with motion disabled. |
| Water and air · woodlandAir.js | A strip samples the rendered bed at seven points across each of 85 sections. Signed depth weights gravel, tinted water and the narrow foam at the shore. The clearing, stream and suspended instruments use the same grain projection for canopy light. Ripples, the shallow bed, sky light and a narrow amber glint suggest reflections without a second camera. Instanced light shafts share the canopy pattern. A bounded point pool covers pollen, falling leaves and precipitation. |

The renderer owns the camera, sun, fog, lights and frame scheduling. It disposes the attached geometry, instances, textures and materials. The woodland never polls devices or schedules animation. Weather changes uniforms in place. Rain dampens surfaces, sun height changes shaft strength, autumn tints foliage and snow whitens upward faces without simulating accumulation. Cooling activity modulates a travelling gust. A faster ripple moves the tips. Cached shadows use a smaller wind amplitude to reduce visible separation between updates. Aggregate activity modulates the amber glint near the Heart. Missing inputs add no gain.

## Resource envelope

Small gravel uses the original unit sphere positions to blend the surface normals across shared edges, even on the twenty-triangle stones. A smaller contribution from the eroded faces keeps the creases visible. The change preserves the riverbed silhouette and instance count.

The later erosion pass separates forest soil from the rock and bark programs. Fractured piers widen at the footing and splay into the surviving arch. A trail of exposed humus runs through the clearing. Moisture, surface orientation and small hollows control moss and roughness. Lichen is confined to bark and rock. Patches of curled leaves occupy one additional instanced draw. Deadfall, root flares and fragments share the existing terrain batches.

The Workshop uses the original oak map across seven instanced planks. Each board samples a different band of grain. The front lip catches light where hands have polished the wood. The sundial and two assay cups share their bench coordinates and radii with the three wear marks beneath them. The marks stay attached to the wood when the camera moves.

Light shafts and low mist share the same bounded plane pool. Flow follows the stream bend and slows at the banks. The red contact channel also approximates eddies near existing obstacles when occlusion is available. The wheel and water share the paddle angle. Wet timber, surface foam and the reflected rim use this same timing. The renderer approximates transmission, refraction and mist without simulating fluid dynamics.

### Geometry and texture ceilings

These are structural limits for the grove at each profile ceiling. The triangle budget includes instance multiplicity before culling. Relics, route objects, shadow passes and postprocessing are separate. Map estimates assume RGBA8 with full mip chains and occlusion enabled. They exclude driver overhead.

| Profile | Triangle limit | Grain / contact side, px | Estimated maps, MiB | Point capacity |
|---|---:|---:|---:|---:|
| Eco / Gaming | 60,000 | 128 / 128 | 0.17 | 0 |
| Balanced | 110,000 | 256 / 256 | 0.67 | 360 |
| Immersive | 210,000 | 512 / 384 | 2.08 | 780 |
| Showcase | 300,000 | 512 / 512 | 2.67 | 1,500 |

Run `node --test ui/emberwild-woodland.test.mjs` for the CPU-side structural checks. They cover dry footing heights, the stream boundary, sampled gravel positions, instrument contact coordinates, six sightlines per instrument in both overview layouts, leaf area, deterministic shoot geometry, curved normals, masonry closure, bark seam continuity, geometry integrity, triangle budgets, seasonal resource reuse and particle limits. Shader compilation, rendered appearance, resident memory and frame timing require runtime review.

### Light and focus

The key and the canopy now share one world-space direction. Each point on
the earth, wood or masonry samples an opening 6.5 units above the clearing
along a ray toward that light. Soil and river water use the same
projection and grain map so the gaps move continuously across the bank. The leaves catch the same
backlight. This models broken light in the understorey. The directional
shadow map still handles the actual stone and metal silhouettes where enabled.

In Workshop → Optics → Rendering limits, film exposure adjusts the scene's
ACES output from 70% to 130%. Depth of field defaults to zero. Immersive
and Showcase can soften the distant grove during Heart and instrument
inspection. High contrast, an open manuscript, overview and lower profiles
keep the direct path. A software adapter allows this only for a still study
after the existing session opt-in. The scene keeps the original projection
and ray picker. The far edge of the sharp region follows the transformed
bounding spheres of the current stone, hinges and secondary inscriptions.
A ten-tap spiral widens with distance, rejecting samples across depth edges.

A study uses a linear half-float color texture and a depth texture. Both
sample the nearest texel to keep thin foreground edges out of distant taps.
Losing focus retires the pass even if motion was already off. A visible
second monitor still receives current measurements.
At 12 bytes per pixel before driver overhead, the 3.2 and 5.3 million
pixel ceilings imply at most 36.7 and 60.7 MiB of additional target storage.
Diagnostics reports this separately. Leaving the study releases both maps
and the full-screen triangle. Missing float-buffer support or an incomplete
framebuffer returns to the direct renderer. The timer and submission fence
cover both passes. The two images in the synthetic journey compare the same
inspection in still mode and sample local contrast in a stone and a woodland
region. They cannot establish focus quality on every camera path.

On software, the grove uses isotropic mip filtering and submits opaque
foreground instruments before opaque woods so depth testing can reject
hidden fragments. Blended mist and light retain their order. The lectern,
bench and wheel are constructed on the first visit to their group of routes.
An unchanged still Chronicle or Workshop skips redraws when unrelated
readings arrive. Warnings remain live in the shared flow above recovery and
audio controls. Graphics recovery and keyboard access are exercised together
with an active warning at two window widths.

### Software visibility

The six instanced undergrowth batches share a conservative camera test on
the software path with shadows disabled. Each local sphere includes the
largest possible combined gust and flutter before the instance scale and
rotation are applied. The camera selects an ordered subset into the existing
matrix and color arrays. A stationary camera reuses the selection. A return
to a wider view draws from the originals. The far sky, translucent mist and
shadow-casting paths keep their own visibility rules. Opaque water and bark
precede the scanned ground so the depth buffer can reject covered soil.

Diagnostics counts triangles omitted from these batches and the bytes of
the placement copies, bounds and lookup indices. These are CPU array sizes
and a geometry count. They do not measure whole-scene GPU time or resident
video memory. Tests check every omitted vertex against four views, exercise
tip motion at an edge, verify retained colors and compare the upload versions
on unchanged views.
