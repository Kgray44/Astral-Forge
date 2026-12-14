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

Run `cargo test --locked --all-targets` from `crates/sentinel`. The initial contract publication covers the boundary and wire tests. Runtime qualification is tracked separately.
