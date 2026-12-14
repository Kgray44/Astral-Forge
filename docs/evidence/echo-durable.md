# Echo T7 · Durable history under mixed load

This is the schema 2 baseline. The [schema 3 follow-up](echo-retention.md) revisits reader contention, storage growth and recovery before T10 adoption.

**2026-12-14 · Hosted synthetic qualification.** Across two runs, all six paced minutes met all 60 one-second deadlines with zero rejected or dropped samples. Two reader calls timed out during the second 10,000-series minute. At 10,000 active slots, Echo committed 188,936 observations, kept 112,186 raw or event observations and produced 49,100 summaries. The longest paced maintenance step at this size took 325 ms in the first run and 457 ms in the repeat. Keep maintenance on the storage lane and bound reader work. The [T10 handoff](../design/echo-t7.md#t10-storage-handoff) preserves one history authority.

## Repeatability and T10 limits

The tables below describe [run A](https://github.com/Kgray44/Astral-Forge/actions/runs/49386327446). [Run B](https://github.com/Kgray44/Astral-Forge/actions/runs/49387339340) repeated the same Echo and Sentinel code after the ETW main update, at [05b6390](https://github.com/Kgray44/Astral-Forge/commit/05b6390bd8e5407b0291b7be29afee47bc2bba51) with PR merge tree `169f02d73c3f3a2e98b9c4d11467cdb5b8486966`. It used the same toolchain and four logical processors. The two smaller cases ran on Linux 7.0.0-1018-aws and the largest on 7.0.0-1020-azure. Compare the [repeat receipts](echo-durable-repeat.jsonl) with [run A](echo-durable.jsonl). All 30 matched cases agreed on traffic counts and sizes. All 21 file cases per run agreed on the before-expiry and final database layouts, retained counts and recovered history checks. The pressure responses matched.

| Active | Repeat unpaced zlib samples/s, median (range) | Paced history p50 / p95 / p99 ms | Paced analytics p50 / p95 / p99 ms | Paced timeouts / attempts |
|---:|---:|---:|---:|---:|
| 1,000 | 18,660 (18,471–18,722) | 1.049 / 1.135 / 1.552 | 1.112 / 1.209 / 1.730 | 0 / 4,461 |
| 5,000 | 29,149 (28,926–29,221) | 1.038 / 1.097 / 1.528 | 1.091 / 1.271 / 1.712 | 0 / 4,462 |
| 10,000 | 21,478 (18,815–22,730) | 1.250 / 1.757 / 19.540 | 1.296 / 1.885 / 19.641 | 2 / 4,297 |

At 10,000 in run B, one history and one analytics call hit the SQLite busy limit during paced traffic. Unpaced trials at that size additionally saw seven plain and six zlib timeouts. The longest paced tick took 921 ms, including maintenance. Reopen reached 93.18 ms in one unpaced zlib case. Keep the 250 ms busy limit, show stale or unavailable history on timeout, cancel superseded queries and retry only within a bounded view deadline. Keep capture independent of reads. These measurements support staged T10 integration with pressure reporting. They do not establish a latency guarantee or justify enabling every discovered lane.

## Run A throughput and contention

The first two columns of rates give medians (range) over three maximum-speed replays per codec. The last columns describe one paced zlib minute per size, including retention and two simultaneous query loops. Success means a completed SQLite FULL commit. Rates count individual observations, including explicit nulls.

| Active | Plain samples/s | Zlib samples/s | Paced samples/s | Paced tick p95 / max ms | Slowest ETW burst tick ms |
|---:|---:|---:|---:|---:|---:|
| 1,000 | 15,233 (14,033–15,941) | 18,232 (17,109–18,382) | 789 | 128 / 147 | 113 |
| 5,000 | 20,322 (19,449–20,496) | 22,018 (21,982–22,187) | 1,749 | 327 / 474 | 109 |
| 10,000 | 35,577 (35,240–36,019) | 35,258 (34,932–35,437) | 3,149 | 460 / 652 | 105 |

Each paced run has 5,660 frames, 856 ingestion commits, 4,736 events and 2,269 frames processed for raw expiry. The three null counts are 336, 1,732 and 3,402. In the last two ten-second windows at 10,000, the writer sustained 3,153 samples/s in each. A minute of batched inputs cannot establish continuous multi-day capacity.

Two independent read-only connections issue up to three seconds of system history or compute one gauge's rolling 95th percentile. The threads pause 23 and 29 ms between calls respectively. Nearest-rank latencies below are milliseconds for successful paced calls. Timeouts are separate. The analytics number includes fetching, validating, decoding and computing.

| Active | History n | History p50 / p95 / p99 | Analytics n | Analytics p50 / p95 / p99 | Unpaced plain timeouts / attempts |
|---:|---:|---:|---:|---:|---:|
| 1,000 | 2,496 | 0.821 / 1.120 / 2.210 | 1,990 | 0.891 / 1.098 / 5.318 | 4 / 434 |
| 5,000 | 2,459 | 1.131 / 1.239 / 4.366 | 1,971 | 1.159 / 1.327 / 4.303 | 2 / 832 |
| 10,000 | 2,479 | 1.045 / 1.340 / 1.514 | 1,981 | 1.098 / 1.245 / 2.284 | 0 / 1,137 |

At 10,000, 101 paced reads started during ingestion, 295 during maintenance and 218 while another read was in progress. These overlap counts can intersect. No unpaced zlib read timed out in this run. Contention still matters. The worst per-trial history p95 for unpaced zlib at 1,000 was 79.266 ms. No dashboard rendering or broad catalog search is timed.

An [earlier run at a176770](https://github.com/Kgray44/Astral-Forge/actions/runs/49385238288) with the 2 MiB writer target recorded six paced reader timeouts in total at 5,000 and twelve at 10,000, with one late tick at 10,000. The revised study sets a 12 MiB writer target, reuses the retention compressor workspace and projects tracks from validated catalog metadata. The busy timeout stays 250 ms and FULL durability remains enabled. These are combined changes on different hosted machines. The comparison cannot isolate any one cause.

## File cost and compression

Medians over the three unpaced pairs. At second 35 all input samples are still present. Divide actual main-file length by their count, including catalog, index and reusable pages in the numerator. At second 60 the denominator counts only remaining raw and event samples while the file also contains summaries. The two ratios address different retention states.

| Active | Plain B/sample at 35 s | Zlib B/sample at 35 s | Zlib B/remaining sample at 60 s | Frame compression | Final file reduction |
|---:|---:|---:|---:|---:|---:|
| 1,000 | 970.73 | 72.51 | 159.90 | 3.21× | 87.49% |
| 5,000 | 495.48 | 37.97 | 186.69 | 4.93× | 74.19% |
| 10,000 | 321.53 | 25.69 | 184.98 | 6.63× | 65.71% |

Frame compression divides retained frame JSON bytes by actual framed blob lengths. Both codecs use the same zlib summary representation. Catalog JSON across ten epochs compresses from 26,670,626 bytes to 809,235 bytes for seed 17. Repeated synthetic strings benefit compression. File reduction is the median of paired (1 − zlib bytes / plain bytes). The raw ratios include repeated catalog costs and should not be multiplied by sample rate to predict a full retention horizon.

Paced main-file growth in KiB from an initial 48 KiB. The observer samples lengths about every 3 ms, so a transient peak can be higher. SQLite uses DELETE rollback journaling. WAL and SHM measured zero throughout. The arrays in the receipts give database, journal, WAL and SHM bytes in that order.

| Active | 10 s | 20 s | 30 s | 40 s | 50 s | 60 s | Sampled journal peak B | Remaining samples | Summary rows |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1,000 | 712 | 1,116 | 1,772 | 2,716 | 3,700 | 4,620 | 1,112,696 | 29,586 | 4,800 |
| 5,000 | 800 | 1,292 | 2,036 | 5,508 | 7,992 | 11,520 | 5,023,808 | 63,186 | 24,600 |
| 10,000 | 940 | 1,572 | 2,456 | 9,092 | 13,524 | 20,232 | 6,053,912 | 112,186 | 49,100 |

At 10,000 the paced file grew from 2,822,144 bytes at 35 s to 20,717,568 bytes at 60 s. Summary blobs alone occupy 10,038,792 bytes. A third task generation also entered the file. Sparse series and two summary widths can increase storage during expiry. Keep the active set selective and measure both tiers before promising days of retention. A 128 MiB default cap is a stop limit. It cannot guarantee seven days.

## Process cost and recovery

Paced values. CPU seconds use the process clock across all threads. The extra core fraction subtracts the matched generator and digest CPU time, then divides by wall seconds. Extra peak RSS is the difference between process high-water marks in separate runs, an estimate that includes SQLite, queue, reader, observer and allocation effects. It cannot isolate heap ownership. The control omits pacing, I/O and queries. The receipts also include three controls per size for independent unpaced comparisons.

| Active | CPU s | Extra cores | Peak / extra RSS MiB | Charged write B | Write / input B | Reopen ms |
|---:|---:|---:|---:|---:|---:|---:|
| 1,000 | 5.93 | 0.097 | 74.2 / 47.6 | 112,635,904 | 15.32× | 4.023 |
| 5,000 | 8.93 | 0.147 | 70.8 / 44.3 | 154,849,280 | 10.53× | 10.397 |
| 10,000 | 10.35 | 0.170 | 81.2 / 54.7 | 223,899,648 | 8.81× | 14.909 |

Write amplification divides Linux `/proc/self/io` write_bytes by incoming uncompressed frame JSON bytes. Charges include catalogs, indexes, commits, rollback journaling and maintenance. The denominator excludes catalogs. These are operating-system accounting figures and cannot establish NAND wear. Queue occupancy peaked below 5 MiB serialized. Each paced trial spent 1.03, 2.76 or 3.99 seconds in maintenance respectively.

- **Interruption.** In all 21 file cases a child process exited with code 23 after replacing a committed frame in an uncommitted transaction. Each left a 13,832-byte hot journal. Open plus quick-check across cases took 3.774–23.352 ms. Verification then paged every remaining frame, checked per-stream counts and CRCs against independent input digests, checked catalog CRCs, three identities per task family and the core series observation totals and extrema presence at both widths. This tests process interruption, with no power-cut or torn-device claim.
- **Pressure.** Each paced trial also used a separate disposable 4 MiB file. Revoking the test lease refused writes and maintenance. After resumption, adding generations reached `Exhausted` at 3,751,936 bytes with the first 20 frames intact after reopen. A one-item queue rejected and counted 150 samples. The main workload did not intentionally fill a drive or exhaust RAM. Deterministic tests additionally check both owner floors, target reserve, equality, overflow, cancellation, group rollback and stale cache eviction.
- **Limits.** This qualifies the file API and the synthetic profile for T10 evaluation. A real Windows producer, full desktop path, sustained long-horizon retention, device-side write cost, physical qualification and owner acceptance remain open. No physical lease was acquired and no collector settings changed.

## Method and reproduction

[Source 39c3f56](https://github.com/Kgray44/Astral-Forge/commit/39c3f56f7d886959d4de5556bbd03ad77f3035b0) on main `f9ca5c8` · [Hosted run](https://github.com/Kgray44/Astral-Forge/actions/runs/49386327446) · [Workflow](../../.github/workflows/echo-durable.yml) · [Driver](../../crates/echo/examples/durable.rs) · [Sanitized receipts](echo-durable.jsonl)

The tested PR merge tree was `c2d2667ad2041f9abce81e4fa66c5434730fd4c8`. Ubuntu 26.04.1 image 20261129.15.1, x86-64, four logical processors, rustc and Cargo 1.100.1. The 1,000 and 5,000 jobs used Linux 7.0.0-1020-azure and the 10,000 job used 7.0.0-1018-aws. Compare matched arms within a size. Differences across sizes also include runner differences. The [standard jobs](https://github.com/Kgray44/Astral-Forge/actions/runs/49386327425) checked formatting, Clippy, tests and the original synthetic comparison on Windows and Ubuntu.

Run **Echo durable history** with workflow dispatch on a hosted Ubuntu runner. Each size gets an independent job, locked release build and fresh process per case. Each process prints one JSON line. From the repository root, verify the committed lines without running any benchmark.

```sh
python3 crates/echo/examples/durable/verify.py docs/evidence/echo-durable.jsonl
python3 crates/echo/examples/durable/verify.py docs/evidence/echo-durable-repeat.jsonl
```

The [generator](../../crates/echo/examples/durable/workload.rs) borrows scale from [T1's sequential discovery](https://github.com/Kgray44/Astral-Forge/blob/32f471b54c32ebeff6faa56535ee6d37034bb107/docs/evidence/windows-native.md). Its 18,011 counters came from separate snapshots. Here 1,656 system, 1,245 GPU, 6,920 process and 8,190 thread descriptors coexist with two event descriptors. Synthetic names, anchors, values and timings contain no private recordings. Each catalog fits Sentinel v1 limits. This exercises storage via `Inbox::offer` and `Store::append`. It bypasses provider acquisition, live Hub dispatch, IPC, scheduler admission and UI.

| Active slots | System | GPU | Process | Thread | Events |
|---:|---:|---:|---:|---:|---:|
| 1,000 | 150 | 48 | 400 | 400 | 2 |
| 5,000 | 150 | 248 | 2,300 | 2,300 | 2 |
| 10,000 | 150 | 748 | 4,550 | 4,550 | 2 |

- Each simulated minute has 10 Hz on 32 system lanes, 5 Hz on 16 GPU lanes, 1 Hz on remaining system/GPU lanes and 0.2 Hz per task counter. Active counts include scheduled slots that return explicit quality-only observations. Each task catalog changes at seconds 21 and 41. One in eight task anchors reuses a numeric ID with new creation ticks. Denied and gone readings stay null. Three task generations plus the four static providers give ten distinct streams.
- Graphics events arrive at 60/s. Synthetic ETW events vary from 8–12/s, rising to 144 at seconds 15, 30, 45 and 60. Each burst includes 219 total frames. Each tick queues one provider's second of data at a time and flushes in groups of up to eight. The paced case sleeps to absolute one-second deadlines. This models batched delivery, with no claim about individual event-to-disk delay or independent producer backpressure.
- Each seed (17–19) has a generator and digest control, then plain and zlib file cases in alternating order. The paced zlib pass repeats seed 17. Wall time includes generation, digest work, enqueue, FULL commits, expiry, overlap with two readers and instrumentation. Recovery and pressure probes follow timing. Unpaced rates describe finite replays of one minute of traffic. Each receipt gives six ten-second rates. Hosted VM variability and three pairs limit generalization.
- Each trial uses a new private scratch directory, 192 MiB SQLite cap, 584 MiB reservation, 2 GiB volume floor, 16 MiB / 192-item queue, 12 MiB writer cache target and two 2 MiB reader targets. Raw expiry after 35 seconds forces 25 seconds of input through both summary widths during ingestion. Each step processes at most 32 raw frames, 8 MiB and 8,192 samples. Bound each tick to 32 calls. Files are removed after verification. Failed cases remain only on ephemeral runners. Per-tick stops check 512 MiB process peak RSS, 2 GiB charged writes and 135 seconds. These sampled limits can overshoot by one tick. The workflow adds a 150-second process timeout with a five-second kill grace and a 22-minute job limit.
