# T2 hardware discovery and operating limits

2026-12-14 · AF-001, AF-007, AF-010, AF-011, AF-012 · Windows x64 · [Run and integrate](../../crates/hardware/README.md)

## Live SM2 qualification · 2026-12-14 UTC

**Locally verified for observation.** Opening Sensors Status on the installed HWiNFO64 8.48-5990 exposed the map and mutex by 20:48:34. Earlier, System Summary alone with the same saved sharing preference exposed neither. The standard-user Sentinel v1 reader obtained **19 groups, 349 current readings and 1,396 series**. [All 349 original labels, units, keys, types and mappings](hardware-t2-catalog.md) are listed separately. The private T0 tapes preserve unredacted group names and raw values. No vendor software ships with T2.

T8 and Phase 1 were coordinated before observation. T2 held both global mutexes. MythCool and HwMonitor64 remained absent. No second hardware engine, storage health query, stress workload or control change was needed. Phase 1 PDH and NVML observations used the existing OS and driver paths. Passive observation continued through a thermal hold. No trial started under that hold. All admission safeguards remain in force.

### Coverage and exclusions

Counts below are good current values in each full batch and the four statistic fields per reading. **Good means the adapter returned finite values with a fresh global poll.** It does not validate a physical location, the age of each register, accuracy or hardware suitability. Of 349 current IDs, 235 changed among the 12 observed batches. A stable value alone proves neither staleness nor validity. Never add these counts to the earlier Windows battery and NVMe series as if all were independent.

| Domain | Groups | Good current | Series | Observed or missing |
|---|---:|---:|---:|---|
| Ryzen CPU including Enhanced and residency | 3 | 153 | 612 | Thermal, clocks, electrical, bandwidth and limit reports below |
| System memory and timings | 2 | 18 | 72 | Physical and virtual memory, page file, clock and timings |
| DDR5 | 2 | 20 | 80 | SPD hubs 51.75–52.25 and 56.50–57.25 °C, rails and PMIC flags. No DRAM junction attribution |
| Radeon 860M | 1 | 13 | 52 | GPU temperature 58.42–60.74 °C, clocks, utilization and memory |
| RTX 5070 Laptop | 1 | 72 | 288 | GPU temperature 59.50–61.94 °C, memory junction 68 °C, thermal limit 87 °C. No discrete hotspot row. Preserve both NVVDD output power IDs despite identical text |
| AMD NPU | 1 | 6 | 24 | Voltage, power, clock, D3D usage, computing and memory. Very low voltage and clock values need independent scale validation |
| SMART and drive activity | 4 | 30 | 120 | Two main temperatures 36 and 35 °C, additional 54 and 37–38 °C on one device. No mapping to the earlier PhysicalDrive indices by order |
| Battery | 1 | 5 | 20 | Voltage, remaining Wh, charge level, charge rate report and wear. No temperature. First tape's 59.408 Wh agrees with 59,408 mWh from the earlier battery-class capture. Separate times and potentially shared upstream data |
| Network | 2 | 8 | 32 | Totals and rates only. Adapter labels remain private |
| PresentMon and WHEA | 2 | 24 | 96 | 23 presentation rows and one error total. No game attribution or replacement of event checks |
| **Total** | **19** | **349** | **1,396** | No separate board, EC, fan RPM or cooling-pad group. No additional hardware probing |

### CPU thermal identity and limits

The Enhanced group is `f0000501.0`. Use the reading key below with the `.current` suffix. Ranges are extrema of sampled current reports across both recordings. HWiNFO's historical columns use a different window.

| Key | Original reading | Observed °C | Disposition |
|---|---|---:|---|
| `01000000` | CPU (Tctl/Tdie) | 76.375–86.375 | Primary identified combined CPU report. No separately exported die or die-average value. No offset or maximum calculation applied |
| `01000005` | CPU SOC | 61.197–64.128 | SoC report, distinct from VRM |
| `01000080`–`01000087` | Core0 through Core7 | 62.156–83.398 | Eight individually varying core temperatures |
| `01000004` | CPU Core | 100.000 fixed | Unresolved. Keep visible with warning. Never equate it with any indexed core, infer a threshold or discard a potential high indication |
| `01000008` | CPU CCD1 (Tdie) | 22.000 fixed | Suspect. No corroborating CCD source. Exclude from admission |
| `010000e0` | L3 Cache | 63.246–68.542 | Cache only |
| `010000fa`, `010000fc` | VDD and SOC VRM (SVI3 TFN) | 67.925–70.851 and 61.006–62.001 | Regulator telemetry only |

Per-thread effective clock reports on Zen5 and Zen5c spanned 76.23–3,854.91 MHz across 16 threads. The reported average ranged from 749.20 to 2,634.15 MHz. Package power was 24.876–48.089 W, eight core power rows 0.273–6.656 W each across samples, core rail 16.416–39.509 W and SoC rail 1.591–2.101 W. No independent package meter or wall power qualification. Do not sum overlapping domains.

TDC was 14.839–33.014 A and EDC 52.00–96.75 A. Their limit percentages spanned 21.20–47.16% and 37.14–69.11%. PPT FAST and SLOW were 31.09–60.06% and 42.35–55.21% of their respective limits. No explicit CPU PPT watts. STAPM reported 24.625–46.029 W. Thermal Limit was 73.90–86.26%. HTC, PROCHOT CPU and PROCHOT EXT all read zero in these 12 current samples. This does not rule out events between polls.

### Comparison with Phase 1

Exploratory alignment only. Within each recording, subtract age from the batch UTC stamp. Exclude both initial gaps and the single four-second advance. Pair each remaining tick once to the nearest unused Phase 1 sample within 300 ms. Nine pairs matched with nominal skew at most 243 ms. The publisher timestamps have only whole-second precision and individual register times are unknown. The tolerance is a pairing rule, with no accuracy pass threshold.

- RTX GPU temperature minus NVML GPU temperature averaged +0.087 °C, mean absolute difference 0.469 °C, maximum absolute difference 0.938 °C. Both may use the same underlying driver. No independent calibration claim.
- Combined Tctl/Tdie minus the unidentified Windows zone ranged from −2.550 to +2.325 °C with mean absolute difference 1.206 °C and Pearson r of 0.857. SoC also covaried with the zone (r of 0.787) despite a 20.32 °C mean absolute difference. The small sample and shared load cannot identify the zone. Preserve its independent thermal gate.

### Capture, replay and cost

SM2 v2 revision 1, 48-byte header, 392-byte sensors, 460-byte readings, polling word 2000. Each private tape contains one full batch and five current batches, 3,141 observations each. All matched T0 replay. Original identity, unit, name and type matched between tapes. The first tape from `818c70e` has six ticks two seconds apart. T8 independently replayed it twice. The second includes the mobile label fixes, with advances of 2, 2, 4, 2 and 2 seconds. Sampling every two seconds plus processing can miss a tick. Ages were 0.093–2.050 s across both. Do not interpolate a missed poll. Stale cutoff remains 10 seconds.

Private evidence under ignored `captures/` includes `sm2-2049.json`, `sm2-2054.json`, matching `-os.json` samples and `cost-live-2051.json`, `cost-live-2054.json`. Use the [T10 capture and integration steps](../../crates/hardware/README.md#t10-handoff-and-private-qualification). The saved settings, dedicated live reader and qualifying controller have separate lifecycles. [Non-Pro sharing](https://www.hwinfo.com/licenses/) requires manual re-enablement after 12 hours.

Three individually admitted debug worker starts at `818c70e` used the Phase 1 checks and timing procedure described below. Interrupted and interactive attempts were excluded. Each discovered all 1,396 series, read the initial cached batch, reported health and exited.

| Timed path | Three observations (ms) | Mean ± sample SD (ms) |
|---|---|---|
| Map acquisition through catalog validation | 24.368, 24.286, 25.544 | 24.733 ± 0.704 |
| Discover including IPC and response decoding | 50.388, 49.695, 52.927 | 51.003 ± 1.702 |
| Launch through health | 99.023, 95.824, 99.662 | 98.170 ± 2.056 |
| Launch through shutdown | 103.496, 100.152, 104.419 | 102.689 ± 2.245 |

Leaf peak working set was 15,840–15,860 KiB. These overlapping timings exclude the external producer's cost and cannot establish sustained CPU or energy overhead. No matched workload benchmark, automatic enrollment or thermal approval.

### Lifecycle and limits

The second catalog refined 44 of the 349 current taxonomies, with unchanged original identities. Keep each recording bound to its own descriptors and boot anchor. Both recordings replayed independently in T8.

In a separate passive watch the fixed Sentinel worker returned 96 good Tctl/Tdie readings in one generation over 193.16 seconds, 73.000–91.375 °C. The global publisher age ranged from 0.243 to 2.404 s. Read and catalog validation took a median 25.978 ms and nearest-rank p95 37.979 ms under uncontrolled background activity. Keep this separate from the three quiet starts. The private receipt is `captures/loss-2055.jsonl`. Sentinel shutdown returned Stopped and the child exited. New reader processes successfully reattached to the live producer. Both machine mutexes were released at 20:58 UTC. The external producer remained active.

T8 subsequently observed both the external producer and map absent at 21:05:43 UTC. The original worker had already stopped. These observations cannot establish the time or cause of loss.

### Follow-up · 2026-12-15 UTC

Phase 1 and T8 cleared two bounded read-only checks at revision `138c703`. Both machine mutexes were held during each check. A thermal hold delayed startup until preflight passed. MythCool, HwMonitor64 and the RzPresentMon trace were absent at admission. An idle RzEngineMon process had been observed separately. A process inventory cannot rule out every external poller.

| UTC | Private receipt | Discovery result | Shutdown |
|---|---|---|---|
| 00:04:54–00:05:20 | `captures/t2-lifecycle-1900.jsonl` | 12 Unavailable, zero producers. Stopped on a trace inventory error | Stopped, exit 0 |
| 00:05:37–00:06:26 | `captures/t2-lifecycle-1905.jsonl` | 23 Unavailable, zero producers after fresh preflight | Stopped, exit 0 |

T2 released both locks and confirmed no remaining HWiNFO or SM2 session at handoff. Neither check produced temperature data. A cold start without sharing is distinct from losing an active stream.

**Recovery contract.** An isolated Windows mapping test exercises freeze, disappearance with the mutex still present, a closed header, same-tick republication and a newer tick. Deterministic reader and Sentinel Runtime fixtures cover clock rollback, Recover, rediscovery and clean shutdown. Once a poll has expired or its map was lost, the same reader rejects that tick and earlier ones even after rediscovery. A replacement worker has no such history. See the [integration guard](../../crates/hardware/README.md#t10-handoff-and-private-qualification).

**Local verification.** Four focused regressions failed before the fix, including the Windows map exercise. All 25 tests passed after the fix, along with formatting, Clippy with warnings denied and the locked debug binary build. Only fixtures ran during the coordinated offline slot.

At 00:20 UTC an attended preflight saw interactive activity, zone reports of 84.05–88.05 °C and GPU reports of 60–62 °C. First Light stopped on sensor loss before the SM2 worker could start. That verdict can mean missing, invalid or over-age input. It does not diagnose HWiNFO. The controller closed First Light and released both locks. No producer, shared map or T2 worker remained at 00:21:20 UTC.

### Live restart verified · 2026-12-15 UTC

**One Sentinel v1 worker survived the owner's full HWiNFO exit and restart.** The fixed `hardware-hwinfo` leaf from `c16b582` remained running while the producer process changed. Both catalogs had 19 groups and 1,396 series. The controller matched the Ryzen AI 7 350 Enhanced group, label, taxonomy, original °C unit and `f0000501.0:01000000.current` on each discovery. Only that CPU report was sampled. This verifies the worker protocol on this host. It does not verify the desktop UI or every series across restart.

| UTC | Sentinel sequence | Generation | Evidence |
|---|---|---|---|
| 02:59:39–03:01:36 | No batch | None | 59 Unavailable discovery replies before the first feed |
| 03:01:38–03:01:52 | 1–8 | 1 | Eight Good readings, 86.125–89.625 °C, ages 1.145–1.386 s. Initial gap |
| 03:01:54 | 9 | 1 | Gone, null value, gap, health Gone with last fault Unavailable and one loss diagnostic. The outgoing process was still visible |
| 03:01:56–03:02:06 | No batch | Between catalogs | Six Unavailable discovery replies. The old process exited and a different one appeared |
| 03:02:08–03:02:14 | 10–13 | 2 | First recovered batch marked a gap. Four Good readings, 87.750–91.250 °C, ages 0.775–1.865 s |
| 03:02:14 | Shutdown | 2 | Stopped and exit 0. The owner exited the second producer. Both locks, map, producer mutex and processes confirmed absent by 03:02:38 |

The private receipt is `captures/t2-lifecycle-2159.jsonl`. Verify the worker ID stays fixed, the two producer IDs differ, and sequences 1, 9 and 10 alone mark gaps. Subtract sample age from batch UTC for each Good value. The last pre-exit poll was 03:01:51 and the first resumed poll 03:02:08. The latter advanced by 1, 2 and 2 seconds on subsequent reads. Never fill that 17-second break or treat equal temperatures on advancing ticks as a freeze.

T8 independently matched the private receipt’s SHA-256 digest, the 12 Good values, the null at sequence 9 and the new generation at sequence 10.

**Admission and prior attempts.** T8 and Phase 1 coordinated exclusive access. The controller held the qualification and low-level mutexes through cleanup. First Light passed on AC with zone 82.05 °C and GPU 58 °C, then closed before the worker started. No workload ran. The earlier `t2-lifecycle-2147.jsonl` had 41 Unavailable replies without a producer. The next `t2-lifecycle-2154.jsonl` ended after 16 Unavailable replies when the Windows trace inventory failed with `0x80071068`. Both workers stopped cleanly. Neither attempt established live recovery.

For the successful window the standard token had Performance Log Users enabled. Two [QueryAllTracesW](https://learn.microsoft.com/en-us/windows/win32/api/evntrace/nf-evntrace-queryalltracesw) snapshots bracketed a successful `logman query -ets`. All 35 session names matched after case folding. The separate offline comparison had matched 36 of 36. Native enumeration during observation returned 35–36 sessions with no detected conflict. Keep process and lease checks because this API excludes private logging sessions. Stop on incomplete inventory or error.

### Timing and offline replay

First Light's `Sentinel.sample()` measures elapsed synchronous collection time using the monotonic clock. The companion recordings used `d["age"]`. Phase 1 now names this `collection_seconds` and retains the old output alias. Its 600 ms check applies to that operation. Comparing SM2 publisher ages with that limit was incorrect. The 27 and 34 companion First Light rows recorded 0–125 ms and 0–47 ms respectively, including zeros at the timer's resolution. All 61 were inside that duration budget. This observation alone cannot establish admission. Preserve the collection check independently. Neither a quick call nor the time since the last batch establishes that the hardware refreshed.

SM2 `Sample.age_us` estimates the age of the global poll at the batch stamp. The [reader](../../crates/hardware/src/lib.rs) uses a cadence of 1 s minimum, 2 s default and 60 s maximum. It rejects polls more than 1 s in the future, marks age ≥10 s stale and retains a stable monotonic anchor for repeated ticks. The 10 s threshold governs adapter availability for observation only. It grants no thermal admission. The source has only whole-second timestamps and no per-register times.

- For raw Good batches, use `stamp.mono_us - age_us` as the poll anchor. At evaluation, add the same-run monotonic delay since the stamp to the recorded age. The T0 live hub already ages its projection. Never add that delay twice or refresh a tick because another batch arrived.
- Compare only within the same boot, run and generation. Reject invalid timestamps, stale or absent values and lost identity. Preserve discontinuities, require advancing polls after a gap and rediscover after loss. In the restart check, ages spanned 0.775–1.865 s. The other recordings' timings appear above.
- The two complete private SM2 files use the T0 v1 envelope with `body.catalog` and `body.batches`. Keep each catalog with its recording. The private JSONL files are controller receipts. In the restart receipt, inspect `reply.Ok.Batch` when present, `discover.Err` on failed discovery, `health.Ok.Health` and the final `stop.Ok` and `exit`. The earlier 96-poll watch uses `sample.Ok.Batch`. Never synthesize a numeric sample for a discovery failure.

**GPU power-state limitation.** The Sentinel reader only copies shared memory. HWiNFO owns upstream hardware collection. Neither tape establishes that this collection leaves a sleeping GPU asleep. The RTX group `e0002000.0` contains temperature `01000000`, GPU Power `05000000`, GPU Core Load `07000000`, GPU Thermal Limit `01000040` and six performance-limit flags `0800000a`–`0800000f`. Across both tapes, all 12 SM2 thermal limits were 87 °C. All 61 companion First Light readings of NVML threshold index 3 were 89 °C. Keep those thresholds separate. These are local report IDs. They cannot certify PCI identity across boots, equivalence to a driver's slowdown ceiling or reason mask, or individual field freshness through sleep. No independent OEM or EC channel covering those requirements was verified. Keep the wake-sensitive path closed.

**Still unverified on hardware.** The owner exited the application normally. The real 12-hour non-Pro sharing cutoff and an actual producer freeze were not observed. Loss alone cannot identify licensing as the cause. Frozen and expired input responses remain fixture evidence. A natural expiry check requires independent session timing and owner confirmation of the UI state. Never alter clocks, force a freeze or automate renewal.

**Hosted Windows history.** On T8's pinned `138c703`, [one run](https://github.com/Kgray44/Astral-Forge/actions/runs/49399943868/job/152046702674) timed out on the PowerShell exit-code fixture before it could report Denied. [A subsequent run](https://github.com/Kgray44/Astral-Forge/actions/runs/49412146411/job/152090021913) passed all 22 tests at the same T2 pin. The cause is unresolved. The eight-second watchdog and failure expectations are unchanged.

## CPU thermal safety qualification · shadow only

**Decision. Retain every existing safeguard.** The AMD Enhanced combined Tctl/Tdie field qualifies for a publisher timing check. It cannot authorize a start, continue a workload, override a fault or replace any independent temperature, power or throttling check. The fixed 100 °C CPU Core report remains unresolved. No code in this evaluation changes First Light admission.

Phase 1 owns the independent watchdog. T8 and Phase 1 agreed to evaluate these candidate limits on the AERO with a 2 s publisher period. The [SM2 export rate](https://www.hwinfo.com/forum/threads/shared-memory-update-rate.10553/) follows the polling period. The header gives a whole-second global poll. It cannot prove when a particular CPU register was last read.

| Check | Rule |
|---|---|
| Identity | Match the boot-scoped AMD Enhanced device, provider and version, current statistic, original type 1, ID, name, °C unit, taxonomy and generation. Bind the host run. See [source validation](../../crates/hardware/src/thermal.rs) |
| Advancing tick | Require age at delivery strictly below 3 s, one period plus timestamp granularity. Include acquisition and queueing. Check the original SM2 header second and reported 2000 ms polling word on the live path |
| Silence | Expire at 5 s absolute age, two periods plus granularity, or an earlier source deadline. Check even without input. A repeat never advances the count or extends the deadline |
| Continuity | Require a seed plus four distinct forward updates. Reset on gaps, sequence skips or missed periods. Reject clock anomalies, invalid quality, conflicting repeats, bad health or loss. Rebind after loss and retain the prior tick to reject republication |
| Effect | Hold or warming means timing cannot be relied upon. Tracking describes the publisher only. No CPU temperature clearance in any state |

### Timing evidence

Within each contiguous generation, compare the previous poll anchor with the next batch stamp. Count only adjacent Good pairs, excluding the disconnected interval. The three duration columns count cases where the previous observation would have expired **before** the next stamp under a continuously applied timeout. They do not measure delivery latency.

| Private capture | Pairs | Max age at next stamp (s) | 3 s | 4 s | 5 s |
|---|---:|---:|---:|---:|---:|
| 2049 | 5 | 3.914 | 5 | 0 | 0 |
| 2054 | 5 | 4.097 | 3 | 3 | 0 |
| 2055 watch | 95 | 4.404 | 71 | 21 | 0 |
| Restart, generation 1 | 7 | 3.386 | 7 | 0 | 0 |
| Restart, generation 2 | 3 | 3.865 | 2 | 0 | 0 |
| Total | 115 | 4.404 | 88 | 24 | 0 |

All 120 Good observations were younger than 3 s at their batch stamps. Actual delivery times were absent. At nominal stamp time the two full catalog replays produced 2/6 and 0/6 Tracking, matching Phase 1. The four-second advance in the second tape broke continuity. The two smaller logs support timing analysis only.

The local Windows build passed formatting, Clippy, 31 tests and binary builds. In a separate injected pipe test, age 2.800 s plus 15 ms delivery warmed, then input silence ended the receiver 2.203 s after send. A 3.000 s input plus 16 ms delivery held immediately. These are synthetic receiver observations, with no workload or hardware stop-time claim.

### Recovery when the outage was not sampled

An access failure, a publisher time regression or an explicit Recover can interrupt observations without a Gone sample. In each case the same worker retains the highest invalidated SM2 poll and suppresses any report at or before it. A newer poll can resume with a gap. This protects current and summary readings returned by the adapter. A replacement process still needs the host to retain the previous poll. Denied, malformed and contended reads retain their distinct faults. They do not count as evidence of license expiration.

Three isolated regression tests reproduced Good values from old timestamps before this change. They exercise interruption followed by the same bytes, recovery after a simulated twelve-hour monotonic gap with a wall-clock correction, and a backward publisher tick followed by republication of the original tick. All require Stale with a null value until a forward poll. All 34 local Windows tests, formatting and Clippy with warnings denied passed after the fix. These tests change no system clock, vendor setting or application. They verify reader behavior only. The physical non-Pro cutoff and a real producer freeze remain unobserved.

### Timing sensitivity from the closed recordings

The owner selected offline review after the 23:41 ET preflight. Both session inventories agreed on 35 names. All 48 checks were below the 6,144 MiB available RAM minimum. First Light also observed a power hold and recent interaction. No HWiNFO start signal, reader or delivery measurement followed. Both leases were released.

Across the five generations above, subtract each Good age from 3 s and the previous tick's age at the next monotonic stamp from 5 s. Compare integer microseconds. Both smallest margins occurred at sequence 96 of the 20:55 watch. The new tick had 595,689 µs left. The previous tick had 595,605 µs left. At exactly that earlier deadline, the new arrival alone would pass the age check while prior continuity had expired. Check the old deadline first.

| Hypothetical delay from each batch stamp | New ticks at or beyond 3 s / 120 | Previous ticks at or beyond 5 s / 115 |
|---|---:|---:|
| 0 or 500 ms | 0 | 0 |
| 595.605 ms | 0 | 1 |
| 600 ms | 1 | 1 |
| 750 ms | 6 | 6 |
| 1,000 ms | 22 | 24 |

Count the two columns independently. Two four-second publisher steps in the 20:54 and 20:55 captures broke the warmup streak even with zero extra delay. Three pairs of adjacent readings showed unchanged CPU values across different polls. These observations cannot prove individual register freshness. The hypothetical delays do not reconstruct consumer arrival times or supply a thermal reaction budget.

### Safety limits still missing

[AMD lists 100 °C Tjmax](https://www.amd.com/en/products/processors/laptop/ryzen/ai-300-series/amd-ryzen-ai-7-350.html). This specification supplies no validated trip point for this application. [HWiNFO distinguishes CPU sensor aggregations](https://www.hwinfo.com/forum/threads/tctl-tdie-vs-tdie-which-should-i-be-referring-to.9808/). Do not substitute the zone limits or claim an exact die maximum. The 96-poll watch reached 91.375 °C and included a rise of 10.625 °C in one two-second step. That single increase exceeds the numerical difference between the observed peak and Tjmax. These occurred at different times and neither establishes a worst-case heating rate.

Before safety credit, establish the field refresh or a conservative lag bound, temperature uncertainty, an appropriate CPU limit and margin, and a worst-case response budget through acquisition, delivery, watchdog scheduling and actual cancellation. Resolve contradictory temperatures, preserve exclusive access, demonstrate live delivery and independent stop behavior, and obtain Phase 1 and T8 review. Retain separate power, GPU, zone, event, reserve and stop checks throughout.

## Before Sensors Status opened · 2026-12-14 UTC

**Earlier disposition** — SM2 `Unavailable`. No identified CPU temperature for admission. The earlier provider matrix below records a separate session with the cooling-pad monitor running.

T2 incorporated main `f9ca5c8` after T0 landed. Phase 1 stopped its trial and T8 reserved the next window. T2 held the cooperating qualification and low-level mutexes. MythCool and HwMonitor64 were absent from the process and service checks. No second dedicated monitoring application was found. OEM GCC, GPU Power Gear, Gproc and AMD platform services remained. AMDRyzenMasterDriverV32, cpuz165 and HWiNFO_214 were loaded before launch. HWiNFO_215 was also running on the final check. Loaded drivers alone cannot establish polling or prove exclusive access. T2 made no service or driver configuration changes and left protections, cooling and tuning intact.

Signed HWiNFO64 8.48-5990 ran in full mode with System Summary and Active Clock visible. The local setting `SensorsSM=1` was present. No SM2 mutex or readable map appeared. The passive worker returned Unavailable, with no denial. To activate, click **Sensors** on the toolbar, leave **Sensor Status** open and verify **Shared Memory Support** in main Settings. [Tray settings](https://www.hwinfo.com/forum/threads/shared-memory-cannot-be-turned-back-on-free-version-file-not-found.7617/) also work in Sensors-only mode. [Non-Pro sharing](https://www.hwinfo.com/licenses/) stops at 12 hours and requires manual re-enablement. No entitlement inferred from the installed build.

| Domain | Good / series exposed | What was verified |
|---|---:|---|
| HWiNFO across all domains | 0 / 0 discovered | Zero groups and zero reading IDs accessible. Actual catalog size and capabilities unknown |
| CPU | 0 SM2 | No Tctl/Tdie, separate die, core, CCD, SoC, effective clock, package or core power, PPT/TDC/EDC, throttling or electrical/thermal limits validated |
| Motherboard, cooling, memory, platform, GPU and storage | 0 SM2 | No board, DIMM, RPM, GPU hotspot, memory junction or drive mapping. Interface counts below remain inventory only |
| Windows battery class | 7 / 8 | One pack. All seven earlier values repeated. Temperature still unsupported. The new T0 battery tape replayed exactly |
| Native NVMe, earlier capture only | 64 / 78 | Two devices including raw mirrors. No direct drive queries for this follow-up |

Across the two independent native captures there are three devices, 86 series and 71 populated series. No new SM2 measurement was obtained. Neither the inventory nor empty discovery implies unsupported silicon. No cross-provider agreement score is justified. The ACPI high precision temperature is a Windows thermal zone in tenths of kelvin converted by Phase 1. During the initial diagnostic brackets it spanned 76.05–84.05 °C while the NVIDIA driver reported 61–62 °C. An ensuing admission check read 87.05 °C and 62 °C respectively. The zone exceeded the 83 °C start threshold. It remains unidentified. These are different domains, with no CPU series to pair. Keep both safeguards.

### Mapping policy

These are tested parser rules. Live coverage appears above. [A mobile Ryzen catalog example](https://www.hwinfo.com/forum/threads/prometheus-adapter-for-hwinfo-grafana-dashboard.6281/page-11), [CCD naming examples](https://www.hwinfo.com/forum/threads/quick-question-about-a-single-ccx-ryzen.6901/) and [an independent SM2 type enumeration](https://github.com/layer07/HWHash/blob/main/HWHash.cs) inform the fixtures. None guarantees a matching type, location or label on this processor.

| Provider report | Display and interpretation |
|---|---|
| Combined Tctl/Tdie, die average, numbered CCD Tdie, core, SoC | Preserve five separate Celsius quantities. The combined report cannot be split into two measurements. The provider's die average is a distinct current quantity with its own historical average. SoC and CCD rows do not establish a whole-package reading |
| Core and logical-thread effective clocks | Keep thread indices in the original labels. Distinguish thread, core and provider-wide average MHz. No inference from requested clocks |
| Package power, single-core power, core rail and SoC rail | Preserve each W report independently. Overlapping domains preclude summation |
| PPT, TDC and EDC | Preserve W or A reports separately from percentage-of-limit rows. Keep fast and slow PPT limits distinct. No derivation of a configured wattage or amperage from percentages |
| Thermal limit and throttling | A percentage is separate from HTC, CPU PROCHOT and external PROCHOT indicators. Retain the Yes/No unit and provider values. A historical maximum does not imply current throttling. Preserve fractional summary values without converting them to flags |

Use original typed SM2 fields only. A malformed group index, unknown location, unexpected type or mismatched unit leaves the reading vendor-local. Retain the statistic suffix and device identity even when two taxonomy strings match. A matching label never changes safety admission.

### Earlier fault and absence testing

The [T10 procedure](../../crates/hardware/README.md#t10-handoff-and-private-qualification) specifies exclusive access, private capture and recovery. Local Windows debug formatting, Clippy with warnings denied, 21 tests and all binaries passed. A synthetic local Windows map exercised missing mutex, good, frozen at the 10 s boundary, map loss with surviving mutex, republish in a new generation, shutdown signature and provider stop. Other tests cover wall clock jitter through the live hub, typed Ryzen rows and fractional throttle history. An expired session and producer exit can both remove the mapping. The synthetic test does not verify physical producer loss, reconnection or a real 12-hour expiration. Never renew sharing programmatically.

The private diagnostic receipts are `captures/pack2020.json` (battery), `captures/quiet2023.json` and `captures/quiet2030.json` (timing). Use the locked debug binaries and separate Phase 1 `lab.watch` pre/post checks with the machine lease, build check, AC, idle, temperature, power, fault, stop and reserve gates. For each start, time a fresh fixed leaf over Sentinel v1 stdio. Initialize, time Discover through decoding its response, sample all IDs on success, query Health and shut down. The leaf has a five-second watchdog. Use at least two seconds between SM2 attempts and five for battery. Three individually admitted absent-map requests took 140, 166 and 155 µs for discovery alone (mean 153.7, sample SD 13.1). From launch through health they took 221.0, 54.6 and 189.2 ms. Leaf peak working sets were 12,812–12,832 KiB. The last observation used 68306f2. The first two preceded the storage exclusion and poll projection changes. All failed at initial SM2 discovery, before any sample. One admitted battery read took 1.464 ms inside the worker, 2.227 ms with catalog IPC, 159.7 ms from launch through health. These are individual diagnostic observations only. A build interrupted the sequence. Later attempts encountered heat, active work or builds. No paired performance qualification or assertion of live SM2 overhead. A follow-up 60 s passive watch checked presence every two seconds and remained Unavailable. T2 released both mutexes at 20:31 UTC and notified T8 and Phase 1. HWiNFO remained open. Recheck external clearance before another session.

## Original discovery session

**Decision.** Use passive HWiNFO sharing when already available. Keep independent Windows storage and battery providers. Leave CPU thermal admission closed on the AERO X16. This machine returned no source-qualified CPU temperature in this session. Neither an ACPI zone nor an iGPU reading identifies a CPU die.

The T2 scope is a Sentinel v1 integration and local diagnostic. Main at intake was `5b12fe8`. The hardware implementation `1b02228` builds on T0 `0713d28`. Phase 1's millisecond batches, UI, PDH and NVML owners remain unchanged. The shipping collector still needs explicit T0 enrollment and owner acceptance.

## Compatibility and observed coverage

| Source or device | Local result | Interpretation and remaining qualification |
|---|---|---|
| Ryzen AI 7 350, family 1Ah model 60h stepping 0 | CPU identity observed via Win32_Processor and Windows processor identifier. No AMD monitoring SDK or uProf session | See AMD investigation below. No thermal headroom, throttling or effective-clock claims |
| HWiNFO64 8.48-5990 | Installed. No active SM2 map, including a 60 s passive watch. No HWiNFO launch | Synthetic legacy and extended records, including native mapping lifetime, validated. Live IDs, alias behavior, per-reading freshness and expiration still need a separate session |
| LibreHardwareMonitorLib | Absent at the approved location. MythCool had a running HwMonitor64 child. No concurrent engine started | Managed tree parser and worker failure paths tested separately. No physical library or driver claim |
| Radeon 860M, RTX 5070 Laptop, AMD NPU, 32 GB DDR5 and board sensors | Reference inventory in [First Light](first-light.md). T2 saw no independent chip, DIMM, board or rail readings | Preserve source-defined readings via SM2. Leave NVML, OS memory and GPU engine polling with existing providers. No NPU or board values inferred |
| Embedded controller and cooling | 1 ACPI thermal zone, 27 thermal cooling interfaces, 9 energy meters, 0 fan interfaces. Win32_Fan and Win32_TemperatureProbe empty, ACPI WMI denied, root/Hardware NumericSensor failed | Interface counts do not establish fan count, RPM, CPU attribution or watts. No verified OEM sensor API. T1 and Phase 1 own zone and energy counters. No direct EC, SMBus, I/O port or model-specific register reader |
| Battery | Windows battery-class tag, information and status queries succeeded, temperature unsupported | 76,088 mWh design, 59,439 mWh full, 59,408 mWh remaining, 17,405 mV, 134 cycles, power state 1 and signed rate 0 mW. WMI also returned 134 cycles and 59,439 mWh full. BatteryStaticData failed. No discharge trial |
| Two NVMe devices | Both Healthy via Get-PhysicalDisk. Both Get-StorageReliabilityCounter calls denied. Standard-user storage property queries returned both SMART logs | Independent of elevated CIM counters. Temperature-property fallback and non-NVMe hardware unverified |
| smartmontools | No smartctl on PATH. Optional offline ATA attribute importer | Preserves vendor strings, raw and normalized fields, thresholds and worst values. Synthetic JSON only. No device scan or live invocation |

The [battery status](https://learn.microsoft.com/en-us/windows/win32/power/battery-status-str) rate is signed. Capacity and rate use relative units when the driver requests them. Unknown sentinels and unsupported measurements remain null. [ACPI zone presence](https://learn.microsoft.com/en-us/windows-hardware/drivers/install/guid-device-thermal-zone) establishes a zone interface only.

### NVMe controller log 02h

Final supervised capture. PhysicalDrive numbers are temporary Windows labels. A hashed device key and boot anchor identify each source locally. Raw device identifiers stay out of evidence. Storage property queries request the 512-byte health page with asynchronous events retained, with zero data access on the device handle. No SMART command passthrough or disk workload. See [Windows protocol queries](https://learn.microsoft.com/en-us/windows/win32/fileio/working-with-nvme-devices) and [health log definitions](https://learn.microsoft.com/windows/win32/api/nvme/ns-nvme-nvme_health_info_log).

| Controller field | PhysicalDrive0 | PhysicalDrive1 |
|---|---:|---:|
| Composite temperature (K) | 309 | 310 |
| Additional sensors (K) | 328, 311 | unsupported |
| Critical warning mask | 0 | 0 |
| Spare / threshold (%) | 100 / 10 | 100 / 10 |
| Firmware life used (%) | 0 | 3 |
| Data units read | 81,173,866 | 292,601,077 |
| Data units written | 28,828,422 | 113,163,380 |
| Controller busy (min) | 1,739 | 4,735 |
| Power cycles | 7,262 | 36,884 |
| Power-on hours | 2,909 | 3,665 |
| Unsafe shutdown counter | 6,559 | 7,904 |
| Media errors | 0 | 0 |
| Error information log entries | 0 | 5,238 |
| Warning / critical temperature exposure (min) | 0 / 0 | 0 / 0 |

The large historical shutdown and error-log counts merit trend review. Controller counters do not identify an OS crash or establish media damage. No error-log contents were queried. Zero exposure does not establish threshold support. Each data unit represents a thousand 512-byte units, subject to NVMe rounding. The decoder also preserves host command totals, transition counts and thermal-management times. T0 v1 limits cumulative counts to 64 bits. The extra raw128 decimal field preserves every bit. Overflow invalidates the numeric projection. Never sum these two representations. Unsupported temperature slots remain null. Across both drives 64 of 78 series were populated, including 20 raw mirrors.

## AMD and sensor identity

AMD identifies [Krackan Point, FP8](https://www.amd.com/en/products/processors/laptop/ryzen/ai-300-series/amd-ryzen-ai-7-350.html). The [Ryzen Master Monitoring SDK](https://www.amd.com/en/developer/ryzen-master-monitoring-sdk.html) 3.1.1.5478 describes Windows 10/11 x64, a broad Ryzen/Threadripper family and one-second maximum polling frequency for GetCPUParameters. The [utility prerequisites](https://docs.amd.com/r/en-US/68886-ryzen-master-user-guide/Prerequisites) are separate from SDK support. Neither establishes this mobile SKU's eligibility. Treat SDK support as unconfirmed, with no automatic installation or load. No driver or BIOS workaround.

| Quantity | Supported investigation path | Local disposition |
|---|---|---|
| CPU thermal, per-core effective frequency, core and package power | [AMD uProf metrics](https://docs.amd.com/r/en-US/57368-uProf-user-guide/Metrics?contentId=S44Q3KhWg06QdhN55P00Hg) list 1Ah 60h–63h. Package temperature references Tctl, frequency is period-effective, power is estimated | Family match. Individual counters and Windows driver access unverified. uProf would require separate approved profiling |
| Temperature, voltage, average core voltage, PPT, TDC, EDC, effective speed, memory and fabric clocks and timings | Documented SDK functions above. Passive typed SM2 rows when exported | Unavailable this session. No mapping from requested VID to physical voltage, clock request to achieved rate or percent of a limit to amperes |
| SoC/core power, current rails, SVI estimates, thermal and power throttling flags | Preserve explicit vendor rows, source locations and units. [ADLX system metrics](https://gpuopen.com/manuals/adlx/adlx-sdk-references/adlx-interfaces/performance-monitoring/iadlxsystemmetrics/) alone do not identify a CPU die temperature | No usable readings here. Do not infer from platform meters, zone flags or GPU limits |

[Mapping rules](../../crates/hardware/src/semantics.rs) distinguish die, package, individual cores, combined Tctl/Tdie, die average, firmware zones, GPU core, hotspot and memory junction. Physical rail voltage, estimates and requests remain separate, as do platform and package power. SM2 classification needs typed data, original group, label and unit. Libre additionally checks hardware and sensor IDs for its AMD combined reading. Only report-level tags are assigned. These rows stay Unspecified for cross-source arbitration. A user alias, matching name, correlated trend or sensor number alone is insufficient. Leave unknown rows provider-local. Summaries have their own IDs and the provider's reset window.

## Provider licenses and version policy

- The installed HWiNFO manual, sections 11–13, describes external sensor access. The [interface forum](https://www.hwinfo.com/forum/forums/shared-memory-interface.13/), [version history](https://www.hwinfo.com/version-history/), [legacy reader](https://github.com/kallex/PromDapterHWiNFO/blob/master/HWiNFODataProvider/HWiNFOProvider.cs) and [extended layout observation](https://github.com/dranben/karen-hud/blob/main/docs/hwinfo-shared-memory.md) informed the parser. The full vendor header was unavailable for independent review. Only SM2 version 2 with tested revision/stride pairs is accepted. Tests cover a 44-byte common prefix, 48-byte extended header, 264/316 and 392/460-byte records, little-endian HWiS, ANSI originals and UTF-8 units. The additional polling word is diagnostic only. No promise of forward compatibility.
- [HWiNFO licensing](https://www.hwinfo.com/licenses/) and [license terms](https://www.hwinfo.com/files/license.pdf) require manual re-enablement after the non-Pro 12-hour sharing period. Never automate renewal. Personal use and commercial use have different rights. Commercial use beyond evaluation needs appropriate Engineer or Corporate rights. No embedding or bundling approval assumed. The [SDK is separately licensed](https://www.hwinfo.com/forum/threads/sdk.10694/). Ship no vendor software, headers or keys.
- [LibreHardwareMonitor 0.9.6](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/releases/tag/v0.9.6) has a [net472 build](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/v0.9.6/LibreHardwareMonitorLib/LibreHardwareMonitorLib.csproj). This worker targets Windows PowerShell 5.1. [Computer](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/v0.9.6/LibreHardwareMonitorLib/Hardware/Computer.cs) opens only selected groups here. [AMD CPU implementation](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/v0.9.6/LibreHardwareMonitorLib/Hardware/Cpu/Amd17Cpu.cs) can depend on privileged driver access including PawnIO. Some sensors may remain absent. No driver provisioning. [Memory group](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/v0.9.6/LibreHardwareMonitorLib/Hardware/Memory/MemoryGroup.cs) can enumerate SMBuses, so it stays disabled along with motherboard, controller, storage, GPU, PSU and network groups. Keep CPU and battery enumeration recursive. If distributing covered files, preserve notices and make covered source and modifications available per [MPL 2.0](https://www.mozilla.org/en-US/MPL/2.0/FAQ/). Review third-party and driver terms separately.
- No AMD binaries or commercial SDK redistribution. Review each applicable agreement before provisioning. [smartctl](https://www.smartmontools.org/static/doxygen/smartctl_8cpp_source.html) is GPL-2.0-or-later. Avoid redistribution and simultaneous polling by importing user-generated data only. No vendor source or binary is included.

## Safety, validation and cost

One T0 governor admits sources before discovery. Libre requires LowLevel approval and external clearance, shares exclusive keys with SM2 and storage, uses named locks, checks the map and known processes and runs a managed child with an 8 s deadline. Other native queries use T0 leaf workers with 6 s deadlines. No privilege prompt or settings change. The process checks cannot prevent a new external engine starting during a read. Never run a competing engine merely to compare values. Compare passive observations only after the host resolves the same device, kind, class, unit, exact semantics, freshness and permitted time skew through T0 selection. No physical equivalence certified here.

SM2 opens the existing mutex, waits at most 50 ms, copies bounded views under ownership and drops the mapping before releasing the lock. Discovery retries do not create mappings. The global poll timestamp cannot prove every sensor was refreshed. Missing mappings after a live session may mean shutdown, disabled sharing or expiration. Frozen polls go stale, future times are rejected beyond the clock allowance and disconnected values become null. A changed catalog or reconnect requires rediscovery. The watch never substitutes a zone or carries a good value across loss. T0 limits frames to 8 MiB and catalogs to 8,192 series (2,048 SM2 readings with four fields each). Oversize and ambiguous duplicate identities fail explicitly.

Cargo 1.99.1 debug, Windows 11 AERO X16, standard user. [Validation commands](../../crates/hardware/README.md). Eighteen tests cover contract records, recorded battery replay, scoped synthetic Windows maps, malformed sections, reordered IDs, resource ceilings, nulls and fault recovery, typed semantics, admission and revocation, process cancellation and cleanup. On the laptop the diagnostic recorded and replayed both real snapshots in separate in-memory hubs. Private final console capture `captures/t2-192847.txt`, SHA-256 `4E83378AEDFCE463BB9B51C0A76F6036E66FC901D74CAADA1859BD71E4DF0C7D`. Earlier smoke `captures/t2-192454.txt` used T0 776730f. No private trace committed.

| Two diagnostic observations, earlier / final | Battery | Storage |
|---|---:|---:|
| Read and catalog validation (ms) | 1.203 / 1.457 | 6.098 / 7.278 |
| Through health response including startup (ms) | 222.213 / 205.272 | 197.797 / 220.560 |
| Child CPU through health request (ms, coarse) | 31 / 46 | 15 / 46 |
| Child peak working set (KiB) | 13,108 / 13,136 | 13,272 / 13,292 |
| Final in-memory replay bytes | 7,016 | 66,671 |

These are diagnostic costs under background activity. CPU and working set exclude the host, end-of-process work and inactive optional engines. No matched performance qualification amid concurrent builds. No stress, cooling calibration, tuning or safety approval. ReserveGuard checked the two 30 GiB floors before writers. Monitoring cannot constrain external applications, cloud tasks or already-running unaware processes.

Three further runs of the debug diagnostic without replay checked for local builds and benchmarks before, during and after each run. Space runs at least 31 seconds apart. A busy third slot was skipped, then repeated after the build cleared. Battery reads took 0.909, 1.121 and 0.861 ms (mean 0.964, sample SD 0.138). Storage took 5.358, 97.137 and 5.574 ms (mean 36.023, sample SD 52.926). Elapsed times including startup through health were 46.618, 53.674 and 40.163 ms for battery and 53.916, 154.478 and 53.057 ms for storage. Local captures are cost-193105-1.txt, cost-193105-2.txt and cost-193224-1.txt. The variation argues for keeping these reads off the rendering path. Three starts cannot establish sustained overhead.

**Original follow-up plan.** Check the CPU across multiple SM2 polls, producer exit and manual restart. See the live session above for results. Separately test an approved Libre setup with competing engines absent. Keep external validation separate from CI. Verify sustained overhead in a quiet window before default enrollment.
