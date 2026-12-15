# Sentinel hardware providers

This Windows x64 crate plugs into [Sentinel v1](../../docs/design/sentinel-v1.md). See [T2 discovery, limits and licensing](../../docs/evidence/hardware-t2.md) before use. No setup program, background task, startup change or network endpoint.

## Local inspection

From this directory in a Windows Rust environment, check both volume reserves before building. On the reference laptop use the following commands. The example assumes this checkout, target and temporary files are on C.

```powershell
powershell.exe -NoProfile -File "$env:LOCALAPPDATA\AeroStorageWatch\ReserveGuard.ps1" -EstimatedCBytes 536870912 -EstimatedDBytes 0
if ($LASTEXITCODE) { throw 'Storage unavailable' }
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
cargo build --locked --bins
.\target\debug\hardware-check.exe --replay-check
```

Add `--details` locally for names, units, provider IDs, values, ages and quality. Raw labels and recordings can contain sensitive identifiers. Keep them private. The replay check uses memory only and compares the decoded batch with its source. An absent optional provider does not prevent other queries.

To watch for an identified CPU report, run `.\target\debug\hardware-check.exe --watch-cpu`. This is a bounded 60-second read-only watch. Stop early with Ctrl+C. It retries discovery every two seconds, prints changes and leaves the producer alone. HWiNFO Sensors and Shared Memory Support must already be active. Only use an owner-authorized exclusive sensor session. Do not enable HWiNFO alongside an unqualified engine such as the laptop's active hardware monitor. Never renew sharing automatically. A Tctl/Tdie label is a provider report and cannot authorize a workload.

## T10 handoff and private qualification

Start the owner's installed HWiNFO in Sensors-only mode or click **Sensors** on the main toolbar. Leave **Sensor Status** running. Check **Shared Memory Support** in main Settings (also reachable from the tray icon). The System Summary clock display and saved preference alone do not establish a publisher. Observe all warnings and licensing limits. Never launch a second engine, automate renewal or change hardware access settings to fill gaps.

For physical checks, the outer controller holds `Global\AstralForge.Qualification.v1` from admission through cleanup, as agreed with T8. Require new creation with initial ownership, reject existing or denied handles and release on the owning thread. Coordinate Phase 1 first. Reserve `Global\AstralForge.LowLevel.v1` during external producer observation. T0 reserves `sensor.low-level` and `storage.health` for HWiNFO. Direct storage discovery also checks for an existing SM2 mapping. An absent map cannot exclude other pollers or a running HWiNFO instance. Host preflight and continued clearance remain required. These diagnostic commands assume an admitted controller. They do not acquire the machine lease themselves.

In a guarded private session use exactly one option with `hardware-check.exe`.

| Option | Output |
|---|---|
| `--sm2-tape` | HWiNFO only, full Sentinel v1 catalog and one batch of all statistics |
| `--sm2-series` | Same first batch and five more current batches spaced by at least two seconds. Inspect ages and gaps. Six calls need not yield six publisher updates |
| `--platform-tape` | One Windows battery batch, no storage or SM2 reads |

Each emits a single UTF-8 T0 Tape to stdout only after checking replay equality and worker shutdown. Check exit status before saving any bytes. Use a binary pipe, cap each recording at 8 MiB, create a new file under ignored local captures and keep hashes private. For example, from this crate after reserve checks and admission, run `python -B -c "import subprocess,pathlib,time; b=subprocess.check_output(['target/debug/hardware-check.exe','--sm2-series'],timeout=60); pathlib.Path('../../captures',str(time.time_ns())+'.json').open('xb').write(b)"` with an existing captures directory. A failure or generation change requires a new recording. Do not join boot IDs across launches. Use a single trusted host boot and run for paired work. Keep the initial gap and exclude missing, stale or repeated publisher ticks from independent comparisons. The ordinary unfiltered inspection includes direct storage and is inappropriate during external monitoring.

Use the catalog's device ID, original reading ID including statistic, original unit, type in the description, provenance and generation together. `[no unit]` represents an empty provider unit. Preserve unknown types. Prefer current over history for display. Require multiple advancing ticks, owner review of the original Sensors labels and a documented measurement location before promoting anything for admission. Keep Phase 1's zone and GPU safeguards independent. On loss, surface the quality, clear current values and retry discovery with bounded backoff. A session that expires requires owner action.

On SM2 `Gone`, keep the admitted worker and retry `Request::Discover` within the lease. The next catalog must have a newer generation. Rebind the descriptors and configure subscriptions again. Wait for a newer poll before showing current values. A stale or lost tick remains invalid across rediscovery and `Recover` in this worker. A frozen poll can resume within its existing generation. Preserve the gap on the first usable batch.

After a worker replacement, retain the last valid publisher time in the host within the same boot and run. Require advancing fresh polls again because a new process has no previous tick. A higher batch sequence or a new map alone cannot establish freshness. Treat a clock discontinuity as a break in comparisons. Never join unrelated clocks or use absence to diagnose a license timeout.

## Native integration

On the [verified 8.48 catalog](../../docs/evidence/hardware-t2-catalog.md), display `f0000501.0:01000000.current` only after matching the original AMD Enhanced group, temperature type, Celsius unit, Tctl/Tdie label and live generation. Discover again on every host. Show Core0 through Core7 separately. Mark the fixed 100 °C CPU Core and 22 °C CCD1 readings as unresolved. Preserve their raw values for review, keep aggressive states closed and never suppress a possible overtemperature. Do not auto-select a generic temperature or the first sorted row. Retain both the independent zone and GPU gates.

Use a persistent worker off the UI thread. Track publisher time as well as batch sequence. Repeated ticks are a single observation. Record skipped ticks even if the transport has no gap. Postpone direct NVMe and other competing engines while HWiNFO is active. See [measured costs and limits](../../docs/evidence/hardware-t2.md) before choosing a cadence.

- Build all binaries together. Supply the trusted installation directory and host boot ID to `Source::connect`. Each HWiNFO, platform and storage provider has one fixed Sentinel worker with a six-second deadline. The host binds boot-local device anchors. Use the host's normal `Runtime::advance` before manual reads or `tick` for scheduled collection, including fresh conditions and cancellation. Never accept installation paths or provider code from UI or imported data.
- Configure IDs from the current catalog through `Runtime::configure`. Cadences in seconds (minimum / default / maximum, stale) are SM2 1 / 2 / 60, 10, platform 5 / 30 / 300, 90, storage 30 / 60 / 600, 180 and Libre 10 / 30 / 300, 90. An interval beyond the freshness horizon intentionally leaves gaps. Consumers must use T0 freshness, inspect health and generation, and retain the matching catalog. One bounded snapshot per source, no internal history or polling loop. T0 manages subscriptions, retention and scheduling.
- On lost readings display quality without reusing a last value. Reconnect unavailable providers at bounded cadence. On Incompatible rediscover and reconfigure from the new generation. For an incompatible schema keep the source unavailable. Renew only after admission, disconnect before lease expiry (five minutes), use `shutdown` on exit. A manual Recover inside the minimum interval returns Exhausted.
- Libre is off by default. For an approved isolated installation only, the native host can request `Source::Libre.connect` with T0 LowLevel approval and external_sensor_clear after confirming all competing engines are absent. Provision a trusted original LibreHardwareMonitorLib 0.9.6 net472 set including its dependencies in the administrator-managed Program Files/LibreHardwareMonitor directory independently. The ordinary-user process must have permission to read the set. Do not elevate or install drivers to make a field appear. The worker accepts no input arguments and opens only CPU and battery groups. It rejects elevated sessions, known competing processes and unsupported versions. Immediately revoke clearance on external change. Process-name checks cannot detect every external service.
- For offline ATA review pass user-supplied `smartctl -jv` JSON bytes to `ata_recording` with a resolved opaque device key and original capture stamp. The result belongs in a replay-only hub. No smartctl launch, discovery scan, test or write is performed.

To roll back, disconnect the providers, close the diagnostic and omit this crate and its worker binaries. There are no settings or services to restore.

## CPU timing review

[Qualification evidence and decision](../../docs/evidence/hardware-t2.md#cpu-thermal-safety-qualification--shadow-only). The fifth executable, `hardware-shadow`, consumes Sentinel v1 responses. It has no sensor or control access. A successful exit means the diagnostic ran. No output authorizes a workload.

For a private closed T0 tape, from this directory after storage and offline coordination checks, use a binary pipe. The following example uses the existing first tape. No HWiNFO installation is required for replay.

```powershell
python -B -c "import subprocess,pathlib; f=pathlib.Path('../../captures/sm2-2049.json'); subprocess.run(['target/debug/hardware-shadow.exe','--replay'],stdin=f.open('rb'),timeout=10,check=True)"
```

Replay validates the tape and uses a private T0 hub. `delivery_us: null` means no consumer stamp was recorded. The reported review age is then the nominal batch age. Standalone JSONL watches without a full catalog cannot be passed as tapes.

**Host integration for shadow evaluation only**

1. Retain the normal T8 and Phase 1 handoff, two machine leases, fresh admission, independent stop and external engine checks. Use the existing single supervised HWiNFO leaf. Do not run concurrent First Light GPU acquisition. Send no raw data outside the private controller.
2. On Windows, launch `hardware-shadow.exe --pipe` with dedicated redirected pipes after discovery. Forward one successful `Catalog` response, then one `Batch` followed immediately by its matching `Health` response per poll. Use the leaf's unchanged newline-delimited UTF-8 `Envelope<Response>` frames. Keep the leaf's boot anchor, set the batch run to `thermal-shadow`, stamp with GetTickCount64 times 1,000 and UTC microseconds before requesting the batch. Include the CPU current ID. Never refresh between Sample and Health.
3. Drain each review under a separate parent deadline. The receiver checks time at most every 25 ms while waiting for input, subject to OS scheduling. A blocked stdout sink can stall it. Enforce an independent outer timer for writes, reads, silence, process exit and cleanup. Require increasing host clocks, matching sequence and generation, an advancing original publisher timestamp and fresh provider health. Log receipt age, delay, gaps, clock anomalies and the outer stop result. Treat missing output, any failure, loss, timeout or identity change as an immediate hold. Require fresh discovery and warmup after interruption.
4. Limit an invocation to 63 pairs within 60 s and a first catalog within 5 s. Forward the leaf's successful Stopped response to close the stream, or close both workers on error. Do not bridge process restarts. In-process hosts should retain one `thermal::Shadow` for the trusted boot/run, use `delivered` on raw responses, call `inspect` on their independent timer and `invalidate` before rebind. The diagnostic records publisher continuity only. Every other safeguard remains mandatory.
