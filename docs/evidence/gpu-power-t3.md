# T3 power-aware graphics handoff to T10

**IMPLEMENTED Â· physical qualification pending.** The [baseline matrix](gpu-t3.md) records the earlier AERO X16 observations. The addendum at `a34f31b`, hardened in `bd04b4b`, was checked against main `f8d3b26` on 2026-12-14. The desktop host remains separately owned. No hardware, power policy, clocks or display routes changed.

## Recommended starting policy

Intervals below are seconds per **source**, including all devices it enumerates. A dash disables the source. These are maximum recommended frequencies awaiting independent overhead and sleep testing. The implementation lives in [Profile and Controller](../../crates/gpu/src/host.rs). No timer, second scheduler or startup registration is added.

| T10 profile | PnP | DXCore graphics engines | DXGI, KMT and paths | Full DXCore | Client scan | Direct vendor |
|---|---:|---:|---:|---:|---:|---|
| Passive, default | 5 | â€” | â€” | â€” | â€” | â€” |
| Standard | 2 | 2 | 60 | â€” | â€” | â€” |
| Gaming | 1 | 1 | 60 | â€” | â€” | One of NVML, ADL2 or IGCL every 5 s if separately cleared |
| Engineering | 1 | 1 | 30 | 1 instead of graphics engines | 10 on request | One of the same every 5 s or public NVAPI every 30 s |

Dormant stops all T3 workers. Keep passive on battery, when ownership is uncertain or until the new paths qualify. Default engineering to T2 when a sensor producer exists. Vendor activation remains optional even in gaming. Full DXCore and clients require ready compute devices too. The graphics-only source restricts the requested list to D3D12 graphics, with no guarantee that creating the factory itself is inert. Leave XRT on demand and separate from polling. Do not start T3 diagnostics during performance, trace, benchmark or other qualification windows.

1. Use one controller per T0 Runtime and boot/run. Preserve T10's existing single `graphics.pnp` worker. With its argument-capable T0 launcher, wrap the matching trusted `astral-gpu <source> <boot>` Worker in `Controller::bind_worker` **before** Runtime::connect. Use the matching `Source::budget`, profile period, host series ceiling and duration at most 300 s. Alternatively `Controller::connect` uses T0's path-only Worker, 2.5 s RPC deadlines and fixed `gpu-<source>` binaries from an absolute trusted installation directory. It translates the private boot token at the boundary. Use only one launcher. Direct Graphics calls are low-level acquisition primitives without host policy.
2. Recheck conditions and call Runtime::advance before dispatch, including on-demand requests. Runtime::tick does this automatically. Configure all PnP state IDs together, then stagger other sources after the PnP tick. T0 can run simultaneous jobs concurrently. Schedule active reads after a successful PnP refresh. The guard refuses new active reads during a refresh and rejects active results when continuity cannot be established at return. Each sample scans a whole source, even when returning a subset. Batch due IDs. Repeated disjoint requests cannot bypass the source period. Discovery has its own rate limit and acquisition cost. Avoid an immediate redundant sample. Stop, release and reconnect at profile or epoch change and renew only after re-admission.
3. Active discovery and reads require two successive fresh D0 samples on **all** enumerated display PCI devices, including other vendors. Vendor presence is required. Compute and clients additionally require every enumerated PCI compute device ready. Missing, partial, stale, denied or discontinuous state blocks admission. Expiry is two PnP periods on the host clock or real elapsed time. A blocked request returns a fault, never a zero. Poll only PnP until ready again. Treat device arrival, resume, driver reset and topology change as invalidation events. Call `Controller::invalidate` immediately, disconnect affected sources, discard old activity pairs and rediscover after fresh evidence. Every observed loss of display readiness breaks the acquisition interval for GPU and compute providers. A compute-only readiness loss breaks full DXCore and clients without interrupting graphics-only workers. A late PnP reply cannot re-open the guard after invalidation. Even if two fresh D0 readings arrive before the next vendor sample, a worker from the previous interval needs `Recover` and fresh discovery or replacement. A physical state change between snapshots can still race a native call.
4. Drain `Controller::changes` for observed D-state changes and dropped count. The ring retains 128 entries. First observations, discontinuities and missing states create no synthetic edge. Check Health for `rediscover` after acquisition. Changed device identity, capabilities or process membership require fresh discovery and rescheduling. Hard provider faults clear the native catalog and baselines. Timeout, failure and disconnect invalidate power evidence. Allow 30 s before retrying an affected active source after those faults or dependency loss. Shut down broken workers and release the lease before acquiring another. Unsupported fields and individual failures remain null.
5. T2's [hardware provider contract at 68306f2](https://github.com/Kgray44/Astral-Forge/blob/68306f2/crates/hardware/src/lib.rs) reserves `sensor.low-level` for HWiNFO and Libre. T3 claims it for NVML, NVAPI, ADL2 and IGCL, requires T0 LowLevel approval and current external clearance, and shares `phase1.nvml` on NVIDIA. Use a common governor. Each direct vendor call also requires first creation of `Global\AstralForge.LowLevel.v1` and rejects an existing or inaccessible HWiNFO SM2 mapping before opening the driver. No shared data is read by T3. A missing map cannot rule out a producer. Explicitly check HWiNFO, Phase 1 and other sensor owners throughout. Use T2's existing readings when adequate. The two DXCore engine sources conflict on `dxcore.engines`.

## Interpretation

- [Windows CM_POWER_DATA](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/wdm/ns-wdm-cm_power_data_s) reports the most recent device state. Treat D1, D2 and D3 as low-power observations. [D3 can be hot or cold](https://learn.microsoft.com/en-us/windows-hardware/drivers/kernel/device-sleeping-states). D0 permits work but can be idle. Report unknown explicitly. PCI class coverage excludes non-PCI devices. Driver P-states, zero utilization and missing telemetry cannot establish sleep.
- Feed consecutive raw T0 evidence batches of the same generation to [activity::utilization](../../crates/gpu/src/activity.rs). Register its derived catalog and ingest each result in a T0 Hub alongside copied raw and topology evidence. Use the same capture epoch. `activity::adapters` reads the live port, ages values, matches boot-scoped LUIDs and checks vendor and device IDs before using the KMT PCI address in the reference system's segment zero. Keep multi-segment systems and ambiguous mappings separate. A stale topology produces unknowns. The PCI reading and engine interval can refer to different instants.
- Use busiest valid engine duty per adapter, with separate coverage. Unknown node counts, missing engines, gaps, resets, impossible deltas and failed process queries cannot establish idle. A driver-labeled 3D queue supplies a narrower render activity signal. Render capability, engine work and active DisplayConfig targets are separate. Only frame instrumentation can identify the renderer of a specific present. Do not infer a copy, frame rate or inference from queue activity. Keep shared and dedicated commitments and residency apart from capacity, local/nonlocal worker budgets and PCI BAR1 aperture.
- DXCore task clocks and allocations use boot, PID and creation ticks. The handle is checked against pre-enumeration time and checked again after process queries. Lists can still race process exit. Treat denied or unresolved identities as gaps. `multi_adapter_activity` requires positive valid progress for the same task on multiple adapters. Shared pages and overlapping graphics/compute lists make totals unsafe. No executable names are needed.
- `activity::electrical` separates physical, driver-reported, estimated and derived watts. NVML limits are settings metadata. NVML reported power may be averaged. Radeon ASIC power may span an APU. Energy counter deltas divided by elapsed time are derived watts. XRT Estimated Power stays modeled. No physical electrical meter is supplied by T3.

## Acquisition and wake-risk register

| Provider | Potential activation point or added measurement | Previous mean end-to-end sample time |
|---|---|---:|
| PnP | Cached SetupAPI properties and XRT version resource only. Baseline candidate, with observer effect still to qualify | 4.36 ms |
| DXGI | Factory enumeration, video memory queries and KMT adapter opens. DisplayConfig is bundled so attribution to one call requires further isolation | Pending |
| Engines | DXCore graphics list, per-node engine clocks and memory frequency | Pending |
| DXCore | [Adapter states](https://learn.microsoft.com/en-us/windows/win32/api/dxcore_interface/ne-dxcore_interface-dxcoreadapterstate), full compute and NPU discovery, hardware IDs, D3D12 compute and generic ML flags | 22.17 ms before extension |
| Clients | In-use process set, individual engine queries and committed/resident shared and dedicated bytes. Cost varies with client count | Pending |
| NVML | [Documented handle initialization](https://docs.nvidia.com/deploy/nvml-api/620/api/group__nvmlDeviceQueries.html) can initialize the requested GPU and others. Added PCIe speed/code, BAR1, limit range, supported event mask and encoder sessions, FPS and latency | 90.55 ms before extension |
| NVAPI | [Public driver initialization and physical GPU enumeration](https://github.com/NVIDIA/nvapi). Keep thermal and topology capability checks infrequent | Pending |
| ADL2 | [AMD PMLog](https://github.com/GPUOpen-LibrariesAndSDKs/display-library) context creation and snapshots. Added supported fan percentage and raw throttle mask | Pending |
| IGCL | [Control Library](https://github.com/intel/drivers.gpu.control-library) initialization and domain enumeration. Intel device unavailable here | Pending |
| AMD XRT | [Platform and AIE partition reports](https://ryzenai.docs.amd.com/en/latest/xrt_smi.html) may activate the NPU. Offline importer adds platform columns and numeric per-context migration and error totals. Suppress incomplete totals | No runtime poll |

This table describes the earlier baseline. See the [new read-only windows](#aero-x16-read-only-diagnostics-on-2026-12-14) for the extended providers. The three historical means include IPC and decoding. See [variance, CPU, memory and energy limitations](gpu-t3.md). No sleeping dGPU wake or independent electrical result is established. All non-PnP entry points are treated as activation risks. XRT submissions, errors, columns and runtime presence do not establish inference counts, throughput, latency, temperature or measured rail watts. Those require their own documented observations.

Each worker reports separate `discover` and `sample` diagnostics with `.attempts`, `.last_us`, `.peak_us` and `.faults` on acquisition errors. Counts saturate at u32 max. Times cover the native snapshot, row conversion and cleanup. They exclude launch, IPC, catalog validation, hub processing and UI. Missing diagnostics mean no observation. Timeouts or worker loss may preclude a receipt. Keep the host round trip separately.

### Process lifetime and reuse

The NVML and DXCore client readers open candidate processes with `PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE` under the current user. They require creation strictly before the enumeration timestamp. [GetProcessTimes](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getprocesstimes) provides creation time but leaves exit time undefined for a running process. T3 uses [WaitForSingleObject](https://learn.microsoft.com/en-us/windows/win32/api/synchapi/nf-synchapi-waitforsingleobject) with zero timeout on the retained process handle. Only a timeout indicates a live process. Failed opens, failed waits and ambiguous timestamps cannot establish attribution. No elevation or debug privilege is requested.

DXCore checks the same object after each successful process query. A process can still exit after the observation. NVML reports client memory from its earlier list snapshot. In both cases a PID with a different creation time gets a different task identity. A vanished task loses its counters and requires discovery before the replacement contributes activity. The Windows lifecycle fixture checks a real child before and after exit without accessing graphics. The PID reuse test injects two creation times into the client provider. The earlier laptop recordings predate this fix and cannot validate its behavior against real GPU clients.

### NVIDIA initialization boundary

NVIDIA documents [lazy library initialization](https://docs.nvidia.com/deploy/nvml-api/latest/api/group__nvmlInitializationAndCleanup.html) for `nvmlInit_v2`. It defers device enumeration. NVIDIA separately documents that [`nvmlDeviceGetHandleByIndex_v2`](https://docs.nvidia.com/deploy/nvml-api/latest/api/group__nvmlDeviceQueries.html) initializes the selected GPU and can involve another board in an SLI configuration. The [native worker](../../crates/gpu/native/nvidia.cpp) requests a handle for each visible index before reading PCI identity. A PCI filter applied after that call would be too late to protect a sleeping adapter. Keep the all-display D0 gate before discovery, including on hybrid systems.

Device initialization is a documented activation risk. Whether a particular Windows driver actually moves a board from D3 to D0 is a physical question. Library load, initialization, count and indexed handle acquisition remain separate experimental boundaries. Neither lazy initialization nor a successful count certifies the preceding calls as wake-free. First Light itself needs a handle, so its windows cannot resolve that question.

## T2 recording review

On 2026-12-14 the existing T2 HWiNFO SM2 recordings at 20:49 and 20:54 UTC each delivered six observations of 91 current accelerator fields. The Radeon 860M supplied 13, the RTX 5070 Laptop GPU 72 and the AMD NPU 4x8 six. Offline checks verified sequences, version, generation, quality and age. All 1,092 current observations carried Good quality. Four GPU temperature and limit definitions changed taxonomy and semantics between the two catalogs. Keep the catalog epochs separate. The first recording advanced every two seconds. The second had a four-second publisher interval between observations three and four with consecutive T0 batch numbers. Do not interpolate across that interval.

The NPU group exposed voltage, power, clock, D3D and compute activity and dynamic D3D memory. Preserve the supplied Unspecified class. Extremely small positive watt and clock readings with zero reported usage do not establish sleep, calibrated power or inference activity. The NVIDIA group includes a PCIe input power estimate and distinct input, output and limit fields. Retain original IDs even when labels coincide. These are T2 supplier observations and cannot qualify T3 polling costs, accuracy, display routing or wake impact.

Private T2 tape SHA-256 values are `a9f7aebd9ae783cc9dd1db394b38872164f8dca3008a16c2ef0e97a082705073` and `7ab167870e0eb1d306209d2c64210c3381221bb46e42c346c3f09e5fde1861a1`. To reproduce, select the three accelerator groups and original IDs ending in `.current`, check each batch against its own catalog, and subtract sample age from batch UTC before comparing publisher intervals.

## Verification and outstanding evidence

Windows MSVC x64, Rust 1.99.1, Python 3.12.10. The [Windows and Ubuntu checks](https://github.com/Kgray44/Astral-Forge/actions/runs/49394225943) at `22adce5` passed formatting, strict all-target Clippy, the locked build, 24 library tests, two Governor tests, a T0 pipe lifecycle test and 15 Python tests. The lifecycle test covers Initialize, Health and Shutdown for all nine fixed workers. The private [admission helper](../../crates/gpu/src/bin/gpu-admission.rs) runs a real T0 Governor. Its offline tests supply simulated conditions, including withdrawn storage headroom, expiry and sensor conflicts. The controller tests exercise ownership, manual stop, denied preflight and cleanup. An unresponsive child separately verified that a blocked pipe write times out. Injected resets during a read and sleep between slower samples verified stale-reply rejection and a new catalog generation on recovery. Hybrid joins, changing power states and AMD report parser cases remain fixtures.

### AERO X16 read-only diagnostics on 2026-12-14

After T2, T4 and T8 coordination and HWiNFO exit, each attempt used a fresh storage check and the T8 machine mutex. The PnP reference, receipt budget and each additional reader went through the same Governor. The [active-only controller](../../crates/gpu/cost.py) admits the First Light checks separately under the low-level mutex. They initialize NVML and can affect timing and power. Exclude these diagnostics from performance comparisons and wake attribution. A D0 report is a cached Windows observation. A transition between two observations can go undetected.

At 21:12:44 UTC, three PnP observations reported the Radeon and NVIDIA GPUs in D0 and the NPU in D3. First Light held the run at an unidentified ACPI zone reading of 84.05 °C against the 83 °C start gate. The NVIDIA GPU read 60 °C. The zone cannot be assigned to the CPU die. No candidate launched. The interrupted receipt has SHA-256 `d78ce87804a7a9ee0324f2b84c16fce2f6eb2b3354ab1ab0bd76d1cbe2eb2e3a`. All owned processes and leases were released.

After natural cooldown, the PnP baseline closed at 21:20:53 UTC. The graphics-only DXCore engines and DXGI windows closed at 21:21:32 and 21:21:51. The first NVML attempt then stopped on postflight contention at 21:22:07. First Light reported 38.73% busy against the 35% admission gate. All four candidate calls in that attempt are excluded. The receipt has SHA-256 `1fd52303de34beb260e0208e757d9352264813e0117196a480ab6d4d489e1bf1`. T3 immediately released the slot.

After T10 released its build slot, the separate NVML run closed at 21:24:32 UTC. NVAPI preflight at 21:24:40 then reported 54.271% busy. Neither NVAPI nor ADL started in that slot. The excluded receipt has SHA-256 `0c7e6a2bcbeda7fc5270aed67807a2f4509c79e3d5ff4124665681bd97cc14d3`.

After T5 released its build slot, NVAPI and ADL completed separately at 21:26:01 and 21:26:20 UTC. All six completed windows passed First Light before and after the candidate interval, with cleanup confirmed. All 90 PnP observations in those windows reported both GPUs in D0 and the NPU in D3. The unidentified zone ranged from 71.05 to 82.05 °C across the twelve safety checks. GPU readings ranged from 58 to 61 °C. No state changes were requested.

Each row describes a single completed diagnostic window on the debug worker. Discovery and samples are separate. Times are microseconds. Read sample columns as mean / sample standard deviation / maximum within that window. The worker reports its own acquisition time. The parent clock also includes request handling, transport and decoding. Working set is the largest post-call snapshot in bytes. The handle column sums within-sample changes and excludes discovery. These short observations cannot establish steady-state overhead, leaks or the cost of a production profile.

| Source | Series | Samples | Discovery native / round trip | Sample native | Sample round trip | Working set | Handle delta |
|---|---:|---:|---:|---:|---:|---:|---:|
| pnp | 7 | 10 | 5499 / 25850 | 3331.7 / 328.1 / 3882 | 3704.0 / 384.0 / 4440 | 15040512 | 0 |
| engines | 72 | 3 | 19780 / 39396 | 18639.0 / 1769.8 / 19912 | 19635.0 / 1832.8 / 21055 | 14897152 | 0 |
| dxgi | 42 | 3 | 17673 / 36049 | 1879.7 / 243.1 / 2112 | 2557.3 / 394.6 / 2964 | 17346560 | 0 |
| nvml | 141 | 3 | 93128 / 125069 | 83517.7 / 2675.1 / 85855 | 85259.3 / 2815.9 / 87609 | 38662144 | 0 |
| nvapi | 12 | 3 | 24398 / 45979 | 8952.3 / 160.1 / 9129 | 9415.7 / 136.9 / 9568 | 18628608 | 0 |
| adl | 13 | 3 | 37598 / 54019 | 13296.7 / 890.8 / 14318 | 13750.7 / 927.8 / 14807 | 15319040 | 0 |

Reproduce the summary from private JSONL by checking trial identity, monotonic ordering, hashes, Governor operations, the two clear First Light results, consecutive sample sequence, unchanged power inventory and successful end. Filter `acquired` events to the requested source and separate discovery from samples. Use `acquire_us` and `roundtrip_us` without combining independent windows. Every retained PnP sample had seven Good values. Each graphics engine sample returned 58 Good, 13 Unavailable and one Invalid series. The aggregate receipt does not identify the rejected field. Each DXGI sample returned 42 Good values. NVML returned 40 Good, 98 Unavailable and three Unsupported in each sample. NVAPI returned 11 Good and one Unsupported. ADL returned five Good and eight Unsupported. Leave rejected and missing values null.

The private worker and admission helper SHA-256 values were `8d6105bcc42ca11404ac646cd088e176e741f298c1cd03137cb78024494fdd30` and `d7227cff52adbe3c02dc201e9cd4d5ad5998d5a2cd54f7ab8bfd83cb95f6729f`. All completed windows used the same T8 lease script with SHA-256 `196ec815ccc1709a87a38074a5ecf4d10c6a264a7a66ab78bea7afbd8aa9061a`.

Private receipt SHA-256 values in collection order follow.

```text
pnp     e4bc5e49feb5d221c364a63a88d0359d62388681442e1b5d8ca86e69b93399e2
engines e0d375fb07e2d361167df73e674d0d799cf927da874fd982e1821523b2b70947
dxgi    a00acc7a5b8781565ed4d67f55ec82de0de796bb94c6fd5334239207c455cf5b
nvml    01933e165d4b18cd299ed1ae3b36e5aa99930b4f92bacd8f94f28f3862c55db8
nvapi   4614aacedd7541a4c18fff7d80be268272c17d472298a7798424fc2ae0d72040
adl     d118b8e3343c2cbfa3e37844d1e3db21ed79f179d7046daccce8d28ef3514c17
```

### Admission changes after the physical captures

The launcher now requires T8's public low-level lease and checks the same sensor exclusions in the controller and First Light child. It rejects duplicate or aged PnP samples and incomplete safety evidence. The Windows offline lock check verified that an occupied low-level slot prevented child submission and the slot was reusable after release. The six physical results above remain tied to their original hashes. No later launcher revision inherits those hardware observations as its own.

### Remaining qualification

See the [independent GPU safety feed review](gpu-d3-safety-t3.md) for the field comparison, supporting evidence and conditions for reopening the sleeping-adapter trials.

Follow the [separate-window protocol](../../crates/gpu/README.md) for further work. Keep full DXCore and process scans off while the NPU reports D3. Intel hardware was unavailable. First Light requires an already active NVIDIA adapter. T8 found no independently approved D3 safety channel on this configuration. A natural dGPU D3 baseline, paired repetitions with independent safety monitoring and independent electrical measurements remain necessary to assess wake risk and energy impact. Keep power settings, clocks, display connections, cooling and safeguards unchanged.
