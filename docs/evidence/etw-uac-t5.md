# Temporary ETW diagnostics in T10

2026-12-14 · [Implementation review](https://github.com/Kgray44/Astral-Forge/pull/17) · [Unelevated results](etw-access-t5.md) · [T8 handoff](../operations/qualification-t10.md)

## Operator path

The owner subsequently chose an [optional installed service](../operations/diagnostics-service.md). The instructions below describe the original one-shot UAC path when that service is absent. The current control is labeled **Windows diagnostic**.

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

### First elevated event delivery

On 2026-12-14, 462eb6c reached the real Lifecycle provider after UAC. A private observer still applied the 35% start limit during a capture. At 36.224% busy it cancelled the session. Start, provider enable and cleanup succeeded, the probe ran and the watchdog confirmed exit. No counts survived cancellation. The observer reported clean shutdown before a later external sensor process started. Exclude the cancelled window.

A new preflight at 30cbaf3 used the supervised CLI. The observer withheld permission until it had verified the outer lease, storage, power, hardware events, sensor ownership, thermal and load readings, trace inventory and the approval-specific admission signal. The read-only monitor held the low-level gate. One attended Lifecycle window on the AERO X16 delivered 259 events in 2,004,098 µs. The counts were 10 process starts, 8 process stops, 138 thread starts and 103 thread stops. The probe completed. The worker reported no lost events, lost buffers, dropped records, rotation, rejected records, clock step or capacity limit. Worker CPU was 62,500 µs and peak working set was 19,496 KiB. These are one worker's counters only.

Windows returned zero for StartTrace, process enable, OpenTrace, ProcessTrace, CloseTrace, query and stop. The watchdog confirmed exit and the session inventory cleared. The process profiling privilege began disabled and remained unchanged. The next profile, Disk, returned no report after a 38.41% pre-activation CPU reading. No stimulus ran for Disk. The observer and independent cleanup checks found no remaining T5 process, T4/T5 session or held gate. Preserve the interrupted sequence separately from the successful window. The private receipt stem is `captures/etw-uac-t5/30cbaf3-sixth`. No timing or comparative cost qualification is inferred.

### Supervised verification

Use `verify-nine --supervised` only with an attended supervisor. The controller holds its own outer lease. It writes control lines on stderr and summary JSON on stdout. The supervisor returns exactly one matching byte on piped stdin for each `T5 check N`. Index 0 covers initial admission. Index 100 plus the one-based request number covers passive settling before each subsequent confirmation. Indices 1 through 9 each require a fresh strict check **after** consent, immediately before admission. Index 255 closes the safety reader and checks cleanup before release. These barriers can only withhold permission. They cannot substitute for native confirmation, UAC, token checks or T0.

[CaptureWindow](../../probe/etw_attended.py) accepts running limits only between matching `T5 active N` and `T5 end N` signals for at most two seconds. End, expiry or malformed transitions revert to strict limits. The supervisor treats hard failures as immediate aborts. Reversible preflight conditions can wait only within the predeclared passive timeout. Never hold an elevated worker for a more favorable reading. Use `--only Disk File Network` after `--supervised` for an explicitly selected subset in original order. Duplicates, unknown profiles and reordered selections are rejected. A fresh session requires fresh coordination and consent. No automatic retries.

### Disk and Network on the AERO X16

At `1c1d290` the next admitted sequence omitted Lifecycle. Disk returned four reads and 292 writes over 2,001,778 µs. The probe completed and no loss or limit was reported. The supervisor stopped before File when `logman` returned `0x80071068`. Preserve this interrupted plan separately. The worker and an independent follow-up check both confirmed cleanup.

For the subsequent attempt, the private supervisor required the same standard token with Performance Log Users enabled, and exact case-insensitive name-set agreement between two [QueryAllTracesW](https://learn.microsoft.com/en-us/windows/win32/api/evntrace/nf-evntrace-queryalltracesw) snapshots bracketing a successful `logman query -ets`. An offline mismatch was excluded. A separate read-only comparison matched 37 names. The admitted comparison matched 36. The supervisor checked native enumeration throughout. Process and lease checks remain necessary because private loggers are outside this enumeration. A partial, malformed, ambiguous, conflicting or failed inventory stops the attempt.

| Profile | Result | Active µs | Retained in interval | Dropped locally | Rejected |
|---|---|---:|---:|---:|---:|
| File | Capacity reached | 1,013,255 | 16,384 | 168,716 | 0 |
| Network | Observed | 1,999,554 | 29 | 0 | 0 |
| Scheduling | Capacity reached | 1,020,834 | 16,370 | 44,122 | 31,608 |
| Interrupts | Cancelled before active signal | unavailable | unavailable | unavailable | unavailable |

Network delivered 9 TCP receives, 3 TCP sends, 8 UDP receives and 9 UDP sends. No ETW event or buffer losses were reported in the first three windows. File included 16,368 operation ends. Scheduling reported no decoded switches. Interrupts returned a successful start and stop but the supervisor saw a conflict before activation was confirmed. The identity of that conflict is unresolved. All four workers reported stop status zero, watchdog confirmation, restored privilege state and clear sessions. Both the final observer check and independent inventory were clean. Neither interrupted plan proves completion. The private stems are `1c1d290-seventh` and `1c1d290-eighth`.

### Aggregate diagnostics

For File and the five system profiles, the UAC worker counts decoded events in a fixed set of categories without retaining a timeline. File enables read and write only. Interrupts omits image rundown and provides no driver attribution. Regular event subscriptions and rolling captures retain their original provider sets. The CSwitch v5 decoder reads the two thread IDs only after checking the 24-byte minimum used by [Microsoft's kernel parser](https://github.com/microsoft/perfview/blob/main/src/TraceEvent/Parsers/KernelTraceEventParser.cs). This does not identify the version of the rejected events from the earlier run.

The two-second deadline and 131,072-callback limit remain. Except for the short Faults diagnostic below, a single [flush](https://learn.microsoft.com/en-us/windows/win32/api/evntrace/nf-evntrace-controltracew) after 250 ms can make buffered events available. It requires a fresh GUID check on the owned handle. A clean target stop requires at least 2,048 decoded events and the same profile-specific family test. The final report includes actual active time, stop reason, callback count, versioned header counts, decoded counts and all losses through drain. Any cap, missing family, rejected payload, loss or unverified cleanup is a non-pass. Header evidence alone gives no decoding credit. A count-only pass does not validate correlation, attribution, payload fields beyond the decoder, sustained throughput or comparative overhead.

### File diagnostic on the AERO X16

The attended `bb48e3a` File request used the aggregate path. It reported 1,644 callbacks, 1,643 in-window version 1 headers and 1,643 decoded operations (1,388 reads and 255 writes). The flush succeeded 252,577 µs after activation. The target and capacity flags were clear. No loss, rejection, rotation or clock step was reported. Start, enable, read, stop and close succeeded. The probe completed, watchdog confirmed exit, privilege state was restored and session inventory cleared.

The active interval was 2,004,547 µs. File exceeded the nominal request by 4,547 µs, Lifecycle by 4,098 µs and Disk by 1,778 µs. None establishes timing conformance. New workers limit the final sleep by remaining time and report any overrun independently of functional delivery. The next Scheduling dispatch was held at an unidentified thermal zone reading of 85.05 °C and 41.225% processor use. It returned no trace report. Preserve the interrupted `counts-ninth` receipt separately. No service was installed for these observations.

### Faults on the installed worker

The [attended policy](https://github.com/Kgray44/Astral-Forge/pull/42) permits up to 45% CPU use before activation for a single Faults request. The normal threshold remains 35%. The general running ceiling remains 55%. In the attended attempt using the corresponding private supervisor, CPU use after approval was 21.619%, within both pre-activation thresholds.

The previous worker recorded 12,058 decoded events during a 256,551 µs active window. Across setup, capture and drain it received 173,586 callbacks against a stop threshold of 131,072. The consumer reported 397 drops. Windows reported zero event and buffer losses. These counters measure different stages. The run remains incomplete. The service stopped and the independent inventory found no remaining session.

### Short Faults diagnostic

The [short window](https://github.com/Kgray44/Astral-Forge/pull/43) and the [one-time approval path](https://github.com/Kgray44/Astral-Forge/pull/44) passed hosted tests. The latter accepts only a supervised, singleton Faults verification. A failed or declined request cannot fall back to the installed service. The user personally confirms the native prompt and the Windows elevation dialog.

The original short-window change applied only to aggregate Faults. It kept the Process provider, all three [kernel memory flags](https://learn.microsoft.com/en-us/windows/win32/api/evntrace/ns-evntrace-event_trace_properties), opcode filters and required decoded `fault.*` family. A virtual allocation or paging read alone cannot pass. Ordinary Sentinel subscriptions and all other profiles keep their existing timing.

The two-second acquisition budget starts before logger setup. After opening the reader and enabling providers, the worker checks watchdog health, cancellation, reader exit, saturation and room for the entire 100 ms interval. An exhausted budget skips notification and proceeds to owned cleanup. The QPC interval opens immediately before the active notification, so notification latency consumes part of the window. Probe completion alone cannot prove that the probe overlapped collection or caused a particular fault.

The worker reserves the last 20 ms of this 100 ms window for scheduler delay, ending earlier if it reaches the existing family target. This margin of four polling steps is a conservative choice. A [sleep can return late](https://doc.rust-lang.org/std/thread/fn.sleep.html), so the margin makes no scheduling guarantee. No spinning or timer resolution change is involved. There is no 250 ms intermediate flush for this profile. A timed stop and a target stop are distinct. Normal stop flushes buffers and the existing bounded drain still runs. The raw stop threshold is 131,072 callbacks across setup, recording and drain. Buffered callbacks may continue past that threshold. Keep the actual total and every loss, including eligible events dropped after saturation. Reaching the threshold precludes a pass even when the target was met.

Read `faults.setup_us` and `faults.elapsed_us` as elapsed time to activation and to the end of the active window respectively. All three measurements including `active_us` use the same event clock. The sum of separately rounded down setup and active microseconds must equal elapsed time or fall short by one microsecond. Subtract the applicable ceiling (`faults.window_us` on the original worker or `faults.page_faults_only.window_us` on the scoped worker) from `active_us` for the signed difference in whole microseconds. `faults.overrun_us` rounds positive excess up, including a fractional microsecond. An overrun, outer expiry or zero active time precludes a short-window pass. The older `duration.overrun_us` still compares active time with the configured two seconds. `faults.stop_us` covers end through the owned stop call and `faults.drain_us` covers the subsequent reader wait. Neither extends the accepted timestamp interval.

`faults.before_begin` and `faults.after_end` classify arrivals by the published interval boundaries. `faults.other_source` and `faults.other_id` count excluded providers and opcodes across all arrivals. The excluded providers, excluded opcodes and accepted headers together cannot exceed total callbacks. The arrival breakdown overlaps these classes. A callback arriving during drain can still carry an in-window timestamp. Keep prior receipts separate. Fixture checks cannot establish volume reduction, timing on hardware, or deployment of a new worker.

## Attended Faults check on December 15, 2026

**Incomplete. Eight of the nine requested profiles have individual functional observations.** The AERO X16 operator approved the single Faults review and same-account Windows elevation for a private cached release of [6e92177e](https://github.com/Kgray44/Astral-Forge/commit/6e92177e1f8f19164c183cd359c41508787b67f9). The initial build supervisor timed out. Separate verification found 22 fresh Cargo artifacts, a successful Cargo exit and only a private Cargo usage database change. Independent readback verified the staged image. The installed service stayed stopped and unchanged.

The supervised WindowsOnce run kept the 45% CPU ceiling throughout. The strict postapproval reading was 36.105%. The probe completed. Setup took 32,842 µs, the active interval 80,324 µs and elapsed time through its end 113,167 µs. Stop took 31,029 µs and drain took 9,205 µs. Both overrun counters were zero. These durations describe one functional attempt.

| Callback accounting | Count |
| --- | ---: |
| All arrivals, including stop and drain | 186,627 |
| Provider outside the profile | 6 |
| Matching provider but excluded ID or opcode | 164,121 |
| Selected by provider and ID or opcode | 22,500 |
| ↳ In-window headers, all decoded | 11,281 |
| ↳ Recorder drops before timestamp checks | 2,288 |
| ↳ Outside the interval, by subtraction | 8,931 |

Every callback arrived after the reader saw the end marker. An event's timestamp can still fall inside the interval. The target was met after the interval closed, too late for an early stop. The arrival counter cannot distinguish callbacks during the stop call from those in the subsequent reader drain. The recorder decoded 10,109 `fault.*` events. The raw count exceeded 131,072 by 55,555, and the recorder also dropped selected callbacks. Either condition independently precludes a pass. ETW reported zero lost events and buffers. Rejections, rotations and clock steps were zero.

The worker restored the originally disabled privilege. Open, processing, owned stop and close returned success. The watchdog, session cleanup, sensor closure and final acknowledgment were confirmed. The supervisor's final inventory matched 37 sessions. The controller and supervisor exited 1. A separate shell inventory failed and remains excluded. T8's subsequent independent check succeeded with no conflicting session, remaining worker or held gate. The installed service was stopped with PID and both exit codes zero. Raw receipts remain private.

## Attributing excluded headers in subsequent receipts

The earlier receipt groups 87.94% of all callbacks under `faults.other_id`. It cannot identify their individual types. The new worker counts four disjoint subsets of that field, including zeros, across setup, capture and drain.

| Diagnostic suffix under `faults.filtered.` | Header match after exclusion |
| --- | --- |
| `process` | Process provider, excluded manifest ID |
| `page_128_v2` | Classic PageFault GUID, opcode 128, version 2 |
| `page_129_v2` | Classic PageFault GUID, opcode 129, version 2 |
| `page_other` | All remaining excluded PageFault opcodes or versions |

A [published Windows 11 kernel MOF extract](https://gist.github.com/jdu2600/a2b03e4e9cf19282a41ad766388c9856) associates the two numeric matches with virtual allocation rundown. Their meaning on the target still needs corroboration. Microsoft documents [virtual allocation and free events 98 and 99](https://learn.microsoft.com/en-us/windows/win32/etw/pagefault-virtualalloc). The attribution worker and ordinary timeline retain both. The Faults delivery check requires at least one decoded `fault.*` event and does not require either allocation opcode to appear. The [system provider controls](https://learn.microsoft.com/en-us/windows/win32/etw/system-providers) and [classic provider enablement rules](https://learn.microsoft.com/en-us/windows/win32/api/evntrace/nf-evntrace-enabletraceex2) reviewed here do not establish a way to suppress only the suspected rundown while retaining the full profile. Acquisition stayed unchanged for the attribution run.

The four values must sum to `faults.other_id` in 64-bit arithmetic. Current workers and their same-image controllers require the entire set. Historical receipts and older installed workers can lack the whole extension. Partial or unknown breakdowns fail validation. Excluded callbacks still consume the raw budget and never count toward selected headers, decoded events or target delivery. No excluded payload is read. Synthetic tests cover these distinctions and the existing transport limits. The first hardware observation follows.

## Attended Faults attribution on December 16, 2026

**Incomplete. Eight of nine profiles have functional observations.** One supervised WindowsOnce run on the AERO X16 used the [attribution worker at d93ed4af](https://github.com/Kgray44/Astral-Forge/commit/d93ed4afc756e903cfc3be0f906e203d6f84af70) with the full memory flags and Process. The owner personally confirmed the application review and Windows elevation. The 45% CPU limit applied throughout. The strict postapproval sample reported 21.464% CPU busy and 14,972 MiB of available physical memory. The probe completed. No retry or service fallback occurred.

The verified cached x64 release followed two excluded wrapper results. One exceeded the build deadline and the other expected one verbose package line per artifact. Independent readback confirmed 15 locked packages and 22 fresh Cargo artifact units, the unchanged image and closed job. The private T5 verification record holds the build, attempt 17 and supervisor receipts with their hashes.

| Measurement | Result |
| --- | ---: |
| Whole attempt | 5,824 ms |
| Setup / active / elapsed through end | 25,659 / 80,471 / 106,131 µs |
| Stop / subsequent drain | 26,244 / 7,142 µs |
| Active and outer overruns | 0 |
| Raw callbacks / excess above 131,072 | 177,987 / 46,915 |
| Foreign source / excluded ID or opcode | 6 / 173,166 |
| Excluded Process / PageFault v2 opcode 128 / v2 opcode 129 / other PageFault | 0 / 86,514 / 86,651 / 1 |
| Selected / decoded in window / recorder drops / outside window by subtraction | 4,815 / 1,046 / 2,018 / 1,751 |

All callbacks arrived after the active interval closed. The arrival counter spans the stop call and later drain. It cannot identify the generation time or split those phases. The two numeric PageFault matches account for 97.29% of raw callbacks. Their payloads were never decoded and their meaning on this host remains unconfirmed.

All 1,046 selected in-window headers decoded. The 857 faults comprised 813 demand-zero, 40 transition, three guard and one hard fault. The other events were 166 virtual allocations, seven frees and 16 thread starts. Neither the target nor early stop was recorded. Windows reported zero ETW losses. No rejections, rotations or clock steps were reported. The recorder dropped selected callbacks before timestamp screening. Either the raw limit or the drops independently rules out a pass.

Start, query, enable, open, stop, processing and close succeeded. The worker restored the previously disabled privilege. The watchdog, sensor shutdown, final acknowledgment and lease release were confirmed. The controller returned `Incomplete` and exited 1. After recording cleanup the supervisor reported `InterruptedError` for incomplete verification and exited 1. Final session inventories matched at 36 sessions. A separate shell inventory failed and is excluded. T8 independently confirmed a successful inventory with no conflicts, no outstanding workers or leases and the unchanged service stopped with PID and both exit codes zero.

## Page fault diagnostic scope

The [first attended result](#attended-page-fault-check-on-december-16-2026) follows the design below. The aggregate Faults diagnostic requests both page faults and hard faults with Process context. It omits the [virtual allocation flag](https://learn.microsoft.com/en-us/windows/win32/etw/system-providers) and excludes allocation and free opcodes 98 and 99 at the consumer. Any such callback that still arrives consumes the raw budget and enters the excluded PageFault remainder. The worker retains paging reads (32), page faults (10–15) and Process events (1–4). At least one decoded `fault.*` event is required. Neither a paging read alone nor process activity suffices. The effect of removing the flag on callback volume has not been isolated.

The native review describes the narrower scope before approval. The current worker records the requested ceiling as `faults.page_faults_only.window_us = 100000`, replacing `faults.window_us` within the 64-key limit. Actual duration, both overrun counters, 2 s setup-inclusive budget, 131,072 raw threshold, loss checks, cancellation and cleanup still apply. The scope key records intent even on denial. A clean report must reconcile each accepted versioned header with a decoded family and include all four exclusion counters. Mixed, unknown or partial scopes fail. A current same-image worker cannot omit its scope and fall back to a legacy interpretation.

An older installed service can still use the previous broader flags and review text. It cannot supply the new scope. Historical short receipts with the old ceiling and earlier unlabelled receipts retain their own interpretation. Do not substitute them for a current scoped check. No service update is part of this change.

An `Observed` result here would establish fault-family delivery only. The [full-profile gate](ignite-the-core.md) still requires a clean admitted run with virtual allocation and free enabled inside the existing limits. Ordinary Sentinel subscriptions retain all three memory flags, allocation and free decoding, and their original duration and timeline. The comparison below does not establish overhead or integrated qualification.

## Attended page fault check on December 16, 2026

**The worker observed 190 page faults. The complete run failed its final inventory check.** Keep the profile count at eight of nine. The AERO X16 stayed on AC. The owner reviewed the single Faults request and the Windows prompt. The [03cf8c35 worker](https://github.com/Kgray44/Astral-Forge/commit/03cf8c35021845b5dc6482023639fc36479b93e5) used temporary approval. The installed service remained stopped.

### What the worker measured

The request set `faults.page_faults_only.window_us` to 100,000. It excluded virtual allocation and free events. The active interval began after 536 µs of setup. It lasted 80,306 µs, ending at 80,842 µs inside the two-second outer limit. Stop took 1,102 µs. The controller reported a 4,117 ms attempt including work outside capture.

| Count or check | Result |
|---|---|
| Raw callbacks | 244 of 131,072. All arrived after the active interval ended. |
| Outside the selected set | Six other sources, zero excluded IDs or opcodes. All four exclusion counters were zero. |
| Selected events | 238, including 190 timestamped inside the interval and 48 outside by subtraction. |
| Decoded page faults | 188 demand-zero, one hard fault and one transition. All 190 headers matched. |
| Loss and timing | Zero Windows losses, recorder drops, rejections, rotations, clock steps and overruns. The early target was not met. |

Arrival time is distinct from the event timestamp. No timeline was retained. Comparing 244 callbacks here with 177,987 in the earlier full attempt cannot isolate the effect of the flag change.

### How the run closed

Five consecutive admission samples passed. The highest of 17 CPU observations was 32.122%. The fresh postapproval sample was 24.118%. The functional probe completed. The controller and supervisor both exited 0. The worker report and supervisor status together confirm privilege restoration, trace closure, watchdog confirmation, sensor shutdown, final acknowledgment and lease release. Both inventories reported 36 sessions and the supervisor’s parity check passed.

The additional shell `logman query -ets` returned `0x80071068` ([Windows error 4200](https://learn.microsoft.com/en-us/windows/win32/debug/system-error-codes--4000-5999-)). The nonzero exit invalidated the six-line result. The code does not identify a particular session or cause. The wrapper exited 1, which excludes the run. A subsequent independent check obtained a complete inventory with no conflicts, verified the three private records and found no remaining worker, controller job or held lease. The service was stopped with PID and both exit codes zero. This later check establishes cleanup only.

### Which executable was used

The [Windows job](https://github.com/Kgray44/Astral-Forge/actions/runs/49817989666/job/153492353755) passed 53 library and three CLI tests. One opt-in logger test was skipped. On the laptop, Cargo exited 0 but the build job still contained a verified Microsoft `vctip.exe` helper at the 225-second limit. The supervisor stopped the owned job and verified zero active processes. That build attempt remains excluded.

A separate frozen verification reused the saved outputs. All 22 artifacts across 15 packages were current. The only changes across 1,044 paths were 27 registry usage timestamps. All 215 target files were identical. Cargo and the waiting process exited 0 and the job drained naturally. Independent review confirmed the separate executable copy and its hashes. This establishes cached verification only. The offline rehearsal accepted two timing cases and rejected 91 invalid receipts before the attended check. Private records remain local.

For this worker, an independent reviewer matched 15 private notice files (15,714 bytes) against all 13 locked registry archives and their extracted sources. The set includes the MIT texts, the Unicode license for unicode-ident and the COPYING file for memchr. Local crates, compiler, SDK, runtime and the desktop package require separate review. No distribution approval follows from this check.

## Opt-in full Faults verification

This is a separate supervised WindowsOnce request for the original Faults event set. Use only after independent admission for one attended run. The CLI accepts exactly `verify-nine --supervised --windows-once --full-faults --only Faults` for this scope. Omitting `--full-faults` keeps the page-fault-only diagnostic. Neither the desktop nor the enrolled service selects the new scope. The native review discloses allocation and free before personal Windows approval. The controller holds its lease and sends a distinct fixed request only after the postapproval check and T0 admission. The service rejects this request.

### How the worker bounds the interval

The worker starts its own real-time system logger with the page-fault and hard-fault bits plus `NO_SYSCONFIG`. It opens one QPC reader, enables the original Process context and checks the baseline. It uses [ControlTraceW UPDATE](https://learn.microsoft.com/en-us/windows/win32/api/evntrace/nf-evntrace-controltracew) on the same owned handle with the complete mask, adding [virtual allocation](https://learn.microsoft.com/en-us/windows/win32/etw/system-providers). The worker checks the effective flags, identity, system and real-time mode, buffer bound and loss before opening the timestamp interval and sending the active notification. The original activation checks still require a live watchdog, available reader, uncancelled request, capacity and enough remaining setup budget for the entire 100 ms ceiling.

The worker rechecks the full configuration during active waits and immediately after closing the QPC interval. A healthy close restores the baseline on the owned handle and verifies the result. The worker issues no configuration change inside the interval. Readbacks are discrete observations and cannot establish continuous exclusion of external activity between samples. Control errors and mismatches veto success. No replacement trace, name-based update, service fallback or retry is permitted. Any failure still goes through owned cleanup.

- The 2 s setup-inclusive limit, 100 ms active ceiling, 20 ms scheduling reserve and existing target of 2,048 decoded events with required family delivery remain. Setup includes the entry update. Stop time includes the closing check, exit update and stop. The reader drains for at most 2 s after stop before closure. No early flush applies.
- Every callback counts toward 131,072, including delayed events and all callbacks during updates, stop and drain. Hitting that limit excludes the result. Timestamp eligibility remains separate from callback arrival. The four exclusion buckets remain disjoint. The two large numeric header groups from the preceding full run might recur on either update. Windows does not promise to suppress them.
- The consumer retains Process provider event IDs 1–4, page-fault opcodes 10–15, paging reads 32 and [allocation and free 98 and 99](https://learn.microsoft.com/en-us/windows/win32/etw/pagefault-virtualalloc). The latter two accept versions 2 and 3. A successful report needs at least one decoded `fault.*` event. Allocation and free remain eligible throughout, and a quiet interval can have zero of either.

### Receipt and acceptance

The only full scope key is `faults.full_v1.window_us = 100000`. A separate fixed `full_faults_v1` object contains the baseline, entry status, effective mask on both sides of the interval, exit status and restored mask. A failed closing transition also records the bounded error category in `leave_fault`. Any such error prevents a pass. The required sequence for success is `0x10003000, 0, 0x10007000, 0x10007000, 0, 0x10003000`. Missing or mixed scopes, absent checks, unexpected versions, unknown families, inconsistent counts, loss, overrun, incomplete cleanup or a failed outer inventory prevent qualification. The transport limits remain 24 distinct headers, 64 diagnostic keys and 8,192 bytes. Session discovery uses [query-only slots](https://learn.microsoft.com/en-us/windows/win32/api/evntrace/nf-evntrace-queryalltracesw) and checks visible nonprivate sessions only.

This change supplies source and fixtures. No new physical result or ninth qualification is claimed. The earlier full and reduced attempts above retain their recorded dispositions.

### Windows inventory and full worker checks on December 16

[The inventory helper](../operations/etw-inventory.md) reads Windows session records directly. Two separate processes ran the pinned [Python helper](https://github.com/Kgray44/Astral-Forge/blob/a2fb007288cbafcd8036d19207c0069f2126471e/probe/etw_inventory.py) from standard input on the AERO X16 under the unelevated console account with Performance Log Users membership. All four snapshots matched on 36 visible sessions, with no conflict. Both processes returned zero within the 1.7 s limit. This was a passive check. It exercised neither a trace nor an approval.

The [hosted Windows check](https://github.com/Kgray44/Astral-Forge/actions/runs/49838832382/job/153566609858) exercised the isolated file-based caller. The [next run on main](https://github.com/Kgray44/Astral-Forge/actions/runs/49843150319/job/153581887237) passed the same inventory test, then failed in a separate WebView2 profile check. The title returned more fields than the reader expected. The original Windows inventory error and this title error have different failure sites. The earlier `logman` exit remains unexplained.

The [combined worker and inventory](https://github.com/Kgray44/Astral-Forge/commit/64603ae1c68a746dd2ca6a8e3bbeb853371285ad) passed all three GitHub jobs before and after merge. The Windows worker tests passed 60 library and four CLI cases, with the real opt-in logger case skipped. Linux passed 34. The [post-merge desktop job](https://github.com/Kgray44/Astral-Forge/actions/runs/49847306637/job/153596691727) passed the inventory pair and completed the public WebView2 journey.

The first offline worker build on the laptop stopped after the monitor's `WTSEnumerateProcessesW` call returned false. This enumerates processes separately from tracing sessions. The monitor did not retain the Windows error code. The owned job was forcibly closed and reached zero active processes. The build has no acceptance credit. No trace or approval prompt occurred.

### Earlier functional observations on the AERO X16

Each row comes from an individual completed probe. These observations span different builds and approval routes. They do not form a clean nine-profile batch or establish timing accuracy.

| Profile | Delivered events | Active time (µs) | Source |
|---|---:|---:|---|
| Lifecycle | 259 | 2,004,098 | [Supervised worker](#first-elevated-event-delivery) |
| Disk | 296 | 2,001,778 | [Disk reads and writes](#disk-and-network-on-the-aero-x16) |
| Network | 29 | 1,999,554 | [TCP and UDP](#disk-and-network-on-the-aero-x16) |
| File | 1,643 | 2,004,547 | [File aggregate](#file-diagnostic-on-the-aero-x16) |
| Scheduling | 22,167 | 257,629 | December 15 service report |
| Interrupts | 3,145 | 1,997,621 | December 15 service report |
| FrameContext | 30,955 | 259,825 | December 15 service report |
| DiskRequests | 221 | 1,997,595 | December 15 service report |

The last four reports showed 22,225, 4,154, 31,323 and 231 raw callbacks respectively. Each reported a completed probe, matched headers and decoded totals, no loss, and successful cleanup. Scheduling and FrameContext stopped at the delivery target. Faults in that batch had 1,004 drops and the controller disconnected after reporting. The batch remains excluded. The early Lifecycle, Disk and File intervals exceeded two seconds as recorded above.
