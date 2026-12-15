# Emberwild materials and lighting

The original forest meshes, artifact designs, animation, camera work, water, weather and drawings use the following surface and lighting references. Poly Haven publishes these assets under [CC0](https://polyhaven.com/license), permitting modification and redistribution without required credit. This register credits each contributor. The binaries are unmodified downloads from the asset library. No website previews, branding or proprietary game files are included.

| Source and author | Physical use | Files and dimensions |
|---|---|---|
| [Bark Willow 02](https://polyhaven.com/a/bark_willow_02) · Charlotte Baglioni | Fluted trunks and their branches. UVs run down the grain. | Bark color and OpenGL normal · 1024 × 1024 each |
| [Forest Ground 04](https://polyhaven.com/a/forest_ground_04) · Rob Tuytel and Rico Cilliers | Soil, gravel and stream banks, blended with the ground contact mask | Soil color and OpenGL normal · 1024 × 1024 each |
| [Mossy Rock](https://polyhaven.com/a/mossy_rock) · Rob Tuytel | Broken arch, stones and eroded masonry with seasonal wetness | Stone color and OpenGL normal · 1024 × 1024 each |
| [Forest Slope](https://polyhaven.com/a/forest_slope) · Andreas Mischok | Far canopy, reflected forest on moving water and filtered environment lighting | RGBE panorama · 1024 × 512 |

## Runtime cost

These files add no mesh triangles except the far dome (40 segments by 20 rings, 1,520 triangles). Each material map costs approximately 5.33 MiB as a mipmapped RGBA8 texture. The sky is another 4 MiB of half-float RGBA before environment filtering. Balanced requests the three color scans and panorama, for about 20 MiB. Immersive and Showcase also request the three normal maps, for about 36 MiB total. This excludes the temporary decode, script cache, driver and filtered reflection target. The woodland geometry and procedural fallback retain their own [budgets](emberwild-woodland.md).

The native build packages local files as grove-color.js and grove-relief.js. Only the active woodland requests them after renderer admission. Lower texture ceilings omit the extra maps. Eco and Gaming retain the procedural materials. Folio and Astral never initiate these loads. Rendering has no external service or remote fetch requirement. Both generated payloads belong in the private frontend receipt alongside core.js, core.css, index.html, sky plates and any authorized private media.

## Original artwork

The seed and letterforms in crest.svg, the keeper’s lamp in lantern.svg and the hand-drawn landscapes and hart in keepsakes-medallions.svg and keepsakes-hart.svg are original vector artwork created in this branch. The wren, compass, ornamental sprig and sundial are original inline SVG. They have no external assets or font downloads. Rasterization follows display size. They are distributed under the same terms as the application’s other original art.

## Source files

[Binary directory](../../ui/universes/emberwild/materials) · [Asset loading and lighting](../../ui/universes/emberwild/fieldLight.js)

| File | Bytes | SHA-256 |
|---|---:|---|
| bark_willow_02_diff_1k.jpg | 998966 | 95e1380566834aab220bd8ea9a5287f3bfff46910c18017fcb46ebbbe832024f |
| bark_willow_02_nor_gl_1k.jpg | 1358916 | 7d6f905fe7225d96741d191f6ee61c0681603570d28f14e7678df6a3019bc48d |
| forest_ground_04_diff_1k.jpg | 1113899 | 50a4dda30875020c64385261aa7e00e2155b592302fa6794165f58fae73cbd2c |
| forest_ground_04_nor_gl_1k.jpg | 1326812 | 9c3a0200e02ce40edffbbf9f5f623ef08ea9b1b7812b556182ec978f88887151 |
| forest_slope_1k.hdr | 1911073 | 926a6bb81897919b2924f42407162b8d54be91eab2da3fe7fe19daf308cfa09a |
| mossy_rock_diff_1k.jpg | 1124438 | 4dbf37f1b0465c9c8914213163923be159716f5b97fb6946437b6c5e143ef540 |
| mossy_rock_nor_gl_1k.jpg | 995727 | 232cdd6a9fdfd01bb8bb1f8f604c53dbca79fa0d3d7995edf85c9945757aa8df |
