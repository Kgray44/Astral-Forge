# Run Ignite the Core on Windows

Use Windows x64, WebView2, Rust MSVC stable, Visual Studio C++ Build Tools and a Windows SDK, Node 24 and npm. The local storage policy applies before setup and during compilation. On the reference machine keep more than 30 GiB free on **each** drive, including estimated allocations. Use the host ReserveGuard before each writer and at least every five minutes. Keep Cargo build, registry and temporary files on D on the AERO. Stop at pressure. Check the [evidence](../evidence/ignite-the-core.md) for actual validation scope.

From the checkout root, with an admitted Cargo target and scratch directory, run the following in PowerShell. Dependency setup may need internet. The resulting application embeds its local assets.

```powershell
npm ci --ignore-scripts
npm run check
node build.mjs --native --plain
cargo test --locked --manifest-path native/Cargo.toml
cargo build --locked --manifest-path native/Cargo.toml
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'native\target' }
& (Join-Path $target 'debug\astral-forge.exe')
```

For the private licensed build only, use the existing ignored assets or obtain them with the existing licensed command and an authorized private environment. Run `node build.mjs --native` and rebuild the executable. Do not publish private dist, target, captures, vendor sources or credentials. Unset the license variable before running the desktop application. The public CI workflow explicitly selects the plain build.

## Walkthrough

For the native production build, also provide the First Ignition adapters in the ignored `experience/first-ignition/restricted-assets` directory. Follow the [production guide](../design/first-ignition.md). In the build shell set `$env:ASTRAL_IGNITION = 'D:\AstralForge\FirstIgnition'` before `node build.mjs --native`. This embeds the two score cues and the Approach still for interrupted or lightweight entry. The public build uses the shared scene, vector fallback and silent controls. Keep all local media and both private component directories out of Git. Run the Cargo build after changing the frontend. The regular executable does not need the output directory, network access or a license variable at runtime.

First Ignition runs silently on the first visit. Skip or Escape enters System Core immediately. Space pauses the opening when the page has focus. Enable sound in the transport only if desired. Startup settings in the Core header offer Auto (Awakening after the first visit), full, abbreviated, reconnection, performance, reduced and instant entry. Reconnection here previews a visual cue. It cannot reconnect a device. Replay in the header leaves Sentinel and its stored history running. On a completed approach the application retains the actual scene endpoint. Diagnostics shows discovery and capability states separately from playback progress.

1. Wait for Live and a sample time. Choose CPU, GPU or Storage. Use Tab and Enter or Space, including for the motion button and Flat. Pausing motion leaves acquisition running. Reduced motion follows Windows.
2. Open Hardware Atlas. The lower strip switches to subsystem readings. Select a disk to focus the read trace and inspect writes. Select an individual signal for history. The thermal zone is unidentified.
3. In Signals search for GlobalMemoryStatusEx, a unit, device, metric key or quality. Pin Available to the Dashboard or open the row’s History button. History shows committed samples only. Choose a range and local end time or step between windows. Use the range slider and arrow keys. Latest refreshes the frozen window. The right inspector is always live.
4. Open Diagnostics in the footer for the current run, interval, estimated boot epoch, cap and collector faults. A paused, stale or unavailable feed must not be interpreted as zero.
5. Closing the window keeps collection in the tray. Use the tray to open, inspect, pause, resume or fully exit. Running the executable again should reopen the same instance. Pass `--background` to start without a WebView. No Windows startup registration is installed.

## Storage and recovery

The [T10 candidate](fusion-t10.md) writes new samples to the adjacent `sentinel.echo.sqlite` database and reads previous history without migration in place. Confirmed deletion covers both stores, their sidecars and quarantine files. Legacy history lives under `%LOCALAPPDATA%\com.astralforge.observatory\sentinel.sqlite`. Set `ASTRAL_DAYS` (1–365, default 7) and `ASTRAL_MIB` (16–4096, default 128) in the launching process before starting. A smaller limit than the current file stops writes. Restore the old limit or deliberately clear history. The cap covers the SQLite database. Allow additional journal, quarantine and WebView2 cache headroom. The current AERO policy requires both C and D, including when running on a different machine. Storage pauses if either cannot be read or approaches its floor.

Pause Sentinel in the tray, choose Delete local history, then confirm only if you intend to remove both databases, sidecars and any isolated copies. Check the resulting storage message. This is logical deletion. Private evidence in captures is separate. Exit before backing up or recovering the database. Preserve any journal alongside the original. If damaged storage is isolated, retain the quarantine file privately for recovery. A failed open leaves live observation available. Inspect pressure and permissions and retry without elevation. Do not delete unrelated files.

To return to First Light, exit the native process, run `npm run build` then `python probe/observe.py open`. The exact merged reference is Git revision `5b12fe8`. Native storage never migrates the Python captures.

## Engineering checks on the AERO

Use the existing private Python environment or install requirements.txt separately. Run one command at a time from the project root with the desktop application fully exited. Use a quiet AC window with no competing collectors, builds, workloads or capture software. Keep the terminal available. Create `captures/STOP` to abort. Do not proceed while the sensors, event checks or reserve check are unavailable. An interrupted capture is incomplete.

Coordinate a physical window first. The outer `native_check.py` controller takes T8's `Global\AstralForge.Qualification.v1` Windows mutex before opening sensors and holds it through cleanup. An existing object or denied access stops the run. The controller now takes this outer lease before reserve preflight and path creation. Inside it, the First Light watchdog holds T8’s low-level lease from before NVML initialization until the final read and PDH and NVML cleanup. The monitor also checks for HWiNFO and hardware-watch before opening or sampling. Leave those sessions undisturbed. This cooperative exclusion grants no permission to acquire sensors. Independent T10 desktops also take the global slot. Private build tools, previous binaries and unrelated applications may operate outside this exclusion.

```powershell
$folder = Join-Path $target 'debug'
python probe/native_check.py compare $folder
python probe/native_check.py journey $folder
python probe/native_check.py cost $folder
```

- **compare** collects up to 16 native batches in isolated scratch, samples the First Light reference, compares readings less than half a second apart, then measures three SQLite trials per codec. For a separate Python replay run `python probe/native_replay.py captures/<run>/native.jsonl` on an admitted local file. A pre-existing receipt is preserved.
- **journey** opens a dedicated instance on the real desktop. This opt-in test uses a temporary WebView2 profile and loopback debugger for the owned WebView. It records application frames only. The Windows menu check targets the owned tray window and validates menu text before dispatch. It delays one real response in the disposable frontend to test expiry. The walkthrough uses a below-normal priority process and an 8% CPU budget for its Windows job. The controller requires 6,912 MiB of available memory during the four preflight samples before desktop launch and at least 6,144 MiB throughout the session. The admission log retains ranges and counts only. This is a visual test, unsuitable for performance measurements. Keep captures private. Close the application first. The regular application uses its usual local history location.
- **cost** runs ten-second windows after a short settling period for baseline, collector, spatial, flat, minimized and closed UI. Each window uses 30 short in-memory First Light compile/check units spaced by sleeps. The collector-only helper exits after 15 seconds. Report active-work latency separately from elapsed throughput. CPU is normalized to logical processors and process-tree RSS includes shared pages. A changed process identity or backwards clock invalidates the CPU delta. GPU utilization, GPU W and APU W are system observations. Visible animation callbacks are not hardware frame times. Minimized windows receive no frame probe. Require at least three complete trials for variance and reconcile ordering effects before drawing conclusions.

The Windows workflow separately measures the plain debug build with smoke-only stage reporting and in-memory Echo. On a disposable hosted worker, three six-second windows per mode use the same pacing and 18 checks each. The standalone engine and closed desktop run in separate blocks. Spatial, flat and minimized rotate through all three order positions. The CI driver reads fixed stage titles from a temporary WebView2 profile. The cost comparison reports the controlled motion preference. The ordinary smoke journey follows Windows. It prints aggregate timings and storage counts only. Report unavailable CPU deltas as missing and check saved/dropped counts before comparing persistence costs. No AERO sensor provider, hardware frame trace or licensed overlay is part of this comparison. Keep hosted and reference-machine results separate.

The collector-only and compare children use the same suspended job enrollment as the desktop. The reference rows come from the sole First Light watchdog, preserving their original timestamps. A missing, repeated or stale sample interrupts the comparison. The journey checks the real available-memory reading against Echo and captures the registered provider panel. After machine and storage admission, each invocation writes a separate private directory. An early refusal prints a console receipt and creates no capture path. Only `complete.txt` indicates the selected check finished. An interrupted run may contain partial native and reference streams. Never use it to claim a completed trial. The monitor rejects overlapping builds and common competing observers by image name. It cannot detect every unrelated workload.

Run `python -B probe/native_pairs.py captures/<run>` to inspect a bounded pair of recordings offline. This opens no hardware and writes no receipts. The summary preserves completion status and reports sample counts, UTC offset, file hashes and absolute differences. Differences for percentage readings are in percentage points. A zero count means no comparable value. Account for differences in rate windows and device coverage before interpreting a discrepancy.

For offline design review, run `python -B probe/native_display.py captures/<run>/native.jsonl --film` from this checkout after building the matching frontend. Supply 1–32 consecutive Phase 1 snapshots with the Windows Available memory signal. The viewer uses a headless browser with labeled simulated IPC. It exercises decoded cloud layers, Atlas, the pinned Available lane in Dashboard, the History scrubber, reduced motion, scaling and Flat. It reads the closed recording and holds its last value. It cannot confirm live subscription delivery, the Echo writer or native frame presentation. No physical controller or sensor is started. The parent acquires the shared qualification lease and checks both reserves before creating a private output folder. It monitors cancellation, host events, process conflicts, power stability and memory through the bounded worker run. Only a design completion marker after release counts as a finished replay. Keep the captures private.

For offline Rust storage replay use `& (Join-Path $folder 'sentinel-check.exe') replay captures/<run>/native.jsonl` on 5–32 ordered frames from the last 24 hours covering less than five minutes. The Rust replay needs a guarded scratch directory and does not sample hardware.

To verify an existing recording against the merged T0 contract, pass the file and the actual revision that generated it. This offline check accepts at most 32 batches and 8 MiB, opens no sensor and emits counts and timing only. It does not migrate a database.

```powershell
cargo run --locked --manifest-path crates/sentinel/Cargo.toml --example verify_ignite -- captures/<run>/native.jsonl <source-revision>
```

The separate CI-only `smoke` feature embeds a fixed test script into the public WebView. The hosted driver starts in the tray, opens the window, checks the lifecycle and compares sampler counters across window destruction and single-instance reopen. It discounts time spent opening the WebView at the one-second sampling cadence. The smoke build deliberately rejects snapshot requests during the stale test while acquisition continues. Use ordinary builds for operation. No diagnostic control commands are added to production IPC.
