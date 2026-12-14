# T6 · On-demand processor and GPU analysis

The local CLI reads one Windows task's cycle counter or a small, existing profiler export. Nothing runs at startup. No driver installation, elevation, workload launch, PMU programming, remote listener or vendor DLL loading. [Feasibility by interface](../../docs/design/profiling-t6.md) · [Verification and limits](../../docs/evidence/profiling-t6.md) · [Sentinel v1](../../docs/design/sentinel-v1.md)

## Try it on Windows

Use PowerShell in this directory with Rust installed. Follow the host storage rule before writing. The example budgets cover the small debug targets here with dependencies cached locally. Recheck the guard before each build and adjust estimates if the cache or destination differs.

```powershell
$guard = Join-Path $env:LOCALAPPDATA 'AeroStorageWatch\ReserveGuard.ps1'
function Test-ProfileBuildReserve {
    & powershell.exe -NoProfile -File $guard -EstimatedCBytes 536870912 -EstimatedDBytes 0
    if ($LASTEXITCODE -ne 0) { throw 'Reserve unavailable' }
}
Test-ProfileBuildReserve
cargo build --offline --locked
$reader = '.\target\debug\astral-profiling.exe'
& $reader sources
& $reader observe self 2000 250
```

`sources` lists HAL source ID, description, minimum and maximum interval. Compare locally with `wpr.exe -pmcsources`. Timer is a software source. This query makes no claims about free counter slots, permission to trace, support on other CPUs or raw event encodings.

`observe self` measures the diagnostic process. For a specific authorized task, resolve its identity immediately before use. This example selects the current shell. For a thread use `identify thread` with its numeric TID. Do not target protected applications.

```powershell
$identity = (& $reader identify process $PID).Split(' ')
if ($LASTEXITCODE -ne 0) { throw 'Task unavailable' }
& $reader observe @identity 2000 250
```

**Ctrl+C or Ctrl+Break stops the observation.** Arguments are a wall limit in ms and a period in ms. The CLI requests one immediate read and a total of floor(limit / period) reads. It returns after the last read. The period must be 100–5000 ms, the limit at most 60 s, with 2–256 reads. Delays never create catch-up bursts. A session holds one query-limited task handle, checks creation FILETIME ticks before use, checks for exit at each read and releases its Windows session-local mutex on exit. It requires 256 MiB available physical memory at open. The bounded hot history has a 1 MiB T0 payload budget. The result vector holds at most 256 additional batches. There is no disk writer. The CLI watchdog exits only this process on a stall after the limit plus 1 s for cleanup or after 3 s for discovery and imports. A watchdog exit (124), fault or missing terminal frame means incomplete.

The source is cumulative OS cycle accounting. Repeated values are possible. The first batch starts a new baseline. Never take a delta across a gap, stale observation, decrease, changed task, boot or generation. Use Sentinel's counter helpers. A decrease yields Reset with no value. This clock cannot establish running time or instructions per cycle.

## Output and replay

The default result on stdout is newline-separated `Envelope<Response>` frames containing a Catalog, Batches and Stopped on success. A fault ends the stream with Err and a nonzero exit. Diagnostic summaries go to stderr. Identity and source queries are human-readable. Keep task IDs, creation ticks, timelines and raw recordings local. There is no auto-export.

Use `--tape` before a capture or import for a single Sentinel SDK Tape on success. Use a byte-preserving pipe such as PowerShell 7.4+ between these native programs. This example shares the profiling target directory for the two builds.

```powershell
Test-ProfileBuildReserve
cargo build --offline --locked --manifest-path ../sentinel/Cargo.toml --example replay --target-dir target
& $reader --tape observe self 600 100 | .\target\debug\examples\replay.exe
```

On failure check the producer's exit status and reject partial bytes. The native host can send a completed `Capture` through `record` to Echo's `Recording` port or call `tape` and replay into a separate empty Hub. The benchmark key includes provider, run, generation and start time. Validation precedes recording. A failed sink never receives a success finish from T6. The sink owns rollback of any uncommitted rows.

## Read existing exports

These commands exercise **synthetic** data distributed with the tests. They require no vendor tools or hardware. For real captures supply the actual version, a unique positive local numeric capture ID, source metadata and trusted local CSV. External provenance is caller-declared. Treat external data as recorded and unverified. No cross-boot or live join by ordinal. Files are capped at 256 KiB, 256 rows and 60 s. Use comma delimiters, ASCII, LF or CRLF, no BOM or quoted fields. Invalid input rejects the capture. There is no executable input.

```powershell
& $reader pcm 2026.1 1 GenuineIntel 00090672 -300 tests/fixtures/pcm.csv
& $reader nsys 2026.1 2 1700000000000000 120 tests/fixtures/nsys.csv
```

* **PCM** requires the recorded CPUID vendor and hex leaf 1 EAX signature for Intel family 6, then the signed UTC offset in minutes for the entire file. Split at offset changes. Use the two-header PCM CSV shape shown by the fixture. The first five columns must be System Date, Time, EXEC, IPC, FREQ with one System IPC column. Only the reported System IPC is ingested. The exact counter group, rounding uncertainty and measurement interval are unavailable. Row timestamps are local milliseconds converted to UTC. Relative microseconds start at the first row. No interpolation, CPI inversion, per-core mixing or invented instruction totals.
* **Nsight Systems** requires UTC microseconds at exported timestamp zero and the source SM version as an integer. Use the [numeric SQL projection](nsys.sql) with a trusted local SQLite export containing both CUPTI tables. Bind the recorded global process ID, GPU ordinal and context, export column names and empty NULLs. Run the query in the tool you already use for that private report. Keep only a short capture with nonnegative bounds within the first 60 s. The 257th row detects overflow. Kernel names, paths and process IDs are excluded from output. Events keep exact ns bounds, durations, correlation ID, stream, device, context, byte counts and raw copy kind where applicable. Batch time floors start ns to µs. Overlap and ties are legal. Missing scope IDs, mixed contexts and nonpositive durations are rejected. Trace loss and unavailable clock alignment require independent review.

## Native admission

Use `windows::provider` with the host boot epoch, then `session::profile` with the shared, up-to-date T0 Runtime, Clock, an independently refreshed Conditions callback and Cancellation. The host owns the independent watchdog and stop path. T0 requires explicit Profiling approval, AC, fresh safe sensors, a quiet machine, watchdog and visible stop. A conflicting lease refuses the run. Safety is rechecked before sampling and during waits at approximately 100 ms intervals. Shutdown releases the owned lease. No API accepts a command string. Keep native FFI in a supervised process. The standalone CLI is disposable and applies T0's observation budget only to passive OS reads. It cannot enable high-cost profiling. Its named mutex covers other T6 observers in the same Windows session. It has no authority over external profilers.

This package does not start ETW, NVML, PDH, CUPTI, PCM, PIX or uProf. Future live vendor sessions need separate compatibility, privilege, ownership, loss, watchdog and overhead qualification. No Phase 1 reader or startup path changes.
