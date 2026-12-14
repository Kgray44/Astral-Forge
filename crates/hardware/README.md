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

## Native integration

- Build all four binaries together. Supply the trusted installation directory and host boot ID to `Source::connect`. Each HWiNFO, platform and storage provider has one fixed Sentinel worker with a six-second deadline. The host binds boot-local device anchors. Use the host's normal `Runtime::advance` before manual reads or `tick` for scheduled collection, including fresh conditions and cancellation. Never accept installation paths or provider code from UI or imported data.
- Configure IDs from the current catalog through `Runtime::configure`. Cadences in seconds (minimum / default / maximum, stale) are SM2 1 / 2 / 60, 10, platform 5 / 30 / 300, 90, storage 30 / 60 / 600, 180 and Libre 10 / 30 / 300, 90. An interval beyond the freshness horizon intentionally leaves gaps. Consumers must use T0 freshness, inspect health and generation, and retain the matching catalog. One bounded snapshot per source, no internal history or polling loop. T0 manages subscriptions, retention and scheduling.
- On lost readings display quality without reusing a last value. Reconnect unavailable providers at bounded cadence. On Incompatible rediscover and reconfigure from the new generation. For an incompatible schema keep the source unavailable. Renew only after admission, disconnect before lease expiry (five minutes), use `shutdown` on exit. A manual Recover inside the minimum interval returns Exhausted.
- Libre is off by default. For an approved isolated installation only, the native host can request `Source::Libre.connect` with T0 LowLevel approval and external_sensor_clear after confirming all competing engines are absent. Provision a trusted original LibreHardwareMonitorLib 0.9.6 net472 set including its dependencies in the administrator-managed Program Files/LibreHardwareMonitor directory independently. The ordinary-user process must have permission to read the set. Do not elevate or install drivers to make a field appear. The worker accepts no input arguments and opens only CPU and battery groups. It rejects elevated sessions, known competing processes and unsupported versions. Immediately revoke clearance on external change. Process-name checks cannot detect every external service.
- For offline ATA review pass user-supplied `smartctl -jv` JSON bytes to `ata_recording` with a resolved opaque device key and original capture stamp. The result belongs in a replay-only hub. No smartctl launch, discovery scan, test or write is performed.

To roll back, disconnect the providers, close the diagnostic and omit this crate and its worker binaries. There are no settings or services to restore.
