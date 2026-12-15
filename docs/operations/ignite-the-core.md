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

First Ignition runs silently on the first visit. Skip or Escape enters System Core immediately. Space pauses the opening when the page has focus. Enable sound in the transport only if desired. Startup settings in the Core header offer Auto (Awakening after the first visit), full, abbreviated, reconnection, performance, reduced and instant entry. Instant skips the film and allows spatial motion when the feed is live. Choose Performance or Reduced motion to suppress decorative motion. Use Pause motion or Flat for a quiet view without changing startup preferences. Reconnection here previews a visual cue. It cannot reconnect a device. Replay in the header leaves Sentinel and its stored history running. On a completed approach the application retains the actual scene endpoint. Diagnostics shows discovery and capability states separately from playback progress.

1. Wait for Live and a sample time. Choose CPU, GPU or Storage. Use Tab and Enter or Space, including for the motion button and Flat. Pausing motion leaves acquisition running. Reduced motion follows Windows.
2. Open Hardware Atlas. The lower strip switches to subsystem readings. Select a disk to focus the read trace and inspect writes. Select an individual signal for history. GPU temp comes from the NVIDIA device. The unidentified zone remains in Signals only. An unavailable GPU sensor stays unavailable.
3. In Signals search for NVML, a unit, device, metric key or quality. Select a row. History shows committed samples only. Choose a range and local end time or step between windows. Use the range slider and arrow keys. Latest refreshes the frozen window. The right inspector is always live.
4. Open Diagnostics in the footer for the current run, interval, estimated boot epoch, cap and collector faults. A paused, stale or unavailable feed must not be interpreted as zero.
5. Closing the window keeps collection in the tray. Use the tray to open, inspect, pause, resume or fully exit. Running the executable again should reopen the same instance. Pass `--background` to start without a WebView. No Windows startup registration is installed.

## Storage and recovery

History lives under `%LOCALAPPDATA%\com.astralforge.observatory\sentinel.sqlite`. Set `ASTRAL_DAYS` (1–365, default 7) and `ASTRAL_MIB` (16–4096, default 128) in the launching process before starting. A smaller limit than the current file stops writes. Restore the old limit or deliberately clear history. The cap covers the SQLite database. Allow additional journal, quarantine and WebView2 cache headroom. The current AERO policy requires both C and D, including when running on a different machine. Storage pauses if either cannot be read or approaches its floor.

Pause Sentinel in the tray, choose Delete local history, then confirm only if you intend to remove the database and its isolated copy. Check the resulting storage message. This is logical deletion. Private evidence in captures is separate. Exit before backing up or recovering the database. Preserve any journal alongside the original. If damaged storage is isolated, retain the quarantine file privately for recovery. A failed open leaves live observation available. Inspect pressure and permissions and retry without elevation. Do not delete unrelated files.

To return to First Light, exit the native process, run `npm run build` then `python probe/observe.py open`. The exact merged reference is Git revision `5b12fe8`. Native storage never migrates the Python captures.

## Engineering checks on the AERO

Use the existing private Python environment or install requirements.txt separately. Run one command at a time from the project root with the desktop application fully exited. Use a quiet AC window with no competing collectors, builds, workloads or capture software. Keep the terminal available. Create `captures/STOP` to abort. Do not proceed while the sensors, event checks or reserve check are unavailable. An interrupted capture is incomplete.

Edits, builds, unit tests and offline design replays do not use an ACPI temperature threshold. For physical qualification, the named GPU check requires an NVIDIA GeForce RTX 5070 Laptop GPU on the AERO and fresh NVML readings from the same device handle, including its reported limit. Keep the independent Windows protection flags and First Light physical checks until the CPU safety input is validated. This restriction concerns the supervised physical trials. It does not control normal desktop startup or development. Never infer a processor die reading from the unidentified zone, or run HWiNFO alongside this reader.

Coordinate a physical window first. The outer `native_check.py` controller takes T8's `Global\AstralForge.Qualification.v1` Windows mutex before reserve checks or path creation and holds it through cleanup. Outer denial is reported to the console only. Inside this window, `Global\AstralForge.LowLevel.v1` covers First Light initialization through PDH and NVML shutdown. Only the watchdog polls First Light. The comparison and cost code consume the latest checked row once and reject stale references. The controller assigns its suspended children to a Windows job before resuming them and checks for remaining workers on exit. An existing object or denied access stops the run. The monitor checks for HWiNFO, hardware-watch, HWMonitor and MythCool before opening, during sampling and after reference shutdown. Leave those sessions undisturbed. This cooperative exclusion grants no permission to acquire sensors. It does not cover an independently opened desktop, private build tools or unrelated applications.

```powershell
$folder = Join-Path $target 'debug'
python probe/native_check.py compare $folder
python probe/native_check.py journey $folder
python probe/native_check.py cost $folder
```

- **compare** collects up to 16 native batches in isolated scratch, samples the First Light reference, compares readings less than half a second apart, then measures three SQLite trials per codec. For a separate Python replay run `python probe/native_replay.py captures/<run>/native.jsonl` on an admitted local file. A pre-existing receipt is preserved.
- **journey** opens a dedicated instance on the real desktop. This opt-in test uses a temporary WebView2 profile and loopback debugger for the owned WebView. It records application frames only. The Windows menu check targets the owned tray window and validates menu text before dispatch. It delays one real response in the disposable frontend to test expiry. The walkthrough uses a below-normal priority process and an 8% CPU budget for its Windows job. This is a visual test, unsuitable for performance measurements. Keep captures private. Close the application first. The regular application uses its usual local history location.
- **cost** runs ten-second windows after a short settling period for baseline, collector, spatial, flat, minimized and closed UI. Each window uses 30 short in-memory First Light compile/check units spaced by sleeps. The collector-only helper exits after 15 seconds. Report active-work latency separately from elapsed throughput. CPU is normalized to logical processors and process-tree RSS includes shared pages. A changed process identity or backwards clock invalidates the CPU delta. GPU utilization, GPU W and APU W are system observations. Visible animation callbacks are not hardware frame times. Minimized windows receive no frame probe. Require at least three complete trials for variance and reconcile ordering effects before drawing conclusions.

The Windows workflow separately measures the public debug build with CI-only choreography. On a disposable hosted worker, three six-second windows per mode use the same pacing and 18 checks each. The standalone engine and closed desktop run in separate blocks. Spatial, flat and minimized rotate through all three order positions. The CI driver uses a temporary WebView2 profile and reads stage names and aggregate callback times from its own window. It prints aggregate timings and storage counts only. Report unavailable CPU deltas as missing and check saved/dropped counts before comparing persistence costs. No AERO sensor provider, hardware frame trace or licensed overlay is part of this comparison. Keep hosted and reference-machine results separate.

Each invocation admitted through the outer lease and reserve check writes a separate private directory. For desktop checks, leave at least 6,912 MiB of RAM available for four consecutive preflight samples. This includes a 768 MiB WebView startup allowance above the 6,144 MiB running floor. The private `admission.jsonl` contains cumulative counts and ranges every 30 checked samples and at admission. The zone is unidentified. The `frames.jsonl` timestamps allow inspection of partial application recordings. Only `complete.txt` indicates the selected check finished, after both lease releases. A pending marker is insufficient. An interrupted run may contain partial native and reference streams. Never use it to claim a completed trial. The monitor rejects overlapping builds and common competing observers by image name. It cannot detect every unrelated workload.

Run `python -B probe/native_pairs.py captures/<run>` to inspect a bounded pair of recordings offline. This opens no hardware and writes no receipts. The summary preserves completion status and reports sample counts, UTC offset, file hashes and absolute differences. Differences for percentage readings are in percentage points. A zero count means no comparable value. Account for differences in rate windows and device coverage before interpreting a discrepancy.

Run `python -B probe/thermal_replay.py <private-recording>` for a closed T2 SM2 v1 JSON tape or a T2 watch or lifecycle JSONL receipt up to 8 MiB. This offline command reports aggregate timing only. The two-second feed expires at five seconds of projected publisher age, including silence. Disconnect clears immediately. A repeated poll cannot renew the deadline. A new generation requires a gap and a new binding. Short receipts without descriptors contribute timing evidence only.

For CPU continuity, count a new advancing tick only below three seconds of age including delivery. A repeated tick earns no credit. After a gap require a seed and four distinct advances. `nominal_tracking` and `nominal_warming` use batch time for recordings that lack delivery stamps. A controller with a common boot and run clock must pass its actual monotonic arrival time to `CpuContinuity.update`, call `inspect` during silence and invalidate on health loss. This check can flag timing problems only. It cannot authorize a workload or establish per-register freshness.

Keep these clocks separate. A First Light `slow direct read` means the synchronous collection call took longer than 600 ms. Check `collection_seconds` in the admission ranges. Keep the native desktop's own snapshot expiry and T2's upstream expiry independent.

Keep the three sky files (ion.png, veil.png, stars.png) with the native frontend. The native build emits and preloads them. The checked-in transparent images come from the deterministic Node 24 generator `node ui/sky/bake.mjs`. No generator runs at application startup.

For offline design review, `python probe/native_display.py captures/<run>/native.jsonl --film` opens only a headless browser with labeled simulated IPC. It reads up to 32 native snapshots and freezes on the last. It records a private WebM and screenshots, including the viewport checks. The parent controller takes the shared outer slot, runs ReserveGuard and checks cancellation, OS hardware events, memory, power stability and competing processes. It does not acquire a sensor lease, initialize NVML or PDH, or require a thermal zone. A stable battery above 30% is acceptable only for this capped offline replay. It runs the offline browser in a separate CPU-limited job with a 155-second timeout. A successful replay has a `design-*` directory with a `complete.txt` marker containing `design`. Simulated IPC cannot qualify a native walkthrough. For offline Rust storage replay use `& (Join-Path $folder 'sentinel-check.exe') replay captures/<run>/native.jsonl` on 5–32 ordered frames from the last 24 hours covering less than five minutes. The Rust replay needs a guarded scratch directory and does not sample hardware.

To verify an existing recording against the merged T0 contract, pass the file and the actual revision that generated it. This offline check accepts at most 32 batches and 8 MiB, opens no sensor and emits counts and timing only. It does not migrate a database.

```powershell
cargo run --locked --manifest-path crates/sentinel/Cargo.toml --example verify_ignite -- captures/<run>/native.jsonl <source-revision>
```

The separate CI-only `smoke` feature embeds a fixed test script into the public WebView. Only the cost pass emulates a no-preference motion setting in its disposable document when Windows requests reduced motion. It records whether emulation was used. No operating system setting changes. The separate lifecycle pass follows the worker's actual preference. The hosted driver starts in the tray, opens the window, checks the lifecycle and compares sampler counters across window destruction and single-instance reopen. It discounts time spent opening the WebView at the one-second sampling cadence. The smoke build deliberately rejects snapshot requests during the stale test while acquisition continues. Use ordinary builds for operation. No diagnostic control commands are added to production IPC.
