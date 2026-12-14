# Sentinel, Spectrum, Echo and Horizon

## Metric families
CPU per-core usage, effective clocks where exposed, package power, thermal and limit reasons; GPU per-engine activity, clocks, VRAM, power, temperatures, utilization and limit reasons; iGPU and NPU supported counters; memory commit, working sets, faults, paging, bandwidth where measurable; storage IOPS, throughput, latency, queues, health and temperature; battery charge/discharge/capacity; network interface activity, retransmits and test latency; presentation frame times and modes; process lifecycle, threads, CPU, GPU, I/O and ancestry; driver errors, DPC/ISR traces, sleep/resume, power changes; collector overhead and dropped samples. Never infer nonexistent sensor values as readings.

Adapters must advertise supported fields and distinguish unavailable, denied, stale, estimated, measured and derived. Validate counter units, resets, wraparound, shared GPU-engine accounting and device changes. Avoid double-counting child processes or shared memory. Use PID plus creation time to avoid identity reuse.

## Acquisition strategy
Initial core cadence 1 s; slow sensor/inventory polling 5–60 s; events on change; bounded burst diagnostics at rates supported by sources. Frame times event-driven where available. Measure sampling cost and change cadence dynamically. Prefer external presentation traces, not game hooks. Detailed traces opt-in and bounded.

## Spectrum
Maintain separate axes for human attention and computational activity. Foreground duration, input-idle time, process-tree CPU/GPU/I/O, rendering activity, resource trend and optional ECC task state form features. Classify open/dormant/foreground active/background productive/waiting/suspended/unknown. Use rules first, calibrated local classification later, temporal smoothing and confidence. A focused game with an idle Codex window is gaming, not mixed; a game with productive compilation is mixed. Cloud-only agent activity may be invisible to local counters; represent uncertainty and optional explicit task feed. Never infer content from typed input.

Test alt-tab bursts, loading screens, minimized games, video playback, browser-based work, background builds, remote tasks and unknown applications. Provide user correction and track accuracy against labeled sessions.

## Echo
Session state machine: candidate -> active -> segmented -> cooling-off -> finalized; use dwell and hysteresis; record transitions, profile/environment changes, anomalies, gaps and boot identity. Allow annotation, merge/split and deletion. Preserve raw observed facts when labels are corrected. Distinguish active duration from wall time and unobserved gaps.

Replay scrubs synchronized charts, process families, thermal state, configuration and events. Live and replay clearly labeled. No reconstructed value represented as measured. Aggregate distributions and extrema correctly; percentiles are not averages of percentiles.

## Storage
Starting retention: raw core/process 7 days, 10-second rollups 30 days, minute rollups 1 year, summaries/events/experiment receipts until deletion or storage cap. Configurable retention and disk budgets, compression, batch writes, bounded indices and recovery. Rollups preserve count/min/max/mean and suitable distribution sketches. Surface data gaps and collector health. Never consume reserved storage; pause or shed data gracefully.

## Horizon
Compare matched sessions by workload, hardware, power, cooling, driver and profile version. Identify correlations and plausible bottlenecks with confidence, not causal claims from coincidence. Detect regressions and recurring contention. Export a redacted manifest, summaries, selected raw chunks, recipe, provenance, limitations and configuration history. Include machine-readable JSON/CSV and concise Markdown. No automatic external sharing.

## Universal Telemetry Program
See [universal design](telemetry-universal.md), [provider coverage](telemetry-providers.md) and [qualification](telemetry-qualification.md). These refine Sentinel acquisition and Echo/Horizon integration; the retention baseline above remains the starting policy subject to bounded class-specific budgets.
