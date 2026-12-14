# Echo T7 • history and analysis

[Implementation](../../crates/echo) · [Sentinel v1](sentinel-v1.md) · [Evidence and limitations](../evidence/echo-t7.md)

## Inspect a recording

Run in the repository root after checking free space. The first command lists series IDs, units and capability states. The second selects a recorded process count. The optional last argument is an investigative threshold in that metric's units. Here 470 demonstrates the filter on the supplied tape. It has no significance for machine health.

```powershell
$sample = 'crates/sentinel/tests/fixtures/psapi-process-count.json'
Get-Content -Raw -LiteralPath $sample | cargo run --locked --manifest-path crates/echo/Cargo.toml --bin echo-report
Get-Content -Raw -LiteralPath $sample | cargo run --locked --manifest-path crates/echo/Cargo.toml --bin echo-report -- ProcessCount 470
```

The command consumes one UTF-8 Sentinel v1 tape on stdin. It replays into a dedicated Hub and an in-memory Echo store. The JSON report goes to stdout. Counters and timings go to stderr. Gauges include extrema, mean and nearest-rank p95 over the full continuous series. A gap or bad reading produces an explicit error for those calculations. The optional threshold groups consecutive exceedances, with three samples for sustained activity. No transition windows are supplied by this command. Inspect the quality counts before interpreting episodes.

A tape must be closed, fit 8 MiB and contain at most 4,096 batches. The command rejects replay that would evict any source frame from the 64 MiB Hub. Use the streaming API for larger captures. A legacy Phase 1 JSON batch has a different protocol. Use T0's dedicated one-way importer for that batch. The First Light example is a separate bounded reader for older laboratory JSONL.

## Native host integration

1. Keep a single polling owner. Feed committed cursors from `Runtime::tick` to `Inbox::capture` with the current Hub. Report missing cursors and provider errors. A bounded Inbox admits up to 256 records and 64 MiB of serialized catalogs plus batches. Smaller budgets are supported. A full queue returns `Exhausted` and counts discarded samples. Flush on the host's storage lane. For sustained throughput use `Store::append` directly with up to 64 same-stream batches per atomic transaction, at most 8 MiB combined. Each catalog is also capped at 8 MiB.
2. Configure `Sampling` per polling series with its base cadence, the admitted minimum period from T0 and measured provider cost. Pass it to the existing scheduler. Steady activity uses the base, idle doubles the period and detail mode, targeted anomalies or an active diagnostic can halve it. Saver mode, missed deadlines, thermal or resource pressure take priority and quadruple the base. Aim to spend at most 2% per lane subject to provider bounds. T0 keeps authority over the aggregate lease. Refresh inputs and reconfigure on generation changes. A suggestion never starts a session or authorizes high-frequency collection.
3. Use `Store::open` with an absolute private path in an existing directory. Reserve `Policy::reservation()` with the T0 storage governor, accounting for a rollback journal, and supply a callback that verifies the live lease on every transaction. Windows additionally checks C, D and the data directory against the 30 GiB floor. Missing free-space information stops persistence. Linux also checks the target filesystem with `statvfs`. File admission fails closed on other platforms. `Store::memory` is for bounded ephemeral use.
4. Page through `streams` and obtain the corresponding `catalog`. Every stream scopes an exact catalog to boot, run, provider, generation and optional recording. Original IDs, units, semantics, source class, device anchor, sequence and verification travel with that evidence. Never combine a replaced device with its predecessor. `history` selects inclusive batch stamps. Advance `Window.after` using that database's page cursor until an empty page. Pages contain at most 256 batches and fit the frame limit. The Hub's live cursor has its own namespace. Echo does not reconstruct counts already purged by retention. Use quality, sequence, gap, tier and queue counters when assessing coverage.
5. Start `track` at cursor zero for an exact series window. Monotonic observation time is the host stamp less sample age and any **residual** collection latency. Never deduct a delay twice. Supply a reviewed timing model for each source. `correlate` returns indices into the supplied tracks and possible intervals including sample duration and timing uncertainty. Include the longest relevant interval after the target window when loading overlapping work. Use the original event map and sequence to inspect a match. Up to 64 tracks, 8,192 points per track, 16,384 scanned frames per track and 8,192 matches. Overflow fails explicitly.
6. Time actual provider calls and client handoff with `time_provider` and `time_delivery`. Read `Store::costs` for ingestion, commits, storage, queries, maintenance and process memory. `Inbox::metrics` covers enqueue, backlog, rejected samples and high-water bytes. Timings overlap and should not be summed. A zero call count means no measurement. Working set is process-wide. Rendering and acknowledgment need separate instrumentation.
7. Shut down the provider through T0, then `close` the Inbox to reject new inputs and drain pending work. Cancellation before dequeue preserves the backlog. A failed in-flight write is counted and reported. Retry draining remaining batches with a fresh token or explicitly `discard` them. No autonomous threads or services survive the store.

## T10 storage handoff

Use a single Echo database and one host-owned writer for Sentinel v1. Horizon and the dashboard can open a small, fixed set of `Store::reader()` connections to that file. These have no migration or write API. Stop and drain any previous live history sink at cutover. Preserve legacy recordings for the explicit importer. Keep read models and presentation caches disposable. Neither the benchmark nor a dashboard owns a second historical timeline.

Deserialize the owner's trusted settings into [`StorageBudget`](../../crates/echo/src/store/budget.rs), call `validate()`, and use that same value for `open(path, verify_lease)` and `inbox()`. Unknown fields fail. Missing settings use defaults. Apply changes at a drained close and reopen. This illustrative Windows configuration raises both reserves and allows short raw retention. Choose a cap and windows from measured traffic before enabling a subscription.

```json
{
  "c_free_bytes": 34359738368,
  "d_free_bytes": 42949672960,
  "volume_free_bytes": 32212254720,
  "writer_cache_kib": 12288,
  "queue_bytes": 16777216,
  "queue_items": 192,
  "commit_frames": 8,
  "policy": {
    "mib": 192,
    "codec": "Zlib",
    "raw_us": 60000000,
    "ten_us": 600000000,
    "minute_us": 3600000000,
    "benchmark_us": 86400000000,
    "critical_us": 604800000000,
    "event_us": 3600000000
  }
}
```

- Reserve `(3 × mib + 8) MiB` for the database, journal and overhead. For 192 MiB that is 584 MiB. T0 keeps aggregate admission and revocation authority. The callback verifies the live storage lease, including outstanding allocations and owner policy. Use `check_windows([c, d, target])` on available amounts net of *other* reservations. Echo checks actual free bytes again at open and before writes. Each Windows reading after subtracting the full reservation must exceed its own threshold and 30 GiB, including on a different target volume. Linux defaults to 2 GiB free on the target after reservation. These checks cannot constrain unrelated writers.
- Accept 1–256 queued batches, 1 byte–64 MiB serialized, and 1–64 frames per commit. The budget defaults to 32 batches, 16 MiB and eight frames. Legacy `Inbox::new` still commits one at a time. Charge an immutable catalog once while shared. Flush only adjacent batches sharing that catalog, boot, run and tier, within the 8 MiB limit. Flush on a host deadline even when groups are short. A failed group rolls back and counts every discarded sample. Keep the remaining queue bounded and expose gaps. Only committed batches are durable.
- Set the writer cache target to 512–16,384 KiB (default 2,048). Each reader has its own 2 MiB page target. Each connection caches up to 12 validated epochs and 16 MiB of decoded JSON size. Object allocations, indexes, allocator overhead and query results cost additional RAM. Page targets and queue charges cannot substitute for measuring process RSS.
- Use bounded history pages. A reader's `track` holds one snapshot across its pages. Separate history requests can see maintenance or newer commits. Treat `Timeout` as contention and cancel obsolete views. Do not stretch the busy timeout to mask stalls. A generation change starts a new stream. Never join task histories on a PID, TID or label alone.
- Run `layout()` during idle periods for physical page count in bytes, reusable pages and payload sizes. From representative intervals budget for new catalogs, retained frames, events, recordings, both rollup widths, indexes, fragmentation and room for a maintenance transaction. Shrink admitted active sets or slow sampling before the cap. On reserve denial or `Exhausted`, stop new writes, report missing coverage, and recheck admission before resuming. Never override an owner floor or silently shorten a protected lifetime.

The [hosted measurements](../evidence/echo-durable.md) use deliberately short windows to exercise expiry. They cover the storage consumer in isolation. T0 keeps its per-catalog, scheduler and aggregate limits. Split synthetic input across providers without interpreting a 10,000-series file result as permission to collect that many live lanes. When adopting this revision in a downstream locked Rust host, refresh the Echo dependency entry for Linux `libc` and run locked checks there.

## Retention and recovery

The default 128 MiB page cap is independent of age. Configure 4–4,096 MiB and positive retention windows in microseconds through the Sentinel safe integer limit. Require raw ≤ 10-second ≤ minute lifetime and raw ≤ event lifetime. Run one `maintain` step at a time with a trusted host UTC watermark. Schedule maintenance even during idle periods. Back off on failure, cancellation or reserve loss. Budget each call for at most 32 raw frames, 8 MiB of raw data and 8,192 samples plus bounded expiry work. Schedule additional steps while progress continues. Age limits are applied by maintenance, with one bucket's granularity for summaries.

| Data | Default | Behavior |
|---|---|---|
| Raw | 7 days | Fold into both resolutions before removing the original in the same transaction |
| 10-second buckets | 30 days | Per series and stream, aligned to run monotonic time |
| 60-second buckets | 365 days | Computed directly from samples, independent of 10-second expiry |
| Events and explicitly critical frames | Until cap | Separate lifetimes. Mixed batches keep event samples after raw expiry |
| Benchmark recordings | 365 days | Expiry uses last UTC. Partly removed recordings cannot be compared |

Summaries appear as raw samples expire. Query both tiers at a retention boundary. Each bucket retains counts by quality, gaps, valid count, mean, extrema with sequence and time, maximum reported measurement uncertainty and a signed logarithmic distribution with 16 bins per octave. Quantiles return a band. Counter extrema remain exact decimal strings. Histogram counts sum in u128 only for matching bounds. An incompatible histogram fails maintenance and leaves the input intact. Categories retain 32 distinct keys plus an overflow count. Mark important diagnostic intervals critical when the full sequence matters.

SQLite uses FULL synchronous rollback transactions, secure deletion, a configurable writer cache target, schema and application identifiers, startup quick-check and a page limit. Payloads include Sentinel version, decoded length, codec and CRC. Initial unchecksummed records remain readable. Recovery leaves damaged or newer stores in place for inspection. Keep the database and any journal together. Pressure can stop new writes before an age horizon is reached. Reuse expired pages only after successful maintenance. Never silently erase critical observations to keep collecting. Uncommitted and queued data can be lost at crash. To roll back, stop the consumer and retain its files separately from Phase 1.

## Interpretation

- `Track` exposes typed delta, rate, ratio, percentage-point comparisons and rolling statistics. Require compatible unit strings and bound skew including uncertainty. A decreasing counter needs T0's explicit wrap evidence. Missing, reset and stale endpoints break continuity. Delta-kind counters use their supplied intervals. No extrapolation across boot, run, source or gap.
- `energy` integrates W or mW gauges trapezoidally. Declare the measurement scope and supply completed operations and rendered frames for the exact interval. Joules and observed average power are estimated. Gaps suppress whole-run efficiency. Component or unknown scope cannot establish total system energy. Battery depletion uses a battery device with Wh, mWh or charge percentage. A positive result denotes discharge.
- Bind reviewed pressure and independent delay descriptors to `diagnose` with workload-specific targets. `detect` distinguishes a transition, a spike, sustained pressure, missing data, a discontinuity and a provider fault. `availability` checks T0 health even when no new frames arrive. Thermal and power rules require direct boolean limit evidence. A temperature or power reading alone cannot establish throttling. Findings require overlapping sustained observations outside known transitions, return alternatives and follow-ups, and express only an association. Synthetic evidence is labeled. The thresholds and role assignments require calibration by the owning provider and workload.
- `Fingerprint::build` compares up to 32 aligned gauge tracks using completed work, duration, means, p95, sequential changes and time quarters. Distance ranges from zero to one. It is descriptive and sensitive to near-zero signals. It does not identify applications or infer foreground intent.
- For trials use `begin` with opaque environment labels, T0 `Recording::record` for each batch and `finish`. `compare_recordings` requires 3–64 unique baseline/candidate pairs with equal sample counts and matched relative timestamps within 5% of the shortest interval. Match device, descriptor, provider version, workload, hardware, power, cooling, driver, profile, build, background and protocol. Only the named intervention may differ. Use alternating, independent repetitions. Each recording contributes one mean. The report includes paired differences and a deterministic 2,048-resample percentile bootstrap interval. A small sample can understate uncertainty. An interval excluding zero still requires a practical effect threshold and independent confirmation.

Treat private catalogs, event fields, host-local anchors, environment labels and report output as sensitive. The local host must supply redacted inputs and protect its data directory. No export, telemetry upload, broker, hardware controls, elevated privileges or licensed UI assets are involved.
