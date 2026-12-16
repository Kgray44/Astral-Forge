# First Ignition • local review candidate

2026-12-14 • LOCALLY_VERIFIED for isolated production and standalone preview • owner visual decision pending

Built on main 5b12fe818fdd51d005cd65eb17e109d729ffca42 in codex/first-ignition. No First Light runtime or probe changes. The local output directory specified in the [production guide](../design/first-ignition.md) contains Review.html, manifest.json, pacing.json, the score buses, presentation copies, 19-part OBJ and media. The manifest lists paths, sizes and SHA-256 digests. Local tools, raw recordings and private licensed output stay outside Git.

## What changed during review

Reviewed the source silhouette, icon and lockup, then an initial set of perspective studies. The top of REFINE was clipped, several words intersected the metal and heat washed the forge to white. Increased the type plate height, reframed the camera and separated reflection, fire and seam response. The second comparison retained the dark waist and gave each title clear space. A third pass introduced a traveling metal front, axial flare and drifting scale. Sampled the 372-frame rush at three views per second and measured consecutive-frame luma. The long horn seating and orbital convergence gave the fastest movement. The ring and camera come to rest before the final text.

Reviewed the encoded lockup and the real browser journey through arrival and node selection. Kept the final composition for reading, extended the paths from the projected star, carried the two lower crescents out of view on approach and kept the user controls outside the film export. Initial offscreen export attempts hit frame transport and Blob memory limits. The final transfer uses a sequential receiver, consumed response bodies and bounded batches. The 744-frame job finished in about 573 seconds. ReserveGuard checked both volumes before and during export. The renderer checked for First Light measurement scripts between batches. This protects cooperating work only. External applications, cloud tasks and unrelated writers have no enforced quota.

## Media and artwork

- Decoded the HEVC and H.264 3840 × 2160 60 fps editions with and without audio and the 1920 × 1080 60 fps scored copy through FFmpeg 9.0.2. Each film runs 12.40 s. Native renders use time equal to frame index divided by 60. No frame interpolation. The preview and compatibility encodes derive from the HEVC stream.
- UHD analysis on a 320 × 180 grayscale decode found 744 frames, median absolute consecutive difference 0.944 and maximum 3.737 on an 8-bit scale. Four adjacent pairs had no difference at this reduced precision. Peak mean-brightness step was about 0.73 near the ignition decay. This is a continuity check only.
- Auditioned a mono downmix of the scored preview. The stereo PCM master measured −16.9 LUFS integrated and −2.2 dB true peak. Weld transients start at 5.57, 6.07, 6.57 and 7.07 s. The first note of the resolution is 10 ms ahead of peak ignition. Physical speaker balance remains a listening decision.
- Checked the 16 and 32 px optical variants, horizontal lettering, primary artwork, 2048 px transparent cinematic mark and seven ICO entries through 256 px. Confirmed four 4K act stills, 4K lockup, 1280 × 640 social image, 1080p interactive still and separate UI walkthrough. Verified the brand archive, 78 manifest checksums and all local review links. Headless Edge played the viewing copy and opened the licensed interactive build.

## Performance

Windows, RTX 5070 Laptop, ANGLE D3D11, Chromium 147.0.7727.15, 1920 × 1080 offscreen, private Pro build. One cold page followed by two complete replays in the same browser. No simultaneous master export. Time stamps mark JS render submissions, excluding the first two for pacing. Frame rate is submission rate, independent of physical scan-out. Peak figures include work by the browser. No resolution reduction triggered.

| Pass | First submission from mount ms | Setup / compile submission ms | FPS | Frame ms p50 / p95 / p99 / max | Over 22 ms |
| --- | ---: | ---: | ---: | --- | ---: |
| Cold | 245.3 | 98.8 / 6.5 | 81.67 | 12.1 / 13.3 / 15.88 / 139.1 | 3 |
| Replay 1 | 96.7 | 36.5 / 0.8 | 82.36 | 12.1 / 13.3 / 14.42 / 29.1 | 2 |
| Replay 2 | 157.1 | 70.2 / 2.4 | 82.46 | 12.1 / 13.3 / 14.10 / 22.8 | 1 |

| Pass | Samples | Browser CPU mean / peak % | Summed working set mean / peak MiB | GPU mean / peak % | GPU memory mean / peak MiB |
| --- | ---: | --- | --- | --- | --- |
| Cold | 18 | 5.63 / 9.15 | 526 / 567 | 6.78 / 16 | 4398 / 4618 |
| Replay 1 | 18 | 5.76 / 8.10 | 612 / 709 | 7.56 / 19 | 4473 / 4733 |
| Replay 2 | 19 | 5.40 / 10.91 | 679 / 707 | 7.84 / 12 | 4392 / 4667 |

Sampled the isolated Chrome process tree with psutil, normalizing CPU over logical processors. Summing working sets can count shared pages twice. NVIDIA readings cover the whole adapter, starting at 0% and 4198 MiB. Samples were about 0.6 s apart plus query time. Component costs are included only when visible. The timed film includes Pro heading and control effects. Binary Orbits begins after film teardown and is outside these GPU samples. No per-component GPU attribution.

The local page load event was 465.2 ms from navigation. The earlier runtime sky build took 701.4 ms to first submission on a cold run. Baking the interactive atmosphere cut repeated shader work. Driver and browser caches also vary. Compile submission is a CPU interval and excludes asynchronous driver completion. The worst cold interval, high browser memory and rising mean working set warrant native profiling. Three runs cannot prove long-term memory stability. No native WebView2, battery, physical display, foreground game or thermal qualification.

## Checks and limits

Five Node tests cover source identity, event validation, stale state, motion preference, deterministic pose and geometry. Browser journeys passed in both licensed and plain builds with pause, resume, skip, Escape, replay, reduced motion, rapid modes, saved preference, 390 px layout and simulated failure and reconnection. Six automated selection round trips measured 35–100 ms including Playwright waits. Each film disposal reported zero tracked textures and geometries. The temporary galaxy unmounted after settling and the static destination kept a single canvas. Muting released the media source.

Headless tab changes and minimize attempts produced no native visibility event. In the explicit simulated hide test, frame count stopped for 700 ms, audio paused, and playback resumed on return. Physical minimize and restore behavior remains unverified. The simulated fixture has no authority over Sentinel. Native collector subscription, readiness and the destination mount belong to a future host integration. The owner determines artistic acceptance.
