# First Ignition

A standalone origin sequence for [The Starforge](brand-identity.md). The [production source](../../experience/first-ignition) shares the repository's pinned React, Three.js and esbuild dependencies. It has its own browser entry, assets, controls and private build. It never launches the First Light probe.

## Shot and cue sheet

| Time | Picture and motion | Original score |
| --- | --- | --- |
| 0–2.88 s · Observe | The camera advances through seeded samples at different depths. Near neighbors form short paths and signals cross their edges. A narrow light front reads the engraved capitals. | Soft open tones and separated bell partials |
| 2.88–5.08 s · Understand | Samples follow a shared twisted orbital field. The camera banks, the ribbons gather into a tilted plane and a moving front uncovers paired metallic arcs. | Bell intervals settle into a pulse over a rising air texture |
| 5.08–7.8 s · Refine | Four pairs of beveled billets seat at 5.57, 6.07, 6.57 and 7.07 s. Seams radiate orange and cool to brushed steel. Ballistic sparks retain a short exposure trail. | Each weld has a pitched impact, decaying inharmonic modes and filtered noise |
| 7.8–9.97 s · Transcend | Two helices feed a compact seed. Vertices extend into the four points, the center discharges at 8.87 s and a wave runs around the orbit. | D–A–E–F sharp over the returning low D |
| 9.81–12.4 s · Signature | Front view, stable baseline, moving reflections. Title, descriptor and motto resolve in sequence. The extra 0.4 s gives the full signature room before the approach. | The signature decays to silence |
| 12.4–14.3 s · Interactive extension | Push toward the star. The orbit opens, neutral paths extend, then component labels inherit current source states. A 2D copy of the last frame remains behind the interactive topology. | Silent handoff |

The SVG paths feed separate extrusions for each arc, slab, lip, arch and star layer. Metal uses a procedural reflection model with brushed grain, highlights, Fresnel response and emissive heat. The sky is a noise field with layered attenuation and depth particles. Scattering and halation are artistic approximations. The 4K export uses four-sample antialiasing where supported and a fresh procedural sky. Interactive playback uses a baked sky from the same shader, smaller title textures and adaptive resolution. At widths above 1,920 physical pixels the realtime canvas is capped. The controls and nodes stay at display resolution.

## Controls and interrupt behavior

Open the local Review.html for the film, samples, brand kit and score, or Review/index.html for the interactive application. The first visit runs the full sequence silently. Select the speaker to opt in for this session. Pause, skip, replay and use Startup settings to preview and save a startup choice. The system motion preference takes priority. Space on the page toggles playback, Escape skips or closes the component detail. Use Tab and Enter on controls. The progress line represents presentation time only.

Auto uses the full sequence once, then Awakening. Awakening holds the completed geometry and opens the orbit over 1.85 s with a distinct short chord. Reconnection is a 760 ms reactivation. Performance uses the vector signature for 1.55 s without WebGL. Reduced motion holds the signature for 420 ms with no trajectory. Instant enters the topology synchronously. Full replay starts a new presentation clock. Audio fades on pause, skip, replacement and loss of visibility. The visible clock stops on document hide. Reduced mode and a failed WebGL setup retain an accessible vector destination. Only two local preference keys are stored, ignition.seen and ignition.preference.

## Host interface

[Event definitions](../../experience/first-ignition/integration.d.ts) and [implementation](../../experience/first-ignition/integration.mjs) define a per-boot state projection. Import Ignition from preview.jsx, separate from the standalone mount in index.jsx. The host creates the port once, retains publish and supplies only source. The host owns collection, startup, validation, expiry and reconnect policy.

```jsx
const {publish, source} = createPort(bootId)
const unsubscribe = sentinel.subscribe(event => publish(project(event)))
// Render inside the host. The callback updates view state only.
<Ignition source={source} onArrival={({mode}) => showCore(mode)} />
// Unsubscribe on host teardown, independently of skip and replay.
```

project is a future adapter. Supply an allowlisted kind, matching boot, monotonic timestamp in milliseconds, increasing per-kind sequence, explicit simulated false and a status. The read-only source exposes read and subscribe. It keeps the latest state even when the presentation is unmounted. Pass a new port and remount on a new boot. Missing nodes start pending. Disconnect invalidates available device readings. The host must mark expired samples stale and publish fresh reports on reconnection. Activity is an optional source-normalized fraction from zero to one and increases the path width by up to three SVG units only when both service and device are available. It is a display mapping. Dashed paths show missing, stale, pending or error states, with text on the node. No synthetic rates are inferred.

The host can read any of the fourteen families. Eight devices have nodes. The remaining service, inventory and readiness observations stay available to the destination. Arrival means the visual presentation has finished. The host can continue showing pending capabilities indefinitely while discovery continues. The demo fixture sets simulated true and adds device and service controls. Production must omit that fixture and the set prop. Bind the actual Tauri destination and native hide or restore notifications in the host when its lifecycle exists.

## Motion inventory

The local Pro account and starter registry supplied CSS variants. See private.jsx for the adapters and plain.jsx for the no-license path. Restricted sources, credentials and bundled output are excluded from Git.

| Selection | Placement and adaptation | Lifetime |
| --- | --- | --- |
| Staggered Text | Center-out 28 ms character intervals and 420 ms easing for act indicator, Core and selected component headings | New label replaces prior animation. Plain text in still modes |
| Luminous Type | Cyan focus, bright baseline and brief trail on Skip, Replay and service controls | Settles at center. Plain control in still modes |
| Binary Orbits | 12,000 particles, four arms, open middle and shallow inclination around the arrived star. Selection renews the burst | Mounted after the custom WebGL context retires. Removed after 4.8 s or on hide |
| Frame Border, Aurora Beam, 3D Text Reveal | Considered for response, energy and spatial type | Excluded to avoid competing contexts and scrolling. Pointer-relative CSS reflection, custom ribbons and path-based title shaders carry those roles |
| Custom model and compositor | Seeded samples, orbital field, thermal seams, stellar growth, camera, lighting, emissive lettering and SVG hardware paths | One clock. Disposal at finish, skip, replacement and unmount |

## Reproduction on Windows

Use a dedicated output directory. The export scripts overwrite the named products. Check reserves first and keep the GPU free of other measurements. The reference route uses Node 24, Python 3.12, Playwright Chromium and an NVIDIA-capable FFmpeg build. Install Python dependencies in an isolated environment. The UI and film can be built without Pro. Omit the licensed command or use the plain flag if entitlement is absent.

```powershell
# From the linked checkout
npm ci --no-audit --no-fund
python -m pip install numpy==2.4.4 psutil==7.2.2 playwright==1.59.0 imageio-ffmpeg==0.8.2
python -m playwright install chromium
$env:OUT = 'D:\AstralForge\FirstIgnition'
$env:FFMPEG = python -c "import imageio_ffmpeg as f; print(f.get_ffmpeg_exe())"
node branding/source/make.mjs
python branding/source/pack.py
Set-Location experience/first-ignition
python audio/score.py
node licensed.mjs
node build.mjs
node --test tests.mjs
python check.py
python measure.py --controls
python measure.py
python walkthrough.py
python render.py study
python render.py rush
python render.py master
python motion.py Ignition-UHD-Silent.mp4 60
python render.py stills
python publish.py media
python publish.py package
```

The private registry loader reads REACTBITS_LICENSE_KEY from the environment. Keep the generated Review folder private. For a public build use node build.mjs --plain. To update gas.png after shader edits, run python render.py bake and rebuild. The master operation starts a temporary tokenized loopback frame receiver and streams lossless PNGs to NVENC. It stops the receiver on exit. The interactive app needs no server. The publisher only creates local files. HEVC Main 10 carries SDR frames from an 8-bit canvas. H.264 and the 1080p viewing copy are transcodes. The UI recording is a separate browser capture at 25 fps. See [local verification](../evidence/first-ignition.md).
