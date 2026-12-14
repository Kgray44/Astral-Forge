# T0-02 · Isolation, deadlines and admission

Decision for T0, 2026-12-14. [Tests](../../crates/sentinel/tests/isolation.rs) · [Provider host](../../crates/sentinel/src/runtime.rs)

## Failure model

One provider can deny access, lose a dependency, panic, abort or stop answering. Other sources and the desktop must remain usable. A Rust unwind boundary can contain a cooperative adapter panic. It cannot stop a blocked native call, process abort or memory corruption. An abandoned thread could continue touching a device after its lease had been reassigned.

## Decision

Allow trusted, bounded Rust work and reviewed lightweight OS reads in process. Use a dedicated leaf process for blocking APIs, crash-prone FFI, low-level providers and experimental adapters. The native host selects a fixed trusted absolute executable. Only typed request and response frames cross private inherited pipes. Launch without a shell, without elevation, with no network listener. Never expose executable paths, launch switches, vendor commands or the management port to a frontend.

Use one request in flight per provider, one bounded channel in each direction and one I/O thread per worker. A parent deadline covers pipe writes and reads. At cancellation, timeout, framing failure or disconnect the host closes its request channel, terminates and reaps the owned child, and joins the pipe thread. Normal shutdown calls the adapter first. A fresh worker discovers a new generation. Backoff and reconnect policy belong to the caller. Never spin-restart an unavailable sensor.

Process isolation assumes a trusted leaf with no subprocesses or inherited pipe copies. It provides fault containment. It grants no authorization to execute untrusted code. Descendant containment, stuck kernel teardown, privileged drivers, global vendor locks and a watchdog for physical experiments require specific host safeguards before enrollment. A child can still affect the machine if it is allowed to issue unsafe requests. T0 issues no such requests.

## Resource ownership

The host admits an explicit budget before initializing an adapter. Low-level claims require verified noninterference with external users and exclusive keys. Integrators coordinate a single governor across Sentinel callers. The in-memory governor cannot reserve resources in unrelated processes or inspect hardware independently. Wire the existing application or machine supervisor to supply fresh conditions, reviews, storage checks and the independent stop path before physical work. A lease only records admission.

Scheduled calls due together run concurrently and commit in stable provider order. A tick waits for the slowest participating call. Worker deadlines bound slow calls under the leaf assumptions. Keep the collector off the UI thread, size deadlines below the intended freshness horizon, and surface missed intervals. Busy sources coalesce. Consumers see bounded pages and explicit loss. Never move safety watchdogs into this sampling loop.
