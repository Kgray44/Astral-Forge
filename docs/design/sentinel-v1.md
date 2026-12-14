# Sentinel v1 · provider integration

The shared contract is [astral-sentinel::v1](../../crates/sentinel/src/v1.rs). Depend on the repository path `crates/sentinel` or pin a reviewed Git revision. This is a library for the native collector. No global installation, listener, elevation or hardware control. The Rust types and their Serde JSON representation define this version. Breaking changes require a new module and envelope version. Never select a decoder from a bare version shared with another protocol.

```toml
# From native/Cargo.toml when adopting the library
astral-sentinel = { path = "../crates/sentinel", version = "1" }
```

## Provider session

Send one typed request at a time. The first JSON frame is `{"version":1,"body":"Initialize"}`. Its success response is `{"version":1,"body":{"Ok":"Ready"}}`. Open the envelope before dispatch. Reject incompatible versions and frames over 8 MiB. Return short fault codes. Keep raw diagnostics private.

1. Initialize or Recover → Ready. Discover → Catalog. Repeat discovery on hardware or dependency changes. Increment generation on changes and reconnects. The host retains the matching catalog alongside evidence.
2. Sample explicit series IDs with the host stamp for polling or on-demand reads. Subscribe with Event or Stream and explicit IDs, then drain using Next → Batch or Idle. Unsubscribe → Ready. No implicit subscription or unbounded producer buffer.
3. Health → Health reports state, last fault and redacted diagnostic counters. Cancellation is shared, cooperative in process. Shutdown → Stopped releases owned resources. A worker supervisor must enforce hard deadlines for blocking APIs.
4. Use the Telemetry port for bounded live, history, subscription and event queries. Management stays native. Recording associates a benchmark with its exact catalog and batches. Storage remains with Echo.

## Measurement rules

- Identify a series by provider and stable descriptor ID. Preserve original_id, original_unit, source, class, provider version and generation. Use canonical unit and explicitly describe conversions and aggregation in semantics. Numeric uncertainty is absolute in canonical units. Display names never establish equivalence.
- Supply opaque host-local device anchors from a common resolver. Use persistent keys only with durable evidence. Scope transient topology to boot. Require boot, numeric ID and exact creation ticks for tasks. Never use a marketing name, slot index alone, PID alone or exported serial.
- All times and durations use integer microseconds within the JSON safe integer range. UTC counts from Unix epoch. Monotonic time shares a host run origin. Sample time equals stamp minus age. Zero interval denotes an instantaneous read or absent baseline. Counter and histogram counts are unsigned decimal strings. Histogram buckets are disjoint with inclusive upper bounds followed by overflow.
- Good values match their descriptor kinds. Wrapped carries an explicitly evidenced finite-width cumulative count. Reset breaks the delta baseline. All other qualities carry null, including stale, unsupported, denied, invalid and gone. A gap breaks continuity. Never substitute zero or infer a wrap solely from a falling count.
- Phase 1 Batch version 1 is its own millisecond protocol. Preserve its storage and frontend readers. Introduce a one-way decoder and opt-in adoption before changing those paths. Keep its PDH and vendor polling single-owner.

## Wiring the native host

The [observation example](../../crates/sentinel/examples/observe.rs) connects a provider, runs multiple ticks, records every batch and checks the replay before shutdown. The [worker binary](../../crates/sentinel/src/bin/sentinel-reference.rs) exports that adapter through private stdio. See the [contract decision](../decisions/T0-01-sentinel-contract.md), [isolation decision](../decisions/T0-02-sentinel-isolation.md) and [evidence](../evidence/sentinel-v1.md).

1. Construct a single SystemClock with host-local boot and unique run tokens. Pass its first stamp to Runtime with a bounded Hub and Scheduler. Use the same clock for all sources in that run. An uncertain boot identity should break continuity. The example scopes both tokens to one launch.
2. Supply the trusted adapter budget before connect. Declare the smallest allowed period, maximum unique series, duration, activities, drive allocations and exclusive keys. Include any conflicting polling domain shared with Phase 1. The host must know those claims before initialization. A newly discovered conflict requires a new admission. Do not infer permission from discovery.
3. For a cooperative adapter, implement sdk::Source and wrap it in Session. The wrapper validates each response against the catalog. Implement listen and unsubscribe only for advertised push modes. A push adapter owns a bounded upstream queue and reports loss through health diagnostics and discontinuity markers. Drain one occurrence per series per batch. Adapt timestamps to the host origin before emitting values. For blocking native integrations use Worker::start with a trusted leaf path and deadline, then connect the worker as a Provider.
4. Call Runtime::configure per polling series. Drive tick from a collector task at least as frequently as the shortest period, with fresh Conditions. Each tick revokes expired or unsafe leases first. It coalesces missed deadlines without catch-up bursts. Inspect every per-provider result and scheduler skipped and dropped counts. An Adaptive policy may change cadence within the descriptor and host budget. Manual Sample and Next requests require advance first and the identical stamp.
5. Use Management::manage for discovery, health and recovery. A successful catalog change invalidates old live state, queued jobs and subscriptions. Reconfigure after discovery. Recover a cooperative adapter explicitly. For a dead leaf call disconnect, start a fresh worker and reconnect after backoff. The host remaps restarted generation numbers monotonically. Stop with cancellation and explicit shutdown. Inspect cleanup errors.
6. Ingest provider batches through Hub. A batch uses a single generation, strict sequence and unique series IDs. Repeated event occurrences require sequential batches. A failed batch leaves the previous history intact. The host marks a gap on the first sample, skipped sequence, scheduler loss or a wall-clock step over 500 ms. A backward monotonic timestamp fails validation. Start a new runtime on run or boot change.

## Lookup, arbitration and consumers

- Hub::devices groups local aliases by kind and anchor. Preserve package/core/group topology in resolver tokens, scope transient GPU adapter IDs to boot and require verified cross-API mapping. Anchor process and thread IDs to exact creation ticks. Hub::topology resolves attributed links such as a sensor observing a device, a logical processor belonging to a core or a display driven by an adapter. Refresh links when endpoint generations change.
- Use discover for all descriptors, including unsupported entries. Check dependencies, access requirements, states and verification before sampling. Descriptor IDs are local to a provider. The source field identifies the API or instrument. Use the description for raw interpretation, coverage limits, original name and conversion. Keep unit strings exact. No implicit conversions, inferred counter width, fabricated precision or assumption of sensor accuracy.
- Use Hub::select with a reference series, current stamp, ordered preferred providers, absolute tolerance and maximum time skew. Equivalence requires a shared physical anchor, taxonomy, semantics, kind, class and normalized unit. Include aggregation, hardware domain, update window and reset domain in semantics. Choose priority with sampling cost and trust in mind. Missing, failed and expired readings have no eligible value. Expose fallback, reason, confidence, alternatives and conflict. Gauge disagreement includes both reported absolute uncertainties. Verification is a declaration until independently checked.
- A live snapshot combines the latest observations of different ages. Preserve original batches in Echo. Use the candidate generation and original sequence for evidence. Never compute a rate across switched_from, a gap, an unknown interval or a bad endpoint. Only use counter_delta on compatible cumulative baselines. Count strings do not include leading zeroes or a sign.
- Frontend subscribers request a bounded page with subscribe(after, limit), starting at cursor zero. Advance to the returned cursor, report lost records, and resubscribe from the current catalog on reconnect. Use live for an age-adjusted snapshot. Window times for history are inclusive monotonic batch times within one run. correlate filters structured events by actual occurrence time. Pages follow commit boundaries and sort by first occurrence or batch time within the page. Merge individual events across pages by occurrence, provider, sequence and ID for a complete timeline. A late arrival cannot reorder a previously delivered page.
- Serialize results in a v1 Envelope. Keep IPC authenticated and local, expose only selected read ports, bound payloads and coalesce rendering. The crate does not authorize a webview to choose providers, executables or physical workloads. Tape is a bounded single-catalog implementation of Recording for fixtures and small captures. Finish before encoding. Decode into an empty, dedicated replay Hub. Use Echo for durable retention and preserve the catalog and run with every epoch.

## Limits and safety

The implementation allows 32 concurrent leases and up to 100,000 declared series reads per second in aggregate. A lease lasts at most five minutes. Periods below 100 ms require high-frequency admission. ETW, profiling, physical benchmarks, low-level access and storage each require explicit approval. Low-level access is exclusive. Benchmark and profiling leases are exclusive and require fresh safe sensors, AC, a quiet window, an independent watchdog and visible stop. The governor uses both free-space readings and outstanding reservations. A projected 30 GiB or less on either drive rejects storage. These are library ceilings. Caller policies may be stricter. No physical activity is launched by admission.

One frame or tape is bounded at 8 MiB. A tape supports 4,096 batches. A catalog and a batch each support 8,192 series. A scheduler holds up to 256 pending jobs. A Hub charges catalog plus batch bytes against up to 64 MiB and retains up to 65,536 batches. Query pages contain at most 256 batches and fit within the frame budget. An expired sample has null value when age reaches stale_us. An adapter must signal stale or missing if upstream age cannot be trusted. The host cannot detect a stuck sensor returning fresh timestamps by itself.

## Phase 1 migration and rollback

1. Keep the Phase 1 native reader, SQLite schema and UI unchanged. Feed an already acquired native JSON Batch to phase1::decode with the source revision and a generation. One millisecond becomes 1,000 microseconds by checked multiplication. Boot, run, sequence, gap, raw key, source, unit and null quality survive import. CPU and GPU marketing labels are ignored. Device labels become run-scoped sensor aliases. A legacy estimate remains explicitly unspecified with a description of its origin. No zone is promoted to a die sensor.
2. Import offline first. When the transformed catalog changes, increment generation before registering it and ingesting its batch. Preserve the legacy record alongside its conversion. Missing upstream original units or counter semantics cannot be recovered from a legacy normalized gauge. Keep those series separate until the owning provider supplies verified mappings.
3. In the Phase 1 integration PR, adapt the existing collector output once. Compare IDs, nulls, intervals, units, gaps and costs on identical data. Maintain one PDH/NVML owner. Add versioned catalog persistence via Echo and opt-in typed read ports. Qualify restart, pressure, UI and overhead before switching readers. To roll back, disable the adapter and read the retained native records. No destructive migration is needed.

## Reproduce

After checking the local storage reserve, run from `crates/sentinel` with Rust, Cargo, rustfmt and Clippy. Add `--offline` to Cargo build and test commands when the locked dependencies are cached.

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
Get-Content -Raw tests/fixtures/psapi-process-count.json | cargo run --locked --example replay
# Windows only. Store captures in a fresh ignored directory.
$dir = New-Item -ItemType Directory -Path "../../.private/sentinel-$([guid]::NewGuid())"
cargo build --locked --example observe
.\target\debug\examples\observe.exe | Set-Content -Encoding ascii -LiteralPath "$dir/record.json"
Get-Content -Raw "$dir/record.json" | cargo run --locked --example replay
# On the configured AERO only, during an exclusive observation window
.\examples\overhead.ps1 -OutputDirectory "$dir/cost"
```

The reference emits ASCII JSON for these three OS gauges. Other providers should preserve UTF-8. The cost script checks the laptop guard and samples the example process. It stops its own observation on detected build overlap, preserves incomplete files and retries within a bounded interval. Do not use a partial pair or count a CI replay as physical qualification.
