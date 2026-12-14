# Sentinel graphics providers

Read-only, x64 Windows/MSVC. See the [T10 integration and sampling policy](../../docs/evidence/gpu-power-t3.md), [observed capabilities](../../docs/evidence/gpu-t3.md) and [Sentinel v1 contract](../../docs/design/sentinel-v1.md). The crate does not start with the desktop app.

## Offline checks

Use Rust stable, VS C++ Build Tools and Windows SDK 10.0.26100 or newer. Portable tests run without Windows. Apply the host storage guard before writes or builds.

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
cargo build --locked
python -B -m unittest test_cost
```

Only T0's trusted supervisor should launch the workers. Use [Controller](src/host.rs) for discovery and samples. Start with Passive. The argument-based worker remains available to T10's existing launcher. The fixed binaries support a path-only supervisor. Both use private Sentinel v1 stdio. Ship neither vendor SDKs nor private captures. No private driver interfaces, driver installation, elevation or device configuration is required.

## Separately admitted physical windows

Do not run these commands during a hold. Each invocation needs a distinct approved quiet window, independent safety and thermal clearance, storage admission and a visible stop. Confirm clearance with T2, T4, T8 and Phase 1. HWiNFO without readable SM2 can still be polling. Do not stop another producer to obtain a slot. No builds, competing sensors, benchmarks or traces. Use AC and the existing configuration. Never force a state change.

Use the locked debug build, existing Python psutil dependency and the reviewed [T8 lease](https://github.com/Kgray44/Astral-Forge/blob/bb082cb/probe/machine_lease.py). Until T8 lands, pass `--t8-root` pointing to that trusted checkout. The default is the repository root. Missing gate, existing slot or access failure stops the run. The outer controller owns `Global\AstralForge.Qualification.v1` through worker cleanup. The flag records prior admission. It grants no permission by itself.

Build both the worker and the private `gpu-admission` helper with the locked build above. One hardware-free helper owns a Sentinel v1 Governor per window. It reserves the 64 MiB C receipt allowance and the PnP budget, admits each additional source separately, and checks revocation before further work. It keeps the reference lease through worker shutdown. A failed check ends the attempt. The outer controller waits for owned subprocesses before releasing the T8 lease. Keep the Windows ReserveGuard precheck and independent safety requirements in place. The helper cannot coordinate unrelated processes.

For an admitted baseline from this directory, use `python -B cost.py pnp --admitted`. Retain local stdout, including incomplete attempts. The controller checks idle input, AC, common conflicts and free space at entry and during the window. Allow 64 MiB on C and zero on D for console-only operation. Guard the actual destination separately if saving output. The observation deadline is 40 seconds plus bounded in-flight calls and cleanup. Each pipe exchange, including request write and response, has a 3 s deadline. The last PnP observation must be under two seconds old before intervention. Ctrl+C interrupts and cleans up owned workers. Process checks cannot detect every producer. Stop on safety changes, sensor loss or unexpected hardware behavior.

- **Trial evidence.** Keep one JSON-lines stream per invocation. Each event carries the trial ID, UTC and monotonic time. The locked record identifies the worker, dependency lockfile and Python scripts by SHA-256. The acquisition records include worker version, catalog generation, series count and sample quality counts. Require an explicit successful end record after cleanup, unchanged build, intact sequence and independent admission checks. A missing end record, stale power evidence, concurrent activity or a failed check excludes the window. A completed window alone grants no qualification. Retain each exclusion under its own trial ID.
- **Active acquisition cost.** In a new slot replace `pnp` with one approved source from `engines`, `dxgi`, `dxcore`, `clients`, `nvml`, `nvapi`, `adl` or `igcl`. Require three stable observations with all applicable devices D0. One discovery and three short diagnostic samples are bracketed by PnP checks. This is a diagnostic cadence, independent of desktop periods. Keep native microseconds, round trip, CPU seconds, working set, handle change and faults distinct. Abort on transition or inventory change. Report per-provider sample count, mean, sample SD and peaks from repeated clean windows. Reject interrupted windows from performance comparisons.
- **Wake-risk boundary.** Only after separate explicit admission for an activation-risk observation on a naturally sleeping device, add `--sleeping-target <PCI-key-from-baseline>` to one selected source. Three stable D3 observations are required on that key. The harness permits one discovery and no repeated candidate samples. Other relevant devices must be D0. For a single NVIDIA board, isolate successively longer call sequences in separate clean windows using `nvml-load` (System32 DLL only), `nvml-init` (adds initialization and shutdown), `nvml-count` (adds device count), and `nvml-handle` (adds indexed handle acquisition). Compare against a PnP-only control and, only if separately cleared, a full `nvml` discovery. These debug-only boundaries measure total child time. No sensor API supplies the reference.
- **Interpretation.** Compare matching initial states, power source, ambient conditions and background activity. Alternate control and intervention order across at least three independently admitted pairs. Wait for natural return to baseline. Compare with an independent external power record, including no-software-observer intervals to evaluate PnP itself. Use UTC to align windows. PnP is sampled immediately after the intervention and for four further one-second intervals. Cache lag and transient wakes between samples remain possible. D3 to D0 is a candidate association. An already-D0 run is inconclusive for wake risk. No transition observed cannot prove zero impact. Keep evidence private and publish only sanitized aggregates.

## AERO X16 active-only checks

For an independently admitted low-rate diagnostic add `--first-light-root <trusted First Light checkout>` with its existing Python dependencies. Require T8 handoff, HWiNFO exit and a fresh safety check. Use one source per slot. This path requires three stable PnP observations with all PCI displays already D0 and NVIDIA present. It runs the existing First Light `lab.watch` check in a bounded child before and after the candidate under the T2 low-level mutex. Each such child initializes NVML and exits before the next reader. A STOP file in that checkout's `captures` directory, a failed check or an observed power change excludes the window.

Use only where all existing safety requirements can be enforced. The safety probes themselves can influence power and timing. Exclude these records from wake attribution and performance comparisons. The First Light path rejects sleeping targets and NVML boundary trials. On this laptop those trials remain excluded until independent safety inputs are available.

## AMD NPU reports

Use `xrt::import(report, original_stamp)` for one previously captured English XRT platform or AIE partition report. A fresh, independently admitted `xrt-smi examine` report may be piped directly to `xrt-report.exe`, which timestamps receipt and writes a standalone Sentinel Tape to stdout. Never use that receipt clock for archived input. The importer retains only allowlisted numeric fields, suppresses incomplete totals, and rejects ambiguous reports. Raw partition reports may contain private process names. No scheduled command execution or inference workload is included.
