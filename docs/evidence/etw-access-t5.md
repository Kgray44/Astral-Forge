# T5 addendum · Least-privilege trace capabilities

2026-12-14 · [T5 operator guide](../../crates/etw/README.md) · [Original laptop trials](etw-t5.md) · [Implementation review](https://github.com/Kgray44/Astral-Forge/pull/14)

## Original decision for the unelevated T10 path

This matrix records the original token. See [temporary diagnostics](etw-uac-t5.md) for the subsequent owner-authorized, separate UAC action.

Offer **MemoryInfo** and **Memory** on demand under the existing laptop token. Leave the nine denied profiles unavailable for that token. Keep discovery, offline replay and operation-specific explanations available. Do not retry automatically, change policy or start a privileged process. Reassess after an independently authorized change of security context. Inventory, a role flag or a readable descriptor alone cannot qualify a profile.

### Capability and permission matrix

Each row refers to the exact [profile and filters](../../crates/etw/src/lib.rs). “Standard” means an ordinary interactive user without additional tracing rights, under Windows defaults. This column is a documented expectation. The laptop column is observed, with Performance Log Users (PLU) enabled and no elevation. Every separate diagnostic below would require explicit owner approval and the indicated rights. Its feasibility remains **unverified** on the laptop.

| Profile | Max ms | Standard | Existing PLU token | Restriction or evidence | Separately authorized diagnostic |
| --- | ---: | --- | --- | --- | --- |
| MemoryInfo | 15000 | No cross-process control | Usable | Kernel-Memory event 1 observed | Unnecessary |
| Memory | 5000 | No cross-process control | Usable | Kernel-Memory information and contiguous allocation/free observed | Unnecessary |
| Lifecycle | 15000 | No cross-process control | Denied | `EnableTraceEx2` on Kernel-Process | Requires Process enable |
| Disk | 5000 | No cross-process control | Denied | `EnableTraceEx2` on Kernel-Disk | Requires Disk enable |
| File | 2000 | No cross-process control | Denied | `EnableTraceEx2` on Kernel-File | Requires File enable |
| Network | 5000 | No cross-process control | Denied | `EnableTraceEx2` on Kernel-Network | Requires Network enable |
| Scheduling | 2000 | No system profiling | Denied at start | System logger, context switches and dispatcher | System profiling plus Process enable |
| Interrupts | 2000 | No system profiling | Denied at start | System logger, interrupt, DPC and image load | System profiling |
| Faults | 2000 | No system profiling | Denied at start | System logger, page faults, hard faults and virtual allocation | System profiling plus Process enable |
| FrameContext | 2000 | No system profiling | Denied at start | System logger, scheduler, DiskIo, interrupts and DPCs | System profiling plus Process enable, exclusive of T4 |
| DiskRequests | 2000 | No system profiling | Denied at start | System logger, DiskIo initiation and completion | System profiling plus Process enable |

A denied start precedes any manifest enable. The four additional Process requirements follow from the configuration. They were never reached in the denied system sessions. “Usable” covers only recorded event families. Swap, complete allocation coverage, live accuracy of the nine denied profiles, elevated capture and simultaneous frame acquisition remain unverified. Live ETW is unsupported off Windows. T0 Tape replay has no ETW permission requirement.

## How to read a denial

1. **Session control.** All profiles create an independent cross-process real-time session with a fresh GUID. `TRACELOG_CREATE_REALTIME` (`0x20`) covers creation, `WMIGUID_QUERY` (`0x01`) covers queries including T5's ownership check and `TRACELOG_ACCESS_REALTIME` (`0x400`) covers the consumer. Windows authorizes PLU, elevated administrators and specific service accounts by default for ordinary cross-process tracing. A restricted user could have delegated rights already. [Session control](https://learn.microsoft.com/en-us/windows/win32/etw/controlling-event-tracing-sessions) and [ETW permissions by object](https://learn.microsoft.com/en-us/windows/win32/api/evntcons/nf-evntcons-eventaccesscontrol) describe the distinction. An ordinary user can use a [private logger](https://learn.microsoft.com/en-us/windows/win32/etw/configuring-and-starting-a-private-logger-session) with eligible in-process user-mode providers. None of these 11 profiles can obtain system-wide kernel events that way.
2. **Provider enable.** The manifest profiles first passed session creation, handle and GUID verification and `OpenTraceW`. Windows then denied [EnableTraceEx2](https://learn.microsoft.com/en-us/windows/win32/api/evntrace/nf-evntrace-enabletraceex2). The applicable right is `TRACELOG_GUID_ENABLE` (`0x80`) on the **individual provider control GUID** below. PLU membership does not prove this right for every provider. The failure occurs before decoding, identity resolution or ring filtering. Memory and MemoryInfo share one working control GUID.
3. **System session.** Five profiles request `EVENT_TRACE_REAL_TIME_MODE | EVENT_TRACE_SYSTEM_LOGGER_MODE` with classic enable flags in [StartTraceW](https://learn.microsoft.com/en-us/windows/win32/api/evntrace/nf-evntrace-starttracew). They use a private-to-T5 name and a random GUID, distinct from the reserved NT Kernel Logger. Microsoft [documents delegated system profiling](https://learn.microsoft.com/en-us/windows/win32/etw/configuring-and-starting-a-systemtraceprovider-session) as requiring the [system profiling privilege](https://learn.microsoft.com/en-us/windows/win32/secauthz/privilege-constants) (`SeSystemProfilePrivilege`), session GUID rights and system trace provider GUID rights. The laptop token lacks that privilege. Granting rights on a fixed GUID would not describe every fresh nonce. Classic Thread, DiskIo, Image, PageFault and PerfInfo payload GUIDs are not separate enable requests. Microsoft marks `TRACELOG_ACCESS_KERNEL_LOGGER` unused. A single-process profiling privilege cannot satisfy system-wide profiling.
4. **Evidence boundary.** [EventAccessQuery](https://learn.microsoft.com/en-us/windows/win32/api/evntcons/nf-evntcons-eventaccessquery) can return the default descriptor. [AccessCheck](https://learn.microsoft.com/en-us/windows/win32/api/securitybaseapi/nf-securitybaseapi-accesscheck) on the returned descriptor estimates a specific bit for the effective token. It cannot determine slot availability, delivery, policy checks outside that descriptor or the order of internal checks. A failed query means unknown. The documented failing operation and required permission can be identified even when the exact local access control entry is unreadable.

| Control | GUID |
| --- | --- |
| Microsoft-Windows-Kernel-Process | `22fb2cd6-0e7b-422b-a0c7-2fad1fd0e716` |
| Microsoft-Windows-Kernel-Disk | `c7bde69a-e1e0-4177-b6ef-283ad1525271` |
| Microsoft-Windows-Kernel-File | `edd08927-9cc4-4e65-b970-c2560fb5c289` |
| Microsoft-Windows-Kernel-Network | `7dd42a49-5329-4832-8dfd-43d979153a88` |
| Microsoft-Windows-Kernel-Memory | `d1d93ef7-e1f2-4f45-9943-03d245fe6c00` |
| SystemTraceControlGuid | `9e814aad-3204-11d2-9a82-006008a86939` |

## Laptop evidence

The [T5 trials at a6d1878](etw-t5.md) on the AERO X16, Windows x64 build 26300, included the four manifest denials, five system startup denials, successful memory deliveries, cancellation, collision, controller loss and restart. The original adapter collapsed Win32 5 and 1314 into `Denied`. Do not infer a numeric Win32 result from that enum.

The addendum queried only `Microsoft-Windows-Kernel-EventTracing/Admin` entries matching the exact T5 name. Event 2 is a **failed start** according to the installed publisher. These are the complete matching groups in the 100-entry read on December 14, UTC. The five events in the final access sweep resolve the earlier combined start-or-query diagnostic to session start. The log has no profile column. Profile attribution comes from the T5 sweep. Treat the recorded mode as an opaque log field, distinct from the caller's requested flag mask.

| Event 2 time | Count | Logged mode | [NTSTATUS](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-erref/596a1078-e883-4972-9bbc-49e60bebca55) |
| --- | ---: | --- | --- |
| 19:19:19 and 19:19:36 | 2 | `0x00400100` | `0xC0000022` access denied |
| 19:41:56 through 19:41:59 | 5 | `0x00400100` | `0xC0000022` access denied |
| 19:24:01, 19:25:56 and 19:41:52 | 3 | `0x00000100` | `0xC0000035` name collision |

The unelevated token had PLU enabled, Administrators deny-only and no `SeSystemProfilePrivilege`. A read-only `EventAccessQuery` returned Win32 5 for the default, a random session GUID and all six controls, including the working memory provider. No local descriptor was disclosed. The analytic channel was disabled and left untouched. The evidence supports a provider-specific enable restriction on each of the four manifest providers and an unmet system profiling prerequisite on the other five. It cannot distinguish an omitted local grant from an explicit deny or establish which of several missing system rights Windows checked first.

To inspect matching local failures without printing raw log payloads, use this command in PowerShell.

```powershell
$filter = "*[System[EventID=2] and EventData[Data[@Name='SessionName']='AstralForge.Sentinel.T5']]"
Get-WinEvent -LogName 'Microsoft-Windows-Kernel-EventTracing/Admin' -FilterXPath $filter -MaxEvents 100 |
    ForEach-Object {
        $fields = ([xml]$_.ToXml()).Event.EventData.Data
        [pscustomobject]@{
            UTC = $_.TimeCreated.ToUniversalTime()
            Status = '0x{0:X8}' -f [uint32]($fields | Where-Object Name -eq 'ErrorCode').'#text'
            Mode = '0x{0:X8}' -f [uint32]($fields | Where-Object Name -eq 'LoggingMode').'#text'
        }
    }
```

## Independent Windows comparison

[Hosted run 49385043823](https://github.com/Kgray44/Astral-Forge/actions/runs/49385043823/job/151993699407) at `8f69ea0` exercised the [read-only audit](../../crates/etw/examples/permissions.ps1) once on Windows Server 2025 build 26100. Its existing runner token was elevated, with Administrators enabled, PLU false and system profiling present but disabled. No session, permission edit, privilege adjustment or UAC request was made. The audit read all 11 profiles, the default descriptor and six controls. These are selected direct allow entries on **that runner**.

| Descriptor | PLU mask | Administrators mask | Direct PLU enable bit |
| --- | --- | --- | --- |
| Default and Kernel-Memory | `0x00000EE5` | `0x00120FFF` | Yes |
| Kernel-Process, Disk, File and Network | No entry | `0x001207FF` | No |
| SystemTraceControlGuid | No entry | `0x00120FFF` | No |

All seven queries returned 0. The default and memory descriptors also showed Everyone `0x1800`, which lacks the enable bit. The script checks five built-in roles and omits all other identities. Absence of a direct entry is distinct from an explicit deny. The runner's own descriptor checks allowed the requested bits. This comparison explains why PLU alone can produce the observed split, without assuming identical laptop policy or validating elevated event delivery. The same run passed 18 Windows tests and 16 Linux tests, with the Windows live trial excluded.

## T10 admission and ownership

1. T10 may call `permissions(profile)` for inventory on demand. No logger starts. Treat null, absent results and `Unknown` as missing evidence. A readable descriptor never authorizes a capture. Preserve the last actual denial with its scope and timestamp separately from the current inventory. Do not persist identities or descriptors. Reassess identity at admission. A worker with a thread token is rejected because its reader and watchdog would inherit the process identity.
2. A deliberate user action must select one profile, a duration within the table, an output mode and a visible cancel path. Set the T0 `Conditions` approvals only for that request. `Diagnostics::new` is now discovery-only. Use `Diagnostics::for_session(config, host_clock, &conditions)`, which returns one armed provider and its exact `Budget`. The trusted host passes both to T0 `Runtime::connect`, or reserves the same budget with its shared `Governor` before subscribing. Do not use another governor per panel. Require `Etw`, `HighFrequency`, a visible stop and a watchdog. Additional storage, profiling or benchmark work needs its own applicable checks. Run the blocking adapter in a supervised worker away from the UI. Route the worker executable's private `--etw-lease` entry to `run_lease`.
3. **One outer controller** holds [T8's cooperating machine lease](https://github.com/Kgray44/Astral-Forge/pull/13) before physical preflight through cleanup. T8 owns that change in `crates/etw/src/main.rs` and T0. Keep it in the integrated tree. The watchdog never acquires it. A busy, inaccessible or abandoned lease fails closed. The lease supplies exclusion only. On a standalone checkout without that change, defer physical trials to the coordinated host. Recheck storage and workload safety independently.
4. [T4's contract](https://github.com/Kgray44/Astral-Forge/blob/28b4d62cb3a2f7a18905921fc343e5233cdcdb7a/crates/graphics/README.md) assigns PresentMon and its random `AF-` plus 32 hex digits to T4 alone. Both use T0 `Activity::Etw` and exclusive `AstralForge.Sentinel.T5`. T5 treats any case-insensitive `AF-` or T5 prefix as busy before startup. Enumeration failure also stops setup. Name checks alone are vulnerable to races and incomplete visibility. Never attach to, restart, update or stop other loggers. FrameContext is system-only. Join authorized existing data by common boot, run, QPC frequency, task creation identity and uncertainty. Distinct runs or gaps cannot support a causal conclusion. A future simultaneous acquisition needs a single owner and an approved combined plan.
5. Initialize, discover and subscribe once to `diagnostic.event`. The attempt is consumed on failure or success. Cancellation, shutdown, unsubscribe, repeated initialization and recovery discard unused authority. Keep a host-side timer and signal cancellation immediately on revoke. The budget is duration plus five seconds for setup and teardown. Use `Request::Health` before recovery or disconnection for redacted numeric results. Drain `Next` under the common clock and disconnect. A stale, failed or lost worker requires a fresh user decision. Stop further admission on unconfirmed cleanup.

## Cleanup, privacy and a separate diagnostic option

**Current path.** Only the same-token recovery child generates the one-use nonce. Its fixed handshake and one-second startup deadline precede capture. The controller checks the helper before creation, polls for its exit and owns only the handle returned by `StartTraceW`. It verifies the GUID before control operations. On setup failure, normal completion, cancellation, saturation or early reader exit it tries owned stop, drains for up to two seconds, closes its consumer and releases its resources. Drop retries an active owned stop. The child also checks the nonce, resolves the handle and rechecks ownership on pipe loss or duration plus two seconds. No arbitrary target is accepted. A watchdog timeout or failed exit is a failure even if data was available. The parent waits up to 500 ms for confirmation. No software guarantee covers simultaneous forced loss of both processes, blocked OS calls or revoked stop rights. On ambiguity, refuse reuse, retain numeric diagnostics and require a verified absence check. Never stop a logger by name alone.

**Minimization.** No automatic collection. The controller enables only fixed flags or provider keywords and event-ID lists, requests exclusion of InPrivate events for manifest providers and applies a second GUID plus ID or opcode allowlist before decoding. A provider can still deliver unrelated fields in a record. The callback discards payloads after extracting allowed fields. No ETL output, stacks, packet bodies, endpoints, file paths, commands, raw pointers, token identities or session nonces are exported. The summary is the default. Only explicit event or tape export can contain task IDs, creation times and restricted driver basenames. Keep these local. Memory is capped at 8 MiB of requested trace buffers and 16,384 retained records. Rolling windows share the duration and record ceilings. Loss or rejections break continuity. Never widen a filter after denial.

**Preferred option.** Use existing non-elevated capability where demonstrated. No automatic UAC, installer, persistent service, group addition, ACL edit or privilege adjustment. If a future investigation justifies more access, seek a separate owner decision for one predeclared profile and short duration. An already authorized one-shot diagnostic in a dedicated process limits privilege lifetime. Elevation alone cannot prove that a provider will deliver the required version or events. An unelevated desktop should remain the normal UI.

**If a broker becomes necessary.** Keep it separate from today's recovery child. A reviewed, signed fixed executable would authenticate the calling user and interactive session, display the exact scope and privacy impact, and bind consent to a single-use nonce, expiry, profile, duration and output type. Reject replay, mismatched caller, unexpected arguments, paths, GUIDs, masks, arbitrary commands and inherited writable handles. Recheck T0 admission, outer exclusion, existing token rights and conflict state. Use only fixed filters and bounded, authenticated local IPC for redacted results. Own the controller, consumer and independently supervised cleanup at the same authorized level. Cancel on consent withdrawal, host loss, timeout or overflow. Exit after cleanup. Disable further attempts on ambiguous cleanup. A permanent broker would increase the lifetime and attack surface of privileged code. No privileged broker was built or invoked. Require denial, replay, client-loss, cancellation, crash, conflict, filter and cleanup tests before its use.

## Verification

Follow the [operator guide](../../crates/etw/README.md#permission-inventory) for the read-only checks. The [workflow](../../.github/workflows/sentinel-etw.yml) checks formatting, strict Clippy, locked tests, release compilation and inventory on Windows and Linux. The one ignored Windows ownership test creates a logger and requires a separate physical slot. The new tests cover all control mappings and limits, explicit approvals, denial receipts, cleanup error retention, spent and abandoned requests, malformed watchdog handshakes and unsupported hosts. Synthetic tests and hosted ACL comparisons do not validate new physical captures or hardware overhead. For prior physical measurements and the recorded Tape, see [T5 evidence](etw-t5.md). The AERO reserve check is a monitoring rule for participating work. It cannot constrain unrelated applications, cloud work or existing writers that did not load it.

### Addendum verification at `9a68364`

[Windows and Linux CI](https://github.com/Kgray44/Astral-Forge/actions/runs/49385955770) passed 19 and 17 tests respectively, plus formatting, Clippy, release builds and non-recording inventory. Local Rust 1.99.1 MSVC on the same Windows laptop passed `cargo fmt --check`, `cargo clippy --offline --locked --all-targets -- -D warnings`, `cargo test --offline --locked --all-targets` (19 passed, one opt-in test ignored) and `cargo build --offline --locked --release`. The release executable SHA-256 was `dda2961c81769a805d332c59d9891c8232ba14bff8bd9669c3a289973726251d`.

The local release audit reported all 11 profiles with elevation false, PLU true, administrator false, system profile privilege absent and session default query error 5. All seven role queries returned 5. No T4 or T5 conflict was visible in this snapshot. The T10 integration branch at `542100a` had incorporated the initial T5 changes at `474a39d` and T8's cooperation guard. Reconcile the final T5 revision in T10 before integrated testing.

For a no-session watchdog check, launch the release executable twice with `--etw-lease 100` using redirected pipes. Close stdin immediately in one run and keep it open until exit in the other. Cap both at five seconds. Check that stdout is the eight-byte `T5lease1` marker followed by 16 nonzero-as-a-whole nonce bytes unique across runs. Discard the bytes. Verify exit 0 and no diagnostics. The observed wall times including launch were 47 ms after pipe closure and 2,156 ms with the pipe held open. Session preflight was clear before and after. This exercises the real child process and its no-session recovery path. No live trace was started during this addendum. The T8 physical hold precluded a fresh ownership or capture sweep. The native status paths for denied sessions on the revised binary still need a coordinated live window.

Windows PowerShell ReserveGuard admitted up to 384 MiB on C and zero on D for the cached verification build, 32 MiB on C for inventory and 16 MiB on C for the helper check. Each drive remained above 30 GiB at those checks.
