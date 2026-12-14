# Universal telemetry — qualification and engineering laboratory

T8 owns independent integrated qualification; each provider owner supplies focused tests and evidence. Existing [safety](../governance/safety.md) and [First Light bounds](../evidence/first-light.md) prevail.

| Gate | Required evidence |
|---|---|
| Contract | version compatibility, valid/invalid wire, units, precision, counter resets/wraps, gaps, identity and generation |
| Synthetic | deterministic clock, reference provider, malformed data, timeout/crash, missing dependency, denial, saturation, disconnect/reconnect |
| Replay | sanitized recorded fixture with known expected results; ordering, time alignment, loss, statistics and provenance |
| Physical | actual device/API/driver versions, supported/unsupported inventory, matched readings with sampling/averaging uncertainty, clean shutdown |
| Integrated | one owner per polling domain, no duplicate attribution, bounded IPC/store, sleep/resume, restart, pressure and migration, no interference |
| Overhead | repeated matched baseline vs collector vs visible/hidden UI vs diagnostics; CPU, RAM, handles, disk writes, dropped events, latency, dGPU wakes, energy where valid |
| Safety | explicit admission and independent watchdog, cancel, sensor loss, AC transition, hardware faults, reserve failure, exclusive benchmark, task-owned cleanup |
| Privacy/license | sanitized receipts, no raw private data, identifiers or restricted assets; dependency obligations and installation approval |
| UX | real-data navigation, missing/stale/estimated states, keyboard, contrast, DPI, reduced motion, large catalog, owner walkthrough |

Use a capability registry keyed by provider/version, hardware, OS/driver/firmware, metric, privilege, method, evidence, date, known conflicts and status. Package status uses repository lifecycle vocabulary; evidence levels are separate (synthetic, replay, physical, integrated, owner). Unsupported/blocked capabilities include reasons and next safe action. Never infer physical support from CI.

## Lab design
Reusable deterministic provider and clock, capture/replay, fault injection, throughput generator, comparator, benchmark manifest, clock alignment tests, compatibility catalog and resource supervisor. Extend T0 fixtures rather than duplicate infrastructure. Benchmark high cardinality (e.g. 1,500 device series plus dynamic process series), burst events and slow consumers. Measure actual bytes/day, query percentiles, ingestion loss and bounded memory; preserve loss markers. Test invalid/unknown sensor identities and distinguish upstream stale values from fresh timestamps.

## Initial targets
Existing Phase 1 collector target average CPU <1%, RAM <100 MB where feasible, hidden UI near-zero rendering. Proposed passive CPU <0.5%, standard expanded backend <150 MB only as a separate experimental budget (not relaxation of Phase 1), delivery freshness <250 ms after acquisition, no attributable idle dGPU wakeups. Define observation windows and normalized CPU denominator, repetitions, variance and workload tolerance. Targets are not results. Do not declare equivalence from noisy short runs.

## Physical admission
Cloud implementation and fixture tests may run in parallel; physical tests need a shared machine lease for conflicting providers and exclusive measurement workloads. Check actual available storage on all affected volumes, configured reserves, power, input/active work, required identified sensors, hardware errors and independent stop mechanism. Do not treat generic ACPI temperature as die temperature. No uncontrolled combined loads, no raw-disk write tests, no unrelated process termination. If thermal prerequisites fail, defer high-duty trials. Record partial/aborted runs. Qualification never authorizes automatic tuning.

## Receipt template
Package / requirement IDs; commit; environment and dependency versions; mode and sampling configuration; scenarios and repeats; expected vs observed; raw evidence local reference/hash; sanitized results; uncertainty and overhead; failures/unsupported items; cleanup; next action; independent review and owner state.
