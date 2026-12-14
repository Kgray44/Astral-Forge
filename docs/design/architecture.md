# System architecture

## Runtime topology
```mermaid
flowchart TD
  HW[Windows and supported hardware interfaces] --> S[Sentinel collector]
  S --> B[Typed local event bus]
  B --> E[Echo history store]
  B --> W[Spectrum workload inference]
  B --> H[Helios thermal estimator]
  W --> N[Nexus policy evaluator]
  H --> N
  E --> O[Overdrive experiments]
  O --> C[Crucible runner]
  C --> S
  O --> N
  N --> P[Scoped control broker]
  P --> HW
  E --> A[Oracle advisory service]
  A --> O
  E --> L[Horizon analytics]
  B --> UI[Desktop observatory]
  E --> UI
```

## Proposed stack
Evaluate Rust native collector/broker and Tauri + React/TypeScript UI, with Windows APIs, ETW/PDH, supported vendor APIs and a durable local store. Compare alternatives in Phase 0; do not lock in unsupported libraries. SQLite metadata plus batched compressed time-series chunks is an initial candidate; benchmark against simpler alternatives. No unnecessary distributed services. Use one installable desktop product with independent collector lifecycle.

## Core contracts
MetricDescriptor: stable ID, unit, source, scope, counter semantics, sampling policy, quality.
SampleBatch: schema version, boot ID, monotonic and wall time, source, measurements, sequence, quality.
SystemEvent: timestamp, category, source, severity, evidence references, redacted fields.
WorkloadEstimate: foreground family, background active families, scores, confidence, evidence, model version.
EnvironmentEstimate: observed devices/power, cooling class, confidence, validity horizon.
Session: ID, segments, actual start/end, configuration epochs, source quality, summary.
Recipe: version, seed, timeline, primitives, budget, safety envelope.
Experiment: baseline/candidate identities, runs, comparison, uncertainties, rollback and disposition.
PolicyDecision: objective weights, permitted actions, rejected actions, rationale, evidence, expiry.
ControlReceipt: authorization, prior/new state, apply/readback, verification, restoration.
AIReceipt: request identity, model, usage, cost, context manifest and finding references.

## Execution
Collector publishes bounded queues with backpressure; drop or aggregate low-priority data explicitly with counters rather than block critical control. Use monotonic timestamps for durations, UTC for persistence, local time for display. Track boot changes and gaps; do not interpolate across shutdown as if measured. Separate UI sampling/render rate from collection. Prefer OS-supported passive APIs and vendor read interfaces.

IPC uses authenticated local-user channels, typed commands, size limits and least privilege. Broker validates every request independently. Unprivileged collector remains functional without elevation; request elevation only for bounded operations. No public listener by default.

## Lifecycle
Start/stop collection explicitly; optional startup registration; tray status; crash recovery; graceful flush; configurable retention; safe uninstall restoring managed settings. Keep versioned schema migrations and configuration backups. Updates must not silently activate tuning or AI.

## Deployment
Large local data on a selected drive with free-space floors; never assume drive letters. Initial baseline targets C: and D: if present, with owner-configured reserves. Separate source, runtime data, benchmark scratch, exports and restricted UI assets. No cross-project mutation. Optional future ECC adapter reads scoped task metadata and exposes resource recommendations, not uncontrolled job termination.

## Universal provider extension
The [Universal Telemetry Program](../governance/telemetry-program.md) extends Sentinel and the typed bus through versioned provider adapters, capability discovery, source arbitration and bounded admission. See [semantic design](telemetry-universal.md). T0 owns exact contracts; preserve Phase 1 readers through explicit compatibility migration. Echo remains the sole history authority.
