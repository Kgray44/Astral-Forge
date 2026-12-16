# Echo T7 • validation and storage decision

**LOCALLY_VERIFIED** for the Rust library and offline command, 2026-12-14. Source `97d1e3fa54135796d701406a5dc79e42b14b5ef1`, Sentinel v1 from main `ec56e67`. This record covers T7.01–T7.12 and contributes to AF-001, AF-005, AF-010, AF-011 and AF-013. The desktop and roadmap phase exits have separate acceptance criteria. [Usage and integration](../design/echo-t7.md).

The [durable history addendum](echo-durable.md) measures file-backed mixed-rate workloads with concurrent readers, provider turnover, maintenance and process interruption. The original in-memory comparison below remains a separate baseline.

## T7.01, T7.02 and T7.12

Keep T0's bounded in-process Hub for live reads. Use SQLite with indexed time bounds, full synchronous rollback transactions, one stored catalog per stream and zlib level 3 for payloads of at least 256 bytes. The plain codec remains available. Both retain the same typed values. A hot ring is fast but loses its contents on exit. Compared with plain SQLite, compression traded write throughput for much smaller storage on the repeated synthetic gauge schema. The [First Light experiment](../decisions/0001-first-light.md) separately measured small durable transactions. None of these measurements establish sustained disk throughput for Echo.

[Windows job](https://github.com/Kgray44/Astral-Forge/actions/runs/49374559597/job/151956181801) · [Ubuntu job](https://github.com/Kgray44/Astral-Forge/actions/runs/49374559597/job/151956182332) · [Sanitized timing and allocation data](echo-t7-scale.json)

Release build, bundled SQLite 3.50.2, fixed T0 Synthetic source, 2,048 series × 24 frames, 49,152 samples and 5,134,379 JSON input bytes. Three transactions of eight frames per SQLite run. Rotate the three implementations over three runs. Query frames 10 through 12 five times per run and compare all 6,144 returned samples and metadata to the originals. Table gives the median and range of three ingest rates, then median and nearest-rank p95 across 15 warm queries. The p95 here is the maximum. Time includes validation and decoding. Serialization was timed separately.

| Runner | Store | Samples/s, median (range) | Query ms, median / p95 | SQLite allocated bytes |
|---|---|---:|---:|---:|
| Windows | T0 Hub | 1,179,551 (1,136,160–1,185,411) | 0.893 / 1.191 | — |
| Windows | Plain | 1,086,314 (1,025,474–1,114,419) | 8.526 / 9.038 | 6,021,120 |
| Windows | Zlib | 785,713 (763,943–787,891) | 9.092 / 14.250 | 294,912 |
| Ubuntu | T0 Hub | 1,507,601 (1,357,606–1,511,373) | 0.644 / 0.974 | — |
| Ubuntu | Plain | 1,485,149 (1,468,289–1,497,456) | 6.716 / 6.868 | 6,021,120 |
| Ubuntu | Zlib | 977,509 (965,401–981,506) | 7.002 / 7.112 | 294,912 |

All three ran in memory. Peak process working set or high-water RSS including inputs was 27,611,136 bytes on Windows and 26,095,616 on Ubuntu. Hub charged 25,017,442 logical budget bytes including repeated catalog accounting. That charge is not its physical memory usage. Windows synthetic generation took 4,901 µs for 24 calls and page serialization took 45,144 µs for 45 calls. Ubuntu took 4,940 and 27,026 µs respectively. No browser timing is implied. Short, warm, highly compressible workloads on hosted runners are unsuitable for a hardware performance claim. Recheck with actual production distributions before tuning retention budgets.

The local Windows development host also ran a three-pass synthetic comparison before the checksum change. The separate hosted runs above cover the checked-in codec. A local run with detected build overlap was discarded. No physical stress, sensor competition, firmware changes, tuning or third-party software installation was performed.

## Tests and evidence boundaries

- **Durability and resources.** The suite uses an actual file, migration from schema 1, a child exiting before commit, restart, corruption, truncated payloads, unchanged-length JSON damage and future schema rejection. Storage leases in the journal test are simulated. The separate live admission test exercises rejection before creation, then file reopen where both volumes pass. The hosted Windows environment can refuse allocation. The capacity test fills a 4 MiB in-memory SQLite page budget. No physical drive was filled. Other cases cover queue saturation, cancellation, shutdown and transactional rollup with retained spikes, denied samples, exact counter extrema, histogram counts, events, benchmarks and critical frames.
- **Recorded replay.** The CLI and library tests consume the sanitized [five-frame T0 capture](../../crates/sentinel/tests/fixtures/psapi-process-count.json) of Windows GetPerformanceInfo ProcessCount. The separate offline First Light reader round-tripped 146 private frames with 146 good observations each of PDH total processor busy percentage, psutil memory percentage and index-zero NVML power normalized to watts. Only these three fields were selected. The legacy reader derives relative time from UTC, has file-local identity and cannot qualify timing or attribution. Raw JSONL remains in the original private captures directory. No device was queried during replay.
- **T7.03–T7.05, T7.07 and T7.09.** Synthetic tests cover 64-bit count arithmetic, explicit wraps and resets, gaps, duplicate timestamps, mismatched units, rolling statistics, battery sign, incomplete power scope, late-event windows and uncertainty-aware correlation across five source families. T0 Runtime dispatch, actual queueing, provider loss and recovery, lease floors and cadence choices use a synthetic source. The live-state API reads health without starting a provider.
- **T7.06 and T7.11.** Test each of CPU, GPU, memory, VRAM, storage, scheduling, interrupt/DPC, frame pacing, thermal throttling and power limits with paired synthetic signals, normal response and known transition controls. Verify a temperature alone cannot support a throttle finding. No inference about this laptop follows from these tests.
- **T7.08 and T7.10.** Repeatability tests compare deterministic shapes and deliberately reversed execution patterns. Paired synthetic recording tests include small scheduler jitter and reject a power-source mismatch. The distance is an investigative feature, with no validated recognition accuracy. Real repeated benchmarks, workload-specific useful-effect thresholds and hardware calibration remain open.

## Reproduction and dependencies

Windows x86-64, rustc 1.99.1, standard user. Use the locked Cargo graph, rustfmt and Clippy. SQLite and flate2 follow Phase 1's library choices. No database server, optional vendor SDK, licensed assets or redistributable binary is included. Review dependency notices before shipping binaries. The native host retains responsibility for controller-free acquisition, lease renewal, redaction, the storage worker, visibility and UI timing. No end-to-end collector overhead, new physical hardware verification or owner acceptance is claimed.

After the storage guard, run from `crates/echo`. On the AERO, the scoped two-job Cargo build used a dedicated D drive target and a 192 MiB C plus 1 GiB D allocation estimate. Reassess for a fresh dependency cache. Run the scale example in a separate quiet window after compilation. The example caps the workload and checks a 45-second deadline between cases.

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
cargo build --locked --release --examples
cargo run --locked --release --example scale
Get-Content -Raw ../sentinel/tests/fixtures/psapi-process-count.json | cargo run --locked --bin echo-report -- ProcessCount 470
# Optional, with a private completed Phase 0 capture
cargo run --locked --release --example first_light -- $privateCapturePath
```

The two operating systems passed the hosted checks linked above. For rollback, remove the Echo consumer and retain its separate private database and journal. The Phase 1 schema and acquisition path remain unchanged.
