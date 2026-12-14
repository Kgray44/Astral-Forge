# Sentinel graphics providers

Read-only, x64 Windows/MSVC. See [T3 evidence and capability matrix](../../docs/evidence/gpu-t3.md) and the [Sentinel v1 contract](../../docs/design/sentinel-v1.md). This crate does not start with the desktop app.

## Build and check

From this directory, use Rust stable, VS C++ Build Tools and Windows SDK 10.0.26100 or newer. Portable contract and replay tests run without Windows. The optional local harness uses the existing Python psutil dependency. Apply the host storage guard before writes and builds.

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
cargo build --locked
python -B probe.py
```

The last command reads cached PCI device power and driver information plus the installed XRT DLL version resource. No adapter handles or vendor APIs in passive mode. A missing dependency or empty device set returns a short fault.

For diagnostics, first confirm exclusive ownership, including Phase 1 NVML, other low-level sensor software and any current physical trial. Run the following only on a suitable system when adapter activation is acceptable. The harness launches separate workers serially, prints local summaries without client identities and checks discovery, sampling, health and clean shutdown. Unexpected worker faults fail the command. Do not upload raw responses.

```powershell
python -B probe.py pnp dxgi dxcore clients adl nvml nvapi igcl pnp
```

Optional on an AMD system with the installed XRT utility, use one report per capture. Pipe the freshly acquired English output directly to the bounded importer. It writes a standalone Sentinel Tape to stdout. Receipt time is the capture timestamp. Never use archived input with this receipt clock. For existing data use `xrt::import(report, original_stamp)`. Multi-device reports require individual selection. Only numeric allowlisted fields are retained. The raw partition report may contain private process names.

```powershell
& "$env:SystemRoot\System32\AMD\xrt-smi.exe" examine --report platform | .\target\debug\xrt-report.exe
& "$env:SystemRoot\System32\AMD\xrt-smi.exe" examine --report aie-partitions | .\target\debug\xrt-report.exe
```

For the bounded, AC-only observer comparison on the reference laptop, run `python -B cost.py` in a quiet window without other builders, benchmarks or sensor owners. Use Ctrl+C to stop. It checks admission repeatedly for up to 190 seconds plus in-flight operations. Only compare modes when the NVIDIA adapter is already active. One NVIDIA energy counter is required. This measures short observer windows and does not stress hardware. Review the limitations in the evidence before interpreting results.

## Integration

1. Pick a trusted source from `SOURCES`. Only `pnp` is passive. Treat discovery itself as potentially activating on every other source. Acquire `Source::budget(period_us, duration_us, series)` through the T0 runtime before discovery. Vendor readers require LowLevel approval and external sensor clearance. T0 serializes those leases. Retain independent source catalogs in the same hub and rotate vendor leases. Keep the existing Phase 1 poller single-owner. Never start a second NVML loop.
2. Run `astral-gpu.exe <source> <opaque-boot-epoch>` inside a trusted supervisor. It calls T0 `worker::serve` with `Graphics::new(source, boot)`. Use one worker per source, absolute installed paths and host-supplied boot identity. Use T0 envelopes on private stdio, one request per line, no shell. The probe demonstrates an 8 s response deadline and 2 s shutdown wait. In-process callbacks support cooperative cancellation. Only a separate worker can isolate a blocked or crashing driver. T0's current `Worker::start` accepts a path only. The desktop host must supply the fixed source and epoch when it adopts this worker. No T0 edits or automatic desktop registration here.
3. Initialize, discover, schedule selected IDs via T0, then sample with the host stamp. Each call takes a complete bounded snapshot of its source and returns the requested subset. Use one batch per due group. Cadences are per series, minimum 1 s, default 1 s for `dxcore`, 30 s for `dxgi`, 5 s otherwise. `clients` is independent to avoid scanning tasks on every engine read. No polling threads or persistent buffer. Timestamps are host dispatch time with zero additional source age. Vendor averaging windows can be unknown. The codec API supplies its interval. Slow reads beyond the declared freshness horizon expire. The T0 hub ages samples after capture.
4. Re-discover on health diagnostic `rediscover`, hardware/driver or power transitions and periodically for process churn. Retain the corresponding catalog generation. Missing series become Gone, failed reads stay null, decreased cumulative counters break baselines, and first batches mark gaps. Recover after provider failure and shut down before releasing ownership. The worker frees DLLs and native handles at the end of each snapshot.
5. Resolve matching boot-scoped LUIDs across DXGI, DXCore, NVAPI and Intel. PnP and ADL use PCI vendor and bus/device/function in segment zero. NVML supplies its PCI domain. KMT reports the PCI tuple separately. Keep unmatched identities separate, especially on multi-segment or linked hardware. No serial numbers or UUIDs. A display endpoint is a path target within a catalog epoch. Pass `display_links` to the T0 hub for validation. `multi_adapter_activity` checks adjacent client batches for one task progressing on multiple adapters. It cannot infer transfers. Anchor client rows to boot, PID and creation ticks, never process name. A missing sparse engine row is not a measured zero. Do not sum per-process VRAM or overlapping engine percentages.

## Limits and dependencies

The wire limit is 8 MiB, with at most 8,192 series. Native bounds include 64 adapters per enumeration (128 ADL logical entries), 16 linked nodes, 128 engines per node, 256 candidate processes per adapter or vendor list and 64 display paths. Excess or changed data can require retry or return an explicit fault. XRT input is capped at 256 KiB. No elevation, driver install, privileged service, vendor writes, logger or UI dependency. Inaccessible task identities contribute to an unresolved count. Unsupported field exports are isolated. Adapters without usable identity can be omitted.

The native code uses Windows SDK interfaces and locally declared ABI layouts for public functions. Driver DLLs are loaded by fixed name from System32. NVAPI resolution uses only NVIDIA's published interface table. ADL2 reads a PMLog snapshot with supported flags. IGCL requests Level Zero and enumerates the available domains. The test resolver is a separate archive object referenced by Windows unit tests only. Vendor runtime terms remain with each supplier. No SDK headers, binaries, private API lists, third-party installers or license grants are included. Review redistribution terms before packaging any external runtime. See the matrix for the primary API references.
