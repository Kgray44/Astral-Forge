# The Starforge

Astral Forge • Adaptive Performance Intelligence

*Observe. Understand. Refine. Transcend.*

![Starforge primary](../../branding/emblem/primary.svg)

The horn points left. The orbit breaks at the arm tips and disappears behind the anvil. Two small crescents reappear below the face. The long star descends into a notch in the gold face, leaving a narrow cut of negative space on either side. The four pointed opening is visible even in one ink.

## Construction and use

[The source grid](../../branding/source/paths.mjs) uses 1,000 units per square. The crossing is the origin. The star and upper orbit have reflected control points. Asymmetry below the crossing follows the horn and heel in the supplied artwork. The arched foot echoes the negative space around the inner star. Keep a clear margin of one tenth of the emblem width beyond its bounding box. Preserve the aspect ratio, point orientation and negative space.

The outlined capitals are drawn on a 100-unit cap line with an open crossbar, round bowls and optical pair spacing. The signature keeps the descriptor and italic motto as live text with Arial and Georgia fallback stacks. Use the PNG for exact Windows typesetting elsewhere. A local app header can use the horizontal signature at 230 px or larger. Below that, prefer the emblem alone.

| Surface | Artwork |
| --- | --- |
| General, transparent | [Primary](../../branding/emblem/primary.svg) or [flat](../../branding/emblem/flat.svg) |
| Night and daylight | [Dark surface](../../branding/emblem/dark.svg) or [light surface](../../branding/emblem/light.svg) |
| One ink | [White](../../branding/emblem/white.svg) or [black](../../branding/emblem/black.svg), pierced center |
| 16–32 px | [Micro](../../branding/emblem/micro.svg) with wider arcs, open notch and solid foot, no interior filaments |
| Windows | [ICO](../../branding/icons/starforge.ico) includes 16, 24, 32, 48, 64, 128 and 256 px. [PNG suite](../../branding/icons) adds 512 and 1024. Rounded obsidian field with transparent corners |
| Initialization | [Loading SVG](../../branding/emblem/loading.svg) with a 1.8 s alternating heart and orbit pulse, static under reduced motion. Unmount when hidden |
| Signatures | [Full](../../branding/wordmark/signature-dark.svg), [horizontal](../../branding/wordmark/horizontal-dark.svg), corresponding light variants and [standalone lettering](../../branding/wordmark/astral-forge.svg) |
| Presentation | Local Cinematic.png is a transparent material render. Starforge.obj has 19 named parts. The editable extrusion, materials and light choreography live in [the production directory](../../experience/first-ignition) |

Transparent vector marks have a PNG sibling. The vector loading file animates and its PNG is still. The licensed interactive layer is separate from all reusable identity artwork.

## Color

[Tokens](../../branding/color/tokens.json) are sRGB. Ratios below use linearized relative luminance on solid surfaces. Keep type clear of glowing scenery. Pair any state color with text and a line pattern or symbol.

| Token | Hex | Role | Contrast |
| --- | --- | --- | --- |
| space | #040B16 | Deep field | Background |
| obsidian | #111B28 | Structural material | 16.50 to 1 on white token |
| white | #F1FBFF | Clarity and convergence | 18.77 to 1 on space |
| cyan | #53E7FF | Observation and signal | 13.38 to 1 on space |
| gold | #FFBC62 | Craft and change | 11.86 to 1 on space |
| muted | #A1B9CB | Secondary labels | 9.69 to 1 on space |
| inkCyan | #08627C | Information on light surfaces | 6.56 to 1 on white token |
| inkGold | #934109 | Craft on light surfaces | 6.66 to 1 on white token |

The luminous colors belong on dark backgrounds. Use the ink pair for small type on pale surfaces. Reserve bloom for the film. Keep the settled desktop free of looping sweeps and use a static selection treatment when motion is reduced.

See [First Ignition](first-ignition.md) for asset regeneration and the presentation contract.
