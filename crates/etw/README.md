# Sentinel ETW diagnostics · T5

Use this Windows CLI for an explicit, short investigation. Discovery only enumerates providers and the caller's group membership. The first capture is the actual access test. No automatic recording, elevation, ETL files, graphics hooks, trace uploads or change to Phase 1.

## Temporary UAC diagnostic

The [T10 procedure and evidence](../../docs/evidence/etw-uac-t5.md) cover the separate interactive `elevated PROFILE` action and the attended `verify PROFILE` and `verify-nine` probes. Use a cleared window and a normal interactive console. A cancelled approval ends the request. Never grant permanent rights to make a profile pass.

The current **aggregate Faults diagnostic** checks page faults, including hard faults, with paging reads and Process context. It excludes virtual allocation and free. The receipt marks the 100 ms active ceiling with `faults.page_faults_only.window_us`. An older installed service may use the previous broader scope. Neither an aggregate observation nor a legacy receipt qualifies the full timeline profile described below. See [scope and earlier hardware results](../../docs/evidence/etw-uac-t5.md#page-fault-diagnostic-scope).

## Permission inventory

See the [capability matrix and T10 admission sequence](../../docs/evidence/etw-access-t5.md) for all 11 profiles. On the reference token, only MemoryInfo and Memory have delivered live data. Use the following read-only checks from `crates/etw` in PowerShell. The optional audit uses PowerShell 7 and reports selected built-in role masks without identities. No recording is needed.

```powershell
powershell.exe -NoProfile -File "$env:LOCALAPPDATA\AeroStorageWatch\ReserveGuard.ps1" -EstimatedCBytes 536870912 -EstimatedDBytes 0
if ($LASTEXITCODE -ne 0) { throw 'Storage admission failed' }
cargo build --release --locked
if ($LASTEXITCODE -ne 0) { throw 'Build failed' }
$etw = '.\target\release\astral-etw.exe'
& $etw discover MemoryInfo
& $etw permissions Scheduling
./examples/permissions.ps1
```

`permissions` reads the effective token, session defaults, control GUID enable rights and T4 conflict state. Unknown or missing evidence cannot grant access. A denied descriptor query can coexist with successful tracing. The actual Windows call remains decisive. The CLI reports per-operation Win32 results through `health.diagnostics` on success and a JSON line on stderr on failure. Zero means that operation succeeded. A missing key means there is no result for that stage. `watchdog.confirmed` is a separate boolean counter, with 1 for a confirmed helper exit and 0 for an unresolved failure. Keep the primary and cleanup results together.

## First capture

For a separate, explicitly approved physical window, the outer controller must hold the [T8 qualification lease](https://github.com/Kgray44/Astral-Forge/pull/13) through cleanup. Use an integrated build with that gate or the coordinated outer host. Run only the selected command. Recheck the drive reserves and workload conditions before starting.

```powershell
& $etw capture MemoryInfo 1200
& $etw capture Memory 1600 --rolling 100 --events
```

Ctrl+C cancels. The default output is a local JSON summary. `--events` adds the Sentinel v1 catalog envelope followed by one batch envelope per line. `--tape` emits just a bounded [T0 Tape](../sentinel/src/sdk.rs) on stdout for a dedicated replay Hub. Empty captures can produce summaries but cannot form a nonempty tape. Choose one output format. Inspect locally before sharing. Even filtered events can include numeric task IDs, creation times and driver basenames. If saving manually, budget the destination first, store under ignored private captures and remove only your own recording when done. The CLI creates no history store.

## Profiles and interpretation

Use milliseconds from 100 through the listed ceiling. Each request selects one fixed profile. All acquisition is event-driven. Changing the host drain cadence does not sample or throttle the kernel.

| Profile | Max ms | Source and meaning |
| --- | ---: | --- |
| MemoryInfo | 15000 | Kernel-Memory event 1. Free, zero and committed page counts. Low-volume context for pressure analysis. These counts alone cannot establish exhaustion. |
| Memory | 5000 | Adds working set in/out swap, MDL and contiguous allocation and free events. Requested and allocated bytes stay separate. Allocation duration is the provider's microsecond field. |
| Lifecycle | 15000 | Kernel-Process IDs 1–4. Process creation FILETIME and process/thread starts and stops. No image names or command lines. |
| Network | 5000 | Kernel-Network IPv4/6 TCP and UDP. Counts connection transitions and retransmit evidence. Directional byte rates exclude retransmits. Raw TCP send startime and endtime are preserved without assuming units, wrap or RTT. No packet data or network identifiers are copied. |
| Disk | 5000 | Kernel-Disk completions with disk number, transfer bytes and partition manager response ticks. No issuing identity in this manifest. |
| File | 2000 | Kernel-File read/write and operation end. IRP pairs yield elapsed time, NTSTATUS and observed outstanding keys. Sizes are requested bytes. Other operation ends can be unpaired. |
| DiskRequests | 2000 | System DiskIo initiation and completion with Kernel-Process lifecycle. Issuing TID when present. Distinguishes paired elapsed time from partition manager response. |
| Scheduling | 2000 | System Thread CSwitch and ReadyThread with Kernel-Process. Incoming ready delay, outgoing on-CPU interval and migration between observed dispatches. Idle TID 0 is excluded. |
| Interrupts | 2000 | System PerfInfo ISR, thread DPC, DPC and timer DPC frequency by kind. Per-event processor and elapsed time from entry to event QPC. Resolves a routine only against a matching observed kernel driver image range. |
| Faults | 2000 | System PageFault transition, demand-zero, copy-on-write, guard, hard and access violation classes, hard-fault read sizes/times, virtual allocation and free, with Kernel-Process. Hard fault notifications and paging reads can overlap. |
| FrameContext | 2000 | System scheduling, DiskIo, DPC/ISR and Kernel-Process. Use the T4 join below. This profile never enables a presentation or GPU provider. |

The [filters](src/lib.rs) specify provider GUIDs, keywords and event IDs or classic opcodes. The [decoder](src/decode.rs) reads documented fixed fields with checked offsets. An unknown selected version, truncated required field or invalid timestamp counts as a rejection. Ignore unrelated events. No payload, file path, port, address, stack, pointer or IRP is serialized. Driver names are restricted ASCII .sys basenames. Discovery reports built-in system sources by supported flag family. Actual session access and delivery still need a successful capture. The restricted account may be denied even with Performance Log Users membership. Do not change ACLs, start other loggers, or request elevation to resolve a denial.

### Reading the timeline

* The source tuple is GUID, event ID, opcode and version. Classic sources use opcode. Each event retains QPC ticks and frequency, processor, category (`kind`) and alignment uncertainty in microseconds. Ordering uses the raw counter with stable arrival order for ties. Time is the T0 stamp minus age. Alignment uses a bracketed host stamp. Acquisition, rendering and delivery are different times.
* Use boot + PID/TID + exact creation FILETIME for persistent task joins. Numbers alone are observations. Matching uses lifecycle boundaries and up to 512 limited-query lookups each for processes and threads after collection. A later task cannot own an earlier event. Missing, protected and exited tasks can remain unanchored. Context switch execution belongs to the old TID. The new TID owns the delay and migration fields. A dispatch interval includes any intervening interrupt work.
* `derived_*` fields are computed from observed events. Durations use integer microseconds rounded down. Latency percentiles are nearest rank across retained samples, including the number of samples. Rates divide event counts or bytes by the fully enabled QPC window. A request already pending before capture can have no observed start. Outstanding-key depth is a subset of requests, never a physical queue length. Ambiguous reused keys do not yield durations. Disk and file operations must not be summed.
* Every capture starts a new continuity interval. ETW event and buffer losses, rejected payloads, local drops and clock steps mark the whole window as partial. A `trace.gap` row records counts even when no usable events survive. Cross-event inference and complete-window rates are suppressed on loss. Rotation marks the truncated prefix and suppresses rates. Direct per-record durations and partial counts can remain. `Stale` after 30 seconds has no value. No gap is interpolated.

### Bounds and shutdown

The CLI defaults to 64 × 64 KiB requested ETW buffers and 4,096 retained events. The API permits 32/64/128 KiB buffers, 8–128 buffers within 8 MiB and enough for two per processor, and 64–16,384 records. It checks the OS-adjusted pool. Consumers cap processing at 131,072 callbacks and signal the controller on saturation. During stop, subsequent selected events count as drops. The in-memory ring is independent of the ETW pool. No file logger is used.

Without rolling, capacity ends acquisition. With `--rolling US` the oldest record rotates until a TCP retransmission or a qualifying disk response, allocator duration, paging read or interrupt. The trigger threshold is 1–1,000,000 μs. Up to a quarter of capacity is reserved for following records. The wall deadline and callback cap still apply if no trigger occurs. Missing post-trigger events cannot be reconstructed.

A read-only preflight checks for T4's AF- prefix and the T5 name. Independent launchers can race that check. Use the shared T0 Governor for mutual exclusion. One fixed logger name, AstralForge.Sentinel.T5, makes a second T5 caller fail closed. Only a successful StartTrace produces controller authority. Configuration and stop use its handle and recheck the fresh GUID. There is no stop-by-name action. Cancellation, failures and normal completion stop the owned session and close the reader. The CLI starts a hidden recovery helper that creates the nonce before startup. Pipe closure or a deadline two seconds beyond the requested window initiates a read-only name query. Recovery needs both the matching nonce and a verified controller handle. A mismatch is left untouched. If both processes are lost or access is revoked, cleanup cannot be guaranteed. Check `logman query -ets` locally. Do not stop a logger with uncertain ownership.

## Native host and graphics

Use a dedicated native worker with the common host clock, boot and run resolver. The standalone CLI deliberately scopes each invocation separately. Keep T0 [Governor](../sentinel/src/admission.rs) admission active with `Config::budget()`, explicit Etw and HighFrequency approval, exclusive logger and visible stop. The period is a drain budget. Revoke expired work. In an executable routing the private lease entry point to `run_lease`, use `let (worker, budget) = Diagnostics::for_session(config, host_clock, &conditions)?;` and connect through the shared T0 Runtime with that exact budget. `Diagnostics::new` now provides inventory only. One authorized attempt consumes the worker's recording capability, including on denial. Never run blocking Subscribe on the UI thread.

Initialize → Discover → Subscribe in Event mode with just `diagnostic.event` → Next until Idle → Unsubscribe → Shutdown. Subscribe waits for one bounded window, stops tracing and returns the ordered queue. Use Health after failures, then Recover and Discover again. Recovery increments generation. A new session requires fresh authorization and a new worker. Token membership and inventory are distinct from successful observation. The catalog begins Unverified. Actual ETW samples are OS reports. Tape replay marks the catalog Recorded. Echo owns durable retention.

T4 owns PresentMon. T0 excludes a second Etw lease. Use `correlate(frame_catalog, frame_batch, event_batch, radius_us)` on compatible already-collected T0 evidence with the same boot, run and native QPC domain. It compares T4 CPUStartQPC with a T5 timestamp, retains optional GPUBusy or MsGPUBusy, and reports same-process only for exact task anchors. Positive offsets follow CPU frame start. No live T4 session is launched, attached or interrupted. A shared acquisition path is required before integrated concurrent use. Temporal proximity is an observation. An interrupt near a slow frame can coincide with storage, GPU work or unrelated activity. Establishing causation requires a controlled comparison.

See [validation and physical results](../../docs/evidence/etw-t5.md).
