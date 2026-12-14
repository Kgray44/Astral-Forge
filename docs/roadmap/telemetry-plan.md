# Universal Telemetry Program — parallel roadmap v1.0

The owner reports Phase 1 and all T0–T9 workstreams launched on 2026-12-14. This is reported execution status, not completed implementation. Keep application phases 0–8 intact; telemetry milestones supply their capabilities. [Governance](../governance/telemetry-program.md) | [Design](../design/telemetry-universal.md) | [Providers](../design/telemetry-providers.md) | [Qualification](../design/telemetry-qualification.md).

## Work packages and dependency gates

### T0 — Architecture

Gate: T0 owns shared contracts; publish early; Phase 1 bridge.

- T0.01 — Provider contract
- T0.02 — metric schema
- T0.03 — hardware identity
- T0.04 — capability registry
- T0.05 — scheduler/timebase
- T0.06 — isolation
- T0.07 — arbitration
- T0.08 — SDK/fixtures
- T0.09 — resource governance
- T0.10 — integration ports

Exit: scoped implementation or documented unsupported disposition, relevant contract/fixture tests, dependency/license/overhead evidence, and physical verification tracked separately.

### T1 — Native Windows

Gate: T0 contract; coordinate Phase 1 native adapters.

- T1.01 — PDH
- T1.02 — inventory
- T1.03 — processes/threads
- T1.04 — memory
- T1.05 — network
- T1.06 — power/battery
- T1.07 — storage
- T1.08 — reliability
- T1.09 — display/audio/peripherals
- T1.10 — coverage explorer

Exit: scoped implementation or documented unsupported disposition, relevant contract/fixture tests, dependency/license/overhead evidence, and physical verification tracked separately.

### T2 — Hardware sensors

Gate: T0; exclusive low-level polling admission.

- T2.01 — HWiNFO
- T2.02 — LibreHardwareMonitor
- T2.03 — Ryzen SDK
- T2.04 — SMART/NVMe
- T2.05 — EC/cooling
- T2.06 — arbitration
- T2.07 — sensor semantics

Exit: scoped implementation or documented unsupported disposition, relevant contract/fixture tests, dependency/license/overhead evidence, and physical verification tracked separately.

### T3 — GPU and accelerators

Gate: T0; coordinate T1 identity and Phase 1 NVML.

- T3.01 — NVML
- T3.02 — NVAPI
- T3.03 — ADLX/ADL
- T3.04 — Intel IGCL
- T3.05 — DXGI/D3DKMT
- T3.06 — hybrid topology
- T3.07 — NPU
- T3.08 — vendor coverage

Exit: scoped implementation or documented unsupported disposition, relevant contract/fixture tests, dependency/license/overhead evidence, and physical verification tracked separately.

### T4 — Graphics performance

Gate: T0; coordinate T5 sessions and T3 topology.

- T4.01 — PresentMon
- T4.02 — frame metrics
- T4.03 — statistics
- T4.04 — presentation
- T4.05 — workload attribution
- T4.06 — self-profiling
- T4.07 — recordings

Exit: scoped implementation or documented unsupported disposition, relevant contract/fixture tests, dependency/license/overhead evidence, and physical verification tracked separately.

### T5 — Deep tracing

Gate: T0; coordinate T4 ETW ownership.

- T5.01 — ETW manager
- T5.02 — scheduling
- T5.03 — storage I/O
- T5.04 — network
- T5.05 — ISR/DPC
- T5.06 — memory
- T5.07 — graphics correlation
- T5.08 — timeline
- T5.09 — capture modes
- T5.10 — overhead

Exit: scoped implementation or documented unsupported disposition, relevant contract/fixture tests, dependency/license/overhead evidence, and physical verification tracked separately.

### T6 — Specialized profiling

Gate: T0; bounded admission and documented feasibility.

- T6.01 — AMD μProf
- T6.02 — CUPTI
- T6.03 — Nsight
- T6.04 — Intel PCM
- T6.05 — Windows PMU
- T6.06 — PIX
- T6.07 — profiling orchestration
- T6.08 — semantics

Exit: scoped implementation or documented unsupported disposition, relevant contract/fixture tests, dependency/license/overhead evidence, and physical verification tracked separately.

### T7 — Intelligence and history

Gate: T0; extend Echo/Horizon and Phase 1 store.

- T7.01 — Storage
- T7.02 — retention
- T7.03 — derived metrics
- T7.04 — adaptive sampling
- T7.05 — anomalies
- T7.06 — bottlenecks
- T7.07 — correlation
- T7.08 — fingerprinting
- T7.09 — energy
- T7.10 — comparison
- T7.11 — evidence engine
- T7.12 — self-observability

Exit: scoped implementation or documented unsupported disposition, relevant contract/fixture tests, dependency/license/overhead evidence, and physical verification tracked separately.

### T8 — Qualification

Gate: Start fixtures now; independent evidence per provider and integrated release.

- T8.01 — Registry
- T8.02 — accuracy
- T8.03 — overhead
- T8.04 — reliability
- T8.05 — safety
- T8.06 — stability
- T8.07 — licenses
- T8.08 — lab
- T8.09 — acceptance matrix
- T8.10 — integration
- T8.11 — reporting

Exit: scoped implementation or documented unsupported disposition, relevant contract/fixture tests, dependency/license/overhead evidence, and physical verification tracked separately.

### T9 — Explorer

Gate: T0; extend Phase 1 UI with synthetic fixtures then real sources.

- T9.01 — Metric catalog
- T9.02 — topology
- T9.03 — provider health
- T9.04 — graphs
- T9.05 — history
- T9.06 — timeline
- T9.07 — benchmark comparison
- T9.08 — diagnostic evidence
- T9.09 — provenance
- T9.10 — custom collections
- T9.11 — overhead
- T9.12 — accessibility and motion

Exit: scoped implementation or documented unsupported disposition, relevant contract/fixture tests, dependency/license/overhead evidence, and physical verification tracked separately.

## Integration waves
1. T0 publishes reviewed contracts early; all other streams can investigate and build fixtures concurrently. Keep Phase 1 running.
2. T1/T2/T3 integrate independently against stable T0 and one collector; T9 works against fixtures. Adopt Phase 1 compatibility bridge before replacing readers.
3. T4/T5 coordinate trace ownership; T6 profiling is on demand. T7 extends Echo/Horizon incrementally with real providers and replay. T8 qualifies each slice.
4. Integrated milestones: Alpha 1 native foundation; Alpha 2 hardware sensors; Alpha 3 accelerators; Alpha 4 frame telemetry; Alpha 5 kernel traces; Alpha 6 profiling; Beta 1 diagnostics; Beta 2 historical analysis and qualification; 1.0 integrated observatory. No milestone bypasses application safety or owner acceptance.

## Application phase alignment
| Application phase | Telemetry contribution |
|---|---|
| 0 | Preserve historical First Light evidence; no retroactive coverage claims |
| 1 | Native core, stable contracts, history, tray lifecycle and real Explorer; T0/T1/T3 bridge |
| 2 | T8 lab/admission, T4/T6/T7 benchmark evidence |
| 3 | T1/T3/T5 process and workload signals; Spectrum remains owner |
| 4 | T2 identified thermal/power and T7 uncertainty; Helios remains owner |
| 5 | Qualified fresh evidence for Nexus; no telemetry authorization of control |
| 6 | Redacted findings and optional Oracle; no automatic raw upload |
| 7 | T7 history, replay, diagnostics, exports and comparison |
| 8 | Actual external hardware, integrated overhead, owner review |

## Coordination
Use isolated branches and scoped ownership. T0 owns canonical contract changes, Phase 1 owns current runtime until coordinated adoption, T8 owns independent acceptance, T9 coordinates UI with application phases. Prefer cloud for parallel implementation and fixtures; local physical access separately admitted, one exclusive benchmark at a time. Do not create redundant project/worker infrastructure. Report blockers instead of inventing hardware support. Update the machine-readable status on meaningful evidence changes.
