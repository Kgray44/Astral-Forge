# T8 · December 15 cost and admission review

The [acceptance matrix](../../qualification/acceptance.json) records the repository snapshot. The [original lab report](qualification-t8.md) and [delivery study](qualification-t8-delivery.json) keep their original pins. No physical benchmark or integrated qualification pass was issued in this review.

## Reconciliation

Main at `99ff726` contains the independent Echo reader from #26 and the overview from #29. #3 and #16 remain separate drafts. #9 closed without merge. Explorer has a working path in the integrated branch. #23 at `2e9ee19` contains #19, #21 and #27 by ancestry, and scoped T2 and T3 trees from `43db9c6` and `7db0855`. Those imports do not make #7 and #8 merged PRs. #28 at `3deef43` adds a prior-session path and provider changes on top of #23. The matrix tracks follow-ups separately from original provider PRs. A later stage needs fresh hashes.

* [T2 Windows regression](https://github.com/Kgray44/Astral-Forge/commit/43db9c66b2f801ddd0aa98c8c87f7d6276481091) at job 152274157694 covers 34 checks, including stale ticks across denial and recovery. The compatibility stack advances only hardware to this revision. This leaves other source pins, dependency locks and earlier measured results unchanged. Physical loss and restart evidence remains at `c16b582`.
* [Combined Windows validation](https://github.com/Kgray44/Astral-Forge/actions/runs/49473266006/job/152298613545) includes recorded T6 process cycles, synthetic vendor imports and the paired graphics fixture. The anonymous public set is six inputs, 20 batches, 24 observations and two nulls. Separately, eight historical private inputs reached Echo reopen and Explorer with 141 batches, 10,502 observations and 590 nulls. The queued writer tests reuse three of these inputs. No private or licensed artifacts belong in CI.
* The separately staged public and licensed Standard variants at `2e9ee19` used seven images each, six versus nine frontend inputs, and 13 controller hashes. At `6f6e58c` the licensed input list additionally pinned the Tauri configuration. Both licensed builds were used interactively. The owner accepted the visual direction. This does not cover later revisions, timing, service access, or full system acceptance.

## Archived Phase 0 and hosted native measurements

Phase 0 private First Light file digest `1774eccfc429ab6bb8b214b1e979fb5abe03f56bd11da290077d09ac2e18e59c`, 15 ordered rows. Each row below summarizes three six-second observations. Headless 1440 × 900, 1 Hz live input, harness and browser included. The earlier prototype at digest `b70e41b3089fb96079d5bf04647fba91a013d6e4871d432b1f4a62605901c2e4` used a different renderer. Keep it separate.

| Phase 0 | Normalized tree CPU % mean ± sample SD | RSS MiB mean |
| --- | ---: | ---: |
| Sleep | 0.021 ± 0.009 | 64.47 |
| Collector | 0.027 ± 0.009 | 64.53 |
| Spatial | 2.889 ± 0.225 | 704.83 |
| Flat | 1.433 ± 0.292 | 693.27 |
| Unfocused tab | 0.335 ± 0.038 | 703.90 |

The background tab reported hidden=false with no canvas. It establishes neither a minimized native window nor a closed or paused collector. Callback timing cannot establish scan-out pacing.

[Hosted Windows desktop at 6f6e58c](https://github.com/Kgray44/Astral-Forge/actions/runs/49551724842/job/152567486111) passed the existing `qualification/hosted_windows.py` reducer on 18 complete six-second windows. The three emulated minimized arms acknowledged suspension before measurement after 55, 55 and 56 ms. Collector saved 27 and desktop saved 85, zero reported drops or desktop faults.

| Hosted arm | Normalized tree CPU % mean ± sample SD | RSS MiB mean ± sample SD |
| --- | ---: | ---: |
| Baseline | 0.000 ± 0.000 | 0.00 ± 0.00 |
| Collector | 0.108 ± 0.075 | 20.51 ± 0.16 |
| Spatial | 8.838 ± 6.278 | 493.25 ± 13.11 |
| Flat | 1.171 ± 0.195 | 467.27 ± 18.77 |
| Minimized | 1.279 ± 0.188 | 465.56 ± 10.12 |
| Window closed | 0.130 ± 0.130 | 47.62 ± 0.09 |

Spatial CPU varies considerably. No subtraction, speedup or energy claim between the two tables. They differ in host, observer, renderer and workload. Window closure leaves the native tray running. Paused requires a separate acknowledgment.

## Physical admission and incomplete evidence

Only one external sensor engine may own the low-level path. Keep the direct collection duration test at 600 ms, independently from publisher freshness. The identity-confirmed RTX handle belongs to the synchronous path. The unidentified ACPI zone remains a veto and cannot identify a CPU die. HWiNFO SM2's Tctl/Tdie is a combined report, with two suspect fixed readings excluded. The 3 s advancing receipt and 5 s silence limits with seed plus four fresh advances are shadow checks only. The old recordings lack consumer timestamps. The observed 10.625 °C rise over two seconds cannot establish a bound. To replace an existing veto requires verified per-field behavior through loss, an independent reference, limits for the identified sensor, and sufficient margin through detection and cancellation. No non-waking GPU safety source or independent power measurement is available.

On AERO the restricted T5 service was stopped before and after review. No UAC or persistent settings change in these windows. The first service preflight stopped at 88.05 °C on the unidentified zone before dispatch. Retain the denial. The next window used five consecutive strict pre-review checks plus postapproval admission and per-window supervision.

| Profile | Active µs | Decoded | Outcome |
| --- | ---: | ---: | --- |
| Scheduling | 257629 | 22167 | Observed |
| Interrupts | 1997621 | 3145 | Observed |
| Faults | 256994 | 20413 | Incomplete, 1004 dropped |
| FrameContext | 259825 | 30955 | Observed |
| DiskRequests | 1997595 | 221 | Observed |

T8 reviewed private report digest `12db42f666c9f7470ad243f543ca159d61dec5c15bfb3d59db2a2b669a020312` and status digest `686e4c8bdbb69862ac3a9b4c06285f018f8a20de04c95b1b89a61b1c8093da4a`. On Faults the stop threshold was 131072 raw callbacks. Counting through drain gave 150945 callbacks, including unselected traffic. There were no reported Windows event or buffer losses. The matching local drops invalidate that profile. All five reported restoration and clear sessions. A controller disconnect after the final acknowledgment caused exit 1. The supervisor mock reproduced the early pipe closure. Keep the interrupted sequence out of timing and overall pass counts. The four individually observed profiles add to earlier Lifecycle, Disk, Network and File functional evidence. Lifecycle, Disk and File exceeded two seconds. A source patch was reported before the newer dwell. None of these windows is a quiet baseline.

The separate Faults-only preflight stopped before acknowledgment or service start at 39.199% CPU against the 35% start limit. The empty output and private status digest `fa15bdf1ac927807d5f992ce7457c5c54f4f1329b91aa8f2f63d9c2f39688304` remain excluded. The first external inventory failed. The subsequent T5 cleanup check and T8 independent inventory both succeeded. At 09:23:58 ET the service was stopped with PID 0, both exit codes zero, no competing named mutexes, owned workers or conflicting visible sessions.

## Matched cost procedure

1. Use one approved, bounded controller on one boot. Verify the exact package, AC, both reserves with allocation estimates, external owners and trace inventory. Hold Qualification before preflight through cleanup, LowLevel for the one safety reader, and T0 admission throughout use. Stop on failed review, veto, conflict, cancellation, timeout or loss. A lease alone grants no access. Keep unrelated builds, trace tools and other windows out.
2. Fix the host, driver and power state, display, sampling plan, history limits, catalog, active subscriptions and workload. Test passive, standard, engineering, benchmark and diagnostic separately where supported. Compare only like UI states on matching implementations. Legacy Phase 0 has no native tray or pause control. Report unmatched arms independently. Use an identical external observer in each arm, and measure its own idle cost separately.
3. Call `qualification.cost_windows.observe` on the already supervised app process. Supply a process with the Windows psutil interface, the logical CPU count, a positive supervisor check and an independent state reader. The reader returns a fresh arm ID, mode, native window state, motion suspension and acquisition pause as a tuple. Verify actual focus, renderer acknowledgment and acquisition in the controller. Use the precise combinations in `STATES`. Never synthesize a state from the requested action. Supply a bounded private `retain` callback to save partial timestamps and points on interruptions. Keep the watchdog running independently.
4. Settle for 10 seconds, measure for 20 seconds, observe every 250 ms. Retain actual monotonic times. Reject a gap above 500 ms, delayed final acknowledgment, changed process membership, counter resets and state transitions. Short-lived children between polls can be missed. Verify the supervised job's lifetime separately. Normalize CPU by measured elapsed time and logical CPUs. Report endpoint RSS and handle count, and whole-tree I/O write bytes including non-disk writes. Disk growth, queue and database latency, displayed frame intervals, battery energy and wakes require independent instrumentation. Missing stays null.
5. Attach each returned `observation` to its private [paired controller receipt](../../qualification/README.md) after shutdown and verified cleanup. Bind the measured endpoints to `window_us`, use distinct arm IDs and receipt hashes and record all busy intervals including late reports. Run at least three matched pairs in AB, BA, AB order only within an approved single-session budget. If the watchdog budget is too short, report blocked. Do not concatenate separate leases or lengthen a watchdog. Keep the separately scoped T4 presentation study distinct.
6. Run `python -B qualification/cost_windows.py <private-receipts.json>` offline. The reducer checks time coverage, recomputes metrics and uses T8's existing isolation and sample SD rules. The supervisor is responsible for digest custody and truthful safety receipts. No arm is authorized by this reducer.

For the next separately admitted Dashboard journey preserve the exact selected Live point and displayed time, value, unit and quality privately. Verify committed Echo data, complete tray exit and a new PID and run. On the same store select the original boot and run explicitly under Prior session. Require a unique untruncated match of provider, version, device anchor, descriptor, generation, sequence, gap, original receipt clocks and typed sample. Compare the projected point at receipt UTC minus age. The earlier Signals capture and synthetic reader tests cannot supply this missing Dashboard proof.
