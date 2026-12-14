# T6 · Specialized profiling evidence

2026-12-14 · AF-001, AF-010, AF-011, AF-012, AF-013 · [Feasibility](../design/profiling-t6.md) · [Usage](../../crates/profiling/README.md)

Baseline main 5b12fe8, published Sentinel contracts d1cc021 and runtime through 0713d28. Matrix b6111f3 preceded code. Initial Windows fixture from the first reader at 5fda908. Cost harness and runtime 903075d. CLI and tests 9cf8aea. Local Rust and Cargo 1.99.1 on Windows build 26300, AMD Ryzen AI 7 350, family 26 model 96 stepping 0, Radeon graphics and GeForce RTX 5070 Laptop GPU. No continuous collection, driver installation, hardware controls, protected game access or temperature attribution.

| Work | State and evidence | Remaining gate |
|---|---|---|
| T6.01 | Feasibility documented. AMD product and support tables checked. Exact SKU unconfirmed. No uProf acquired. | Vendor confirmation and separately admitted event, driver and license checks. Energy analysis unavailable in reviewed release notes. |
| T6.02–03 | IMPLEMENTED for data-only Systems activity import. Kernel and memcpy fields and overlap tested with synthetic CSV. An in-memory SQLite projection of two synthetic tables excluded a second process and reproduced the fixture. | No real NVIDIA activity export, CUDA instrumentation, occupancy, counters or replay accuracy test. |
| T6.04 | IMPLEMENTED for Intel family 6 PCM System IPC export. Synthetic two-header fixture and rejection on non-Intel metadata. | No Intel device, approved native driver or captured vendor report. |
| T6.05 | LOCALLY_VERIFIED for read-only source inventory and process/thread cycle APIs. Direct TraceQueryInformation results matched WPR 10.0.26100.10068 on all 17 IDs, names and interval ranges including Timer. | No PMU slots reserved, ETW counter collection or validation of hardware event meanings. |
| T6.06 | PIX timing and GPU capture requirements assessed. | No PIX or DirectX capture. Coordinate any external timing acquisition with T4/T5. |
| T6.07–08 | LOCALLY_VERIFIED for passive CLI, T0 admission tests, raw cycle precision, gaps, recorded replay, result validation and failure cleanup. Expensive session approval and safety changes exercised synthetically. | T0 review, production host wiring, independent T8 qualification and owner review remain open. |

## Reproduction

From `crates/profiling` use the [guarded build instructions](../../crates/profiling/README.md). Run `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked --all-targets`. On the local host use the reserve check before each build and add `--offline` to Cargo builds and tests with the cache available. The T6 workflow runs on Windows and Ubuntu. Hosted checks cover code and fixtures. They cannot qualify this laptop.

21 local tests passed, including native Windows handle selection, malformed source lists, approval and conflict handling, clock jumps, timeout, denied access, disappearance, recovery, resource caps, cancellation, recording failures and CLI output. The [sanitized fixture](../../crates/profiling/tests/fixtures/windows.jsonl) preserves the original five cycle totals and monotonic timestamps. IDs and creation ticks are replaced and UTC shifted. The delta is 2,771,842 OS cycles over 401,454 µs. Replay uses the T0 SDK. Vendor fixtures are synthetic.

On the physical host, a 600 ms limit at 100 ms produced six self observations through the CLI tape pipe. A separately selected shell with 400 ms limit produced four. T0's replay example retained all batches in each case. Wrong creation ticks returned Disconnected. An overlapping second CLI returned Conflict. A targeted Ctrl+Break to the owned console group returned Cancelled after seven reads. A disposable sleeping target exited after thirteen reads and returned Disconnected. Neither incomplete stream ended as a completed capture. Ctrl+C uses the same handler. No unrelated process was stopped.

## Short passive overhead check

The Windows example uses the shared T0 monitor. On AC in a quiet window without competing builds or benchmarks, run `cargo build --locked --offline --example observe` after the build guard. Then run `& ..\sentinel\examples\overhead.ps1 -OutputDirectory '.\captures\t6-cost-new'` from this crate with a fresh ignored destination. The monitor reserves 16 MiB on C and zero on D. It checks build processes, starts only the observation example, samples every 200 ms and imposes a 12 s process deadline.

Private receipt `crates/profiling/captures/t6-cost-05/cost.jsonl`, SHA-256 `10326EE5B16A8E488BCB59A6BECF0CBCE3B600849432DC1CA5C6AFF64E21A9E6`. Earlier attempts were refused during builds or aborted on overlap. The incomplete 01 and 04 directories remain local and are excluded. The completed sequence was idle, sample, sample, idle, idle, sample. Each fresh debug process either slept for four seconds or observed its own process five times at 1 Hz over 4.002 s. No competing build was detected during the completed sequence.

| Quantity, three windows per mode | Sleep | Observe |
|---|---:|---:|
| Last sampled process CPU ms, mean ± sample SD | 10.42 ± 9.02 | 62.50 ± 15.63 |
| Peak sampled working set, bytes, mean ± sample SD | 12,488,704 ± 4,096 | 13,241,003 ± 4,730 |
| Process cycles within window, mean ± sample SD | 99,135 ± 13,038 | 36,451,883 ± 1,332,857 |
| Peak sampled handles | 148 | 150 |
| Net handle change at window end | 0 | 0 |
| Tape bytes | no tape | 2,946–2,947 |

All 15 observations replayed. The CPU counter is coarse and the external sample includes process startup. One idle CPU reading was zero at this resolution. The internal cycle window excludes serialization and replay. Waits check cancellation approximately every 10 ms. PowerShell monitoring costs are outside the process. No inference about wall time from cycles, GPU wakeups, energy, game impact, steady-state observer budgets or expensive vendor profiling. Short overlap can escape process polling. ReserveGuard is an instruction-level check for owned writes, without OS quota enforcement or coverage of external applications, cloud jobs and unaware existing writers.

## Integration boundary

T6 stays isolated in its own crate, workflow and documents with a scoped README link and roadmap receipt. T0 at 1bf2ba2 adds documentation and bounded retries to its monitor after this measurement. It leaves runtime code unchanged. Coordinate the desktop with Phase 1 after T0 review. No shared protocol, storage schema, polling owner or phase acceptance was changed. The CLI can be retired by stopping the command. Local recordings remain private and under operator control.
