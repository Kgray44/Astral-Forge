# Astral Forge documentation

Founding baseline v1.0 · 2026-12-14

## Authority
The owner-approved charter and safety requirements govern implementation. Domain designs refine them; the phase plan determines delivery scope. Architecture decisions document choices and evidence, not permission to weaken requirements. If conflict arises, safety and privacy prevail; record and resolve the conflict rather than silently rewriting authority.

| Document | Responsibility |
|---|---|
| [Charter](governance/charter.md) | Product scope and permanent principles |
| [Safety and privacy](governance/safety.md) | Control boundaries, data and recovery |
| [Engineering workflow](governance/development.md) | Evidence, integration and acceptance |
| [Architecture](design/architecture.md) | Runtime and subsystem contracts |
| [Telemetry and sessions](design/telemetry.md) | Sentinel, Spectrum, Echo, Horizon |
| [Telemetry governing standard](governance/telemetry-program.md) | T0–T9 authority, safety and parallel ownership |
| [Universal telemetry design](design/telemetry-universal.md) | Semantic architecture and Explorer |
| [Provider catalog](design/telemetry-providers.md) | Candidate interfaces and metric coverage |
| [Telemetry qualification](design/telemetry-qualification.md) | Independent evidence and lab gates |
| [Telemetry phase plan](roadmap/telemetry-plan.md) | Parallel work packages and dependency gates |
| [Sentinel v1](design/sentinel-v1.md) | T0 provider integration, queries and Phase 1 migration |
| [Contract decision](decisions/T0-01-sentinel-contract.md) | Series identity, arbitration and history |
| [Worker decision](decisions/T0-02-sentinel-isolation.md) | Failure isolation and resource ownership |
| [Sentinel evidence](evidence/sentinel-v1.md) | Windows observations, synthetic tests, overhead and limits |
| [T10 desktop integration](operations/fusion-t10.md) | Registration, dependencies, profiles, build, recovery and rollback |
| [T10 evidence](evidence/fusion-t10.md) | Replay, hosted performance, failure checks and open gates |
| [T8 qualification](operations/qualification-t10.md) | Independent physical acceptance procedure |
| [Echo T7](design/echo-t7.md) | Local replay, retention, analysis and host integration |
| [Echo evidence](evidence/echo-t7.md) | Storage comparison, recovery, reproducibility and limits |
| [Echo durable history](evidence/echo-durable.md) | Hosted mixed-rate workloads, storage budgets, query latency and T10 limits |
| [Echo retention and readers](evidence/echo-retention.md) | Schema 3 fidelity, bounded concurrent snapshots and repeated expiry |
| [Synthetic laboratory](design/crucible.md) | Workloads and experimental method |
| [Thermal intelligence](design/helios.md) | Cooling and environmental modeling |
| [Adaptive optimization](design/nexus.md) | Overdrive, profiles and AutoTune |
| [AI intelligence](design/oracle.md) | Oracle and API accounting |
| [Experience design](design/experience.md) | Visual and motion system |
| [Presentation universes](design/presentation-universes.md) | Shared desktop lifecycle, Emberwild design and asset register |
| [Emberwild delivery](roadmap/emberwild.md) | Workstreams, integration and acceptance |
| [Emberwild evidence](evidence/emberwild.md) | Rendering limits, reproducible checks, observations and open gates |
| [Brand identity](design/brand-identity.md) | Starforge geometry, variants and colors |
| [First Ignition](design/first-ignition.md) | Standalone preview, production and integration |
| [First Ignition evidence](evidence/first-ignition.md) | Visual review, render and performance measurements |
| [Phase plan](roadmap/phase-plan.md) | Implementation sequence and exit gates |
| [First Light execution brief](roadmap/phase-0.md) | Immediate implementation task |
| [Status](roadmap/status.json) | Machine-readable delivery status |
| [First Light evidence](evidence/first-light.md) | Portable baseline, capability matrix and costs |
| [Runtime and motion decision](decisions/0001-first-light.md) | Stack choice and proposed Phase 1 sequence |
| [Native runtime decision](decisions/0002-ignite-the-core.md) | Native measurement, storage, lifecycle and motion boundaries |
| [Ignite the Core operations](operations/ignite-the-core.md) | Build, local use, privacy and recovery |
| [Ignite the Core evidence](evidence/ignite-the-core.md) | Verification status, capability matrix and open gates |

Future records: docs/decisions/ for ADRs; docs/evidence/ for sanitized acceptance receipts; docs/operations/ for implemented user and recovery guides. Create these when actual records exist. Do not commit private raw evidence.
