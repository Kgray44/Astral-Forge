# Safety, privacy and recovery

## Authority boundary
Default to observation. Only a narrow native broker may apply allowlisted, supported configuration changes. UI, AI, imported recipes and arbitrary scripts have no direct privileged authority. Validate parameters, capability, active power/environment state, current configuration, authorization and rollback before each change. Do not expose arbitrary command execution through IPC.

| Class | Policy |
|---|---|
| Read-only counters and inventory | Normal collection |
| Supported reversible OS settings | Explicitly enrolled policy, measured and journaled |
| OEM-supported power/fan controls | Capability verification, vendor constraints, owner approval before enrollment |
| Voltage/clock tuning | Separate owner-authorized supervised experiment; never automatic exploration |
| Firmware, BIOS flashing, undocumented EC writes, protection bypass | Prohibited |
| Disabling security, anti-cheat, Windows safeguards | Prohibited |

Never assume a temperature below a generic threshold implies safe operation. Respect OEM limits, power adapter ratings, battery constraints, VRM and sensor uncertainty. External cooling does not authorize exceeding rated limits. Unknown/stale thermal readings or removal of cooling/power invalidate aggressive operating states. No automatic irreversible changes.

## Stress testing
Explicit start, visible stop, bounded duration, ramp, maximum resource and disk-write budgets, validated safety thresholds, watchdog independent of test worker, cancel on user return when appropriate. No uncontrolled combined maximum-power stress. Avoid tests on battery unless designed and explicitly authorized. No foreground takeover or interference with active work. Use disposable task-owned files and processes. Never test storage against raw disks or overwrite personal files. Stop on hardware errors, sensor loss, unstable power, sustained unsafe temperatures or system instability. Record incomplete runs as incomplete.

## Transactional control
Snapshot exact relevant settings; persist intent and rollback before apply; verify readback and post-change health; commit or restore; reconcile after restart, sleep/resume and crash. Manual override and emergency restore have priority. On broker failure revert through supported mechanisms where possible, report any restoration failure; do not claim guaranteed restoration. Use bounded leases and prevent two controllers from fighting OEM tools. Preserve factory profiles.

## Privacy
Local collection by default. No keystrokes, screen contents, clipboard, document contents, URLs, chat prompts, credentials or arbitrary window-title capture. Use coarse input-idle timing and application family metadata. Redact paths, hostnames, network identifiers and command-line secrets in exports. Do not inject into games or bypass anti-cheat. Use supported external telemetry only.

API integration disabled until explicitly enabled with spending and transmission policy. Preview export categories and provide deletion/retention controls. Store keys in OS credential storage, never frontend code or Git. No automatic upload of raw traces. Treat model outputs and imported recipes as untrusted data. No secrets or licensed vendor source in public artifacts.

## Acceptance
Test invalid actions, permission denial, stale sensors, thermal abort, disconnected cooler, battery transitions, user override, controller crashes, interrupted writes, full disk, API failure and restoration. Real hardware proofs must distinguish observed behavior from simulated tests.
