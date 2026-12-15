# Temporary ETW diagnostics in T10

2026-12-14 · [Implementation review](https://github.com/Kgray44/Astral-Forge/pull/17) · [Unelevated results](etw-access-t5.md) · [T8 handoff](../operations/qualification-t10.md)

## Operator path

Leave the desktop at normal integrity. In Observation select a policy that offers ETW, such as Deep Trace. Choose one profile under **Temporary administrator diagnostic**, then **Review and run**. Review the named two-second request, select **Continue to Windows** and review the Windows prompt for the same application. The [application dialog](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-dialogboxindirectparamw) defaults to Cancel and closes on stop or after 90 seconds. Cancel either prompt to end the request. Stop diagnostic cancels a running capture. Dismiss any pending Windows dialog yourself. The desktop never sends input to a consent dialog or retries a refusal.

Discovery, background sampling, the ordinary capture command and passive qualification never request elevation. This separate action requires explicit owner authorization and an exclusive testing window. Keep T4, PresentMon, other sensor engines, benchmarks and builds out of the window. Record any contaminated runs and refusals separately.

## Boundary

* The controller holds the machine lease. The live host rechecks policy, generation and T0 budget after consent. The CLI admits each request under one outer lease. Workers cannot create a substitute gate or supply an override flag.
* A native confirmation precedes [ShellExecuteExW](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shellexecuteexw) with `runas`. [Windows manages consent](https://learn.microsoft.com/en-us/windows/security/application-security/application-control/user-account-control/how-it-works). A fresh same-image process enters the worker before desktop initialization. The local pipe checks the launched PID at the controller and the controller image, account and interactive session at the worker. A different administrator account is refused. This development build does not attest a signed installation.
* One request accepts one of nine profiles. Duration, buffers and filters are fixed. The caller cannot supply commands, paths or provider masks. IPC carries control signals, categorical faults, counters and diagnostics. No addresses, file names, packet data, SIDs or pipe identifiers belong in receipts.
* For a system logger only, the worker may temporarily enable an already assigned `SeSystemProfilePrivilege`. It checks [AdjustTokenPrivileges](https://learn.microsoft.com/en-us/windows/win32/api/securitybaseapi/nf-securitybaseapi-adjusttokenprivileges) and its last error, restores the previous state and exits. Missing rights fail closed. No policy, ACL, service, scheduled task, group or user-right assignment changes. The private recovery helper still needs the original handle and matching session GUID.
* Loss of the controlling process or pipe, a stop signal or deadline cancels the worker. The controller checks worker exit and T4/T5 session state. A failed cleanup blocks further verification. Never stop an unrelated or unproven session.

## Local verification procedure

From a guarded release build of [astral-etw](../../crates/etw/README.md), `elevated Lifecycle` requests observation alone. The Windows-only `verify Lifecycle` adds a functional probe. `verify-nine` repeats the latter under one lease in the order Lifecycle, Disk, File, Network, Scheduling, Interrupts, Faults, FrameContext and DiskRequests. Every window requires fresh confirmation. Cancellation or transport failure ends the sequence. Ctrl+C requests stop. Keep the console visible.

Run only from a standard interactive process after T8 clearance, fresh storage and contention checks and explicit authorization. Allow 192 MiB on C and zero on D for a cached run, separate from any compilation. The controller checks AC and both storage reserves before each test. The unelevated probe starts only after activation. It uses one short child, a 64 KiB temporary file opened exclusively with delete-on-close, two connected IPv4 loopback sockets with a two-byte datagram, four short thread waits or 1 MiB of page touches as appropriate. No deliberate interrupt load. The desktop omits these probes.

Capture summary JSON lines locally under ignored `captures/etw-uac-t5`. Distinguish effective privilege, start, provider enable, event counts, actual active time, loss, stop, watchdog confirmation, restoration, final session check and worker exit. `Observed` means the requested event families arrived without reported loss or saturation. It does not establish duration accuracy, causality, exhaustive decoding, attribution or comparable overhead. Report shortened windows separately. Worker CPU and peak working set are process-local. Paired overhead and integrated physical acceptance belong to separate T8 windows.

## Evidence

The first attended attempt at `b45d310` ended with exit 1 before a report was returned. The owner saw only the application confirmation. The original empty output and a separate status record are retained locally. No T5 process, T4/T5 session or qualification mutex remained on recheck. There is no evidence of a Windows consent decision or successful capture in that attempt. Later builds include a redacted failure stage for attempts that return no trace report.

At `06989e4` the offline MSVC build passed formatting, strict Clippy and 25 tests with one live test excluded. [Hosted Windows desktop](https://github.com/Kgray44/Astral-Forge/actions/runs/49394627158) exercised the profile selector and smoke-build refusal. [Hosted replay](https://github.com/Kgray44/Astral-Forge/actions/runs/49394627161) ran on Windows and Linux. These tests do not exercise UAC.

The second independent preflight passed First Light with the unidentified zone at 78.05 °C and GPU at 58 °C. The monitor requested cancellation for contention about 18 seconds after launch, before activation. The old application confirmation stayed open until the exact waiting controller was stopped at about 96 seconds. That interval is consent wait and cleanup, with zero measured capture time. The supervisor and independent post-check saw no remaining controller, global gate or T4/T5 session. No Windows consent decision, privilege adjustment or provider result was recorded. The subsequent change adds a cancellable application dialog and elapsed attempt time separately from active trace time. All nine elevated event families still require attended evidence.

### Attended startup and worker checks

The 7f44da8 controller passed local formatting, strict Clippy and 26 Windows tests with one live logger case excluded. Separate preflights detected a competing PresentMon session and a thermal hold. Neither started a worker. The operator closed the competing application and the session cleared.

On a fresh T8 handoff, the passive check admitted the run with the unidentified zone at 82.05 °C, GPU at 60 °C and host CPU at 22.54%. The operator confirmed personal UAC approval under their normal Windows account. Lifecycle returned `Disconnected` at `worker_identity` after 4,142 ms, worker exit 1. There was no dispatch, stimulus or trace report. The supervisor's final inventory failed. Two independent complete follow-up checks found zero T5 processes, qualifying sessions or held gates. T8 independently confirmed release. This is evidence of the consent path only.

The revised worker checks both session IDs and the elevation flag using separate DWORD results. It follows Microsoft's [TOKEN_ELEVATION semantics](https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-token_elevation) and still requires an elevated worker, matching image, interactive session and account. Only after verifying the controller and opening the existing gate does the worker signal readiness. The controller independently matches the launched PID before accepting that signal. Categorical exit codes distinguish the worker-side startup stages without sending paths, account IDs or credentials. The original exit 1 does not identify which check failed.
