# The breached gate · Emberwild woodland

The circular apron disappeared into a stream after a left-hand course of the gateway failed. A dead branch spans the old channel, roots catch the surviving stones and saplings have overtaken the second aisle. The missing stretch of arch opens an upper-left path for dawn light. The gate, river bend and foreground tree line stay in place as the user approaches a tablet or turns toward the water clock.

## Grove asset register

Original Astral Forge source in [ui/universes/emberwild](../../ui/universes/emberwild/). The modules below generate all grove assets on mount. They introduce zero external art files, no third-party attribution or modification restrictions and no license grant beyond the repository terms. Three.js remains the existing MIT dependency. No files from the game reference or React Bits Pro enter this asset family.

| Asset and authoring source | Method and scope |
|---|---|
| Terrain and composition · woodland.js | Elevation field with a shallow bank cut, coarse distant grid and baked contact shading under the plinth, columns and old oaks. Six close trees have buttress roots and vines. Distant trunks lose radial divisions and root work. |
| Gate and vegetation · woodlandForms.js | Indexed chamfered blocks form the arch and paving. Branch rings follow a bent path. Fern leaflets, sedge blades, rocks and canopy sprays share instanced geometry. |
| Bark, rock and oak · woodlandSurface.js | One periodic RGBA field stores stone grain and a separate warped, ridged bark height in its alpha channel. The shader estimates relief from adjacent screen samples and projects a second scale of dappled light. A second texture draws a branching leaf spray onto a local canvas. Alpha testing, mipmaps and two-sided lighting preserve silhouettes. No codecs or downloads are required. |
| Water and air · woodlandAir.js | The stream is a strip intersecting the banks. Ripple and sky response approximate reflection without a mirror camera. Transparent instanced shafts approximate scattering. One bounded point pool covers pollen, falling leaves and precipitation. |

The renderer owns the camera, sun, fog, contact-light probe and frame scheduling. It disposes the attached meshes, instances, textures and materials. The woodland additionally releases the canopy canvas backing store. The grove never polls devices or schedules animation. Weather updates uniforms in place. Sun height and rainfall change shaft strength, precipitation lowers roughness, upward surfaces accumulate snow, and autumn alters foliage and activates a fixed set of leaves. Measured cooling modulates sway on top of the base breeze. Aggregate activity modulates a narrow amber reflection in the stream. Missing inputs have zero artistic gain. No visual mapping changes geometry or particle allocation at runtime.

## Resource envelope

The following figures count generated woodland geometry on 2026-12-15 with all detail sliders at the profile ceiling. The counts include instance multiplicity before culling and exclude relics, route objects, shadow passes and postprocessing. Geometry bytes include attributes, indices, instance matrices and instance colors. Map estimates assume RGBA8 and full mip chains. These are allocation estimates, separate from resident VRAM and frame timing.

| Profile | Triangles | Geometry bytes | Grain / spray side, px | Estimated maps, MiB | Point capacity |
|---|---:|---:|---:|---:|---:|
| Eco / Gaming | 54,466 | 1,032,958 | 128 / 256 | 0.42 | 0 |
| Balanced | 90,306 | 1,477,078 | 256 / 512 | 1.67 | 360 |
| Immersive | 180,109 | 2,025,242 | 512 / 512 | 2.67 | 780 |
| Showcase | 261,599 | 2,871,954 | 512 / 1,024 | 6.67 | 1,500 |

Run `node --test ui/emberwild-woodland.test.mjs` for the bounded structural check. It substitutes a no-op canvas painter and checks geometry integrity, six rays per tablet for both overview layouts at four tiers, resource identity across seasonal changes, particle limits and canvas release. WebGL shader execution, the resulting image, driver allocations and performance require the runtime review. The transparent effects approximate light shafts and water. Leaves are depth-tested cutouts on spatial branches. Snow is a surface response, without terrain accumulation or simulation.
