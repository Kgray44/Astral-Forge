# T0-01 · One Sentinel boundary across providers

Decision for T0, 2026-12-14. [Contract and migration](../design/sentinel-v1.md) · [Evidence](../evidence/sentinel-v1.md)

## Context

The Phase 1 collector already reads Windows and vendor data, writes batches to Echo and presents them through a typed frontend. Its one-second numeric snapshots cannot represent multiple independent clocks, exact 64-bit counters or structured events without loss. Replacing its reader in place would make old data ambiguous. Starting another hardware polling service would compete for devices.

## Decision

Keep a single native collector. Share a Rust library independent of Tauri, Windows bindings except for the reference adapter, and storage engines. Consumers use versioned Serde types. Contracts were published first at `d1cc021` on [PR #2](https://github.com/Kgray44/Astral-Forge/pull/2). The runtime adds validation, scheduling, admission, replay and query implementations without changing that wire module.

A provider publishes an immutable catalog generation. Batches reference it by provider, version and generation. A source change replaces the catalog atomically and breaks continuity. A runtime run uses one clock origin. A durable key also includes the run. Catalog metadata travels once per generation in durable storage. A hot history record holds a reference and charges the full catalog against its byte budget for conservative accounting.

A resolver supplies common opaque anchors, backed by provider evidence. Provider-local names stay aliases. A topology link is an explicit, attributed connection between two generation-bound endpoints. A connection never proves identity. Unknown mappings stay separate. Process and thread identities require a boot epoch and creation ticks in addition to the numeric ID.

Keep every source series. Choose a display source only within the same device, taxonomy, kind, measurement semantics, class and unit. The configured preference order can account for upstream cost and verified reliability. Then compare verification, freshness and stable identifiers. Keep conflicts visible. Preserve the selection reason and source sequence with a conclusion. Break calculations on a source switch or discontinuity.

## Consequences

- The exact counter representation costs more bytes than binary encoding. It survives JavaScript consumers. Batching and catalog reuse keep metadata off the sample path. T7 owns storage codecs, rollups and measured retention.
- The current runtime supports up to 8,192 scheduled series, 32 providers and 64 MiB of charged hot history. These are limits on inputs and retained serialized data. Allocator, thread and index costs are additional. T8 measures integrated memory.
- Existing Phase 1 clients can stay on their current protocol during migration. Consumers need an explicit bridge for old records, a new run when the monotonic origin changes and capability discovery after reconnects.
- A central database migration or an always-running second broker would introduce two sources of truth during Phase 1. Keep both out of T0.
