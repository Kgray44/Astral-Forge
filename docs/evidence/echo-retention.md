# Echo T7 · Reader contention and retention

**2026-12-14 · Hosted synthetic qualification for T10.** In the same-runner comparison at 10,000 active series, the previous implementation timed out on 50 of 5,462 read attempts. The revised implementation completed all 4,998. The paced database was 67.0% smaller. Both versions preserved all 49,100 logical summaries and returned the same full summary checksum. No configured retention window, sampling rate, input count, quality state or query timeout changed between arms.

## What failed and what changed

A rollback-journal writer can exclude readers during dirty-page spills and commit. Increasing the writer cache reduced the frequency without eliminating the problem. Separately, the previous format updated one indexed summary record per metric, bucket and width for each expired observation. That repeated metadata, compression and index work. The [short-retry experiment](https://github.com/Kgray44/Astral-Forge/actions/runs/49395027843/job/152029159830) still saw seven timeouts on one slower runner at 1,000 slots, including five during paced traffic. That implementation was discarded.

- The first independent reader now requests a writer-authorized switch to WAL. Readers get snapshots during writes. Standalone writers still use DELETE. Both modes use FULL synchronization and a 250 ms busy limit. A 256-page automatic checkpoint and 1 MiB reset target are backed by a pre-write checkpoint above the smaller of 4 MiB or half the page budget. If a reader prevents that checkpoint, new writes stop. A slow consumer can still create backpressure.
- Schema 3 groups up to 32 neighboring catalog positions per stream, width and bucket. Each step folds updates in input order, compressing each affected block once. A mask selects the right members before paging. Each member retains its own expiry timestamp. The [storage design](../design/echo-t7.md#schema-3-and-previous-files) describes atomic migration and rollback.
- The comparison measures the combined implementation. It does not separate the timing effect of each change. A regression fails the hosted checks on reader timeouts, late paced ticks, missing summaries, failed recovery or loss of the required file savings.

## Same runner, T10 default cache

[Paired job](https://github.com/Kgray44/Astral-Forge/actions/runs/49396200831/job/152033360368) · [Eight raw receipts](echo-retention/default.jsonl)

The same release driver ran both revisions with a 2 MiB writer cache, 192 MiB cap, zlib and identical synthetic inputs. Three matching seeds alternate order at maximum replay speed. Each arm then replays seed 17 in a paced minute. The readers request a recent history page and a rolling gauge percentile, pausing 23 and 29 ms between requests. Attempt counts vary with query duration and replay speed. Latency percentiles exclude timeouts, which are counted separately.

| Measurement | Previous | Revised |
|---|---:|---:|
| Unpaced samples/s, median (range) | 19,781 (19,435–20,044) | 61,227 (60,907–61,562) |
| Unpaced reader timeouts / attempts | 38 / 1,325 | 0 / 630 |
| Paced reader timeouts / attempts | 12 / 4,137 | 0 / 4,368 |
| Paced history p99 ms | 9.863 | 2.233 |
| Paced rolling query p99 ms | 10.091 | 2.400 |
| Late ticks out of 60 | 2 | 0 |
| Longest paced tick ms | 1,117.632 | 291.295 |
| Paced maintenance seconds | 6.988 | 1.377 |
| Paced mean process cores | 0.264 | 0.175 |
| Paced peak RSS bytes | 75,857,920 | 75,415,552 |
| Closed database bytes | 20,717,568 | 6,832,128 |
| Summary records / payload bytes | 49,100 / 10,038,792 | 1,554 / 2,093,655 |
| Linux charged write bytes through close | 224,051,200 | 78,692,352 |

Both paced trials ingested 188,936 samples in 856 commits and retained 112,186 raw or event samples. The new case recorded 103 reader starts during maintenance and 232 during another read. Its WAL peaked at 1,862,272 bytes sampled. Summary payload shrank 79.1% and charged writes through close declined 64.9%. The operating-system write counter does not measure physical NAND wear.

After interruption, both arms enumerated every metric in every catalog at both rollup widths. The ordered CRC32 over provider, generation, metric, width and serialized results was **2107485759** for 49,100 summaries, including extrema, distributions, quality and gaps. Frame and catalog digests were checked separately. The driver retained all 5,275 expected frames. No summary field was dropped to save space.

## Twelve MiB writer cache

The [original workload](echo-durable.md#method-and-reproduction) still exercises 18,013 descriptors, six providers, clocked and event traffic, reused IDs, provider generations, burst commits and two overlapping readers. Each size has three generator controls, three plain/zlib pairs and a paced zlib minute. All 16,308 timed queries in the 21 file trials completed. All three paced runs met their one-second deadlines with no dropped or rejected samples. The table shows successful paced call latencies in milliseconds, with nearest-rank percentiles.

| Active | Samples/s paced | Zlib replay samples/s, median | History p50 / p95 / p99 | Rolling p95 query p50 / p95 / p99 | Closed database B |
|---:|---:|---:|---:|---:|---:|
| 1,000 | 789 | 35,468 | 0.871 / 1.043 / 1.537 | 0.838 / 1.049 / 1.596 | 3,371,008 |
| 5,000 | 1,749 | 64,312 | 1.035 / 1.079 / 1.401 | 1.102 / 1.158 / 1.446 | 4,894,720 |
| 10,000 | 3,149 | 62,503 | 1.263 / 1.374 / 1.962 | 1.348 / 1.489 / 2.191 | 6,832,128 |

The largest paced case spent 1.246 seconds in maintenance, used 0.143 process CPU cores on average and peaked at 79,564,800 bytes RSS. These include generation, digest work, concurrent queries and instrumentation. Its WAL peaked at 2,002,352 bytes sampled and its shared-memory index at 32,768 bytes. Across all codecs and sizes the largest sampled WAL was 9,871,552 bytes. An individual transaction can cross the pre-write watermark. Sampling every 3 ms can miss short peaks. Each successful close left only the main file. `before_expiry.file_bytes` gives the logical SQLite page footprint at 35 s. The separate `files` and `growth` arrays record main, rollback, WAL and shared-memory file lengths. `io.through_close_bytes` includes the final checkpoint.

## Does storage keep growing?

The [repeated-expiry case](echo-retention/cycle.json) fed 755,744 observations over 240 simulated seconds with 10,000 active slots, a 32 MiB database cap, the 2 MiB cache and two query loops. It rotated task generations every 20 seconds. Deliberately short raw, 10-second summary, minute summary and event lifetimes of 35, 64, 95 and 60 seconds exercised the complete expiry path. Fourteen streams retired. All 1,320 reads completed. No vacuum or file rotation was used.

| Simulated seconds | SQLite page bytes | Reusable B | Streams | Retained frames | Logical summaries |
|---:|---:|---:|---:|---:|---:|
| 60 | 6,832,128 | 20,480 | 10 | 5,275 | 49,100 |
| 120 | 9,826,304 | 1,073,152 | 14 | 5,275 | 69,100 |
| 180 | 9,879,552 | 1,101,824 | 14 | 5,275 | 69,100 |
| 240 | 9,879,552 | 1,097,728 | 14 | 5,275 | 69,100 |

The closed file matched the last page footprint. Reopen confirmed the frame and summary counts. This demonstrates page reuse under this policy. Longer windows, sparse catalogs, different cardinalities and protected evidence can still reach the configured cap. In particular, the default 128 MiB allocation cannot promise seven days of raw history at this rate.

## Recovery, migration and limits

Each one-minute file case tested process exit during an uncommitted frame overwrite after a separate committed marker. Reopen had to recover the marker, discard the pending deletion and overwrite, and pass all retained frame and catalog CRC checks. The 10,000-slot paced audit also checked the entire logical summary result across both widths. The 12 MiB profile's open and quick-check times ranged from 3.849 to 32.756 ms. This tests process failure. Power loss and actual device write amplification require different evidence.

The [hosted Rust tests](https://github.com/Kgray44/Astral-Forge/actions/runs/49396200824) cover an exclusive writer with an independent reader, a pinned WAL that stops writes until the snapshot is released, v2 overlap and injected conversion failure, corrupted blocks, sparse membership and individual member expiry. Both Windows and Ubuntu passed 28 tests, formatting and locked all-target Clippy. No local builds, physical sensors or workstation measurements were used.

For T10, keep one Echo writer. A request serialized through the existing writer queue still waits behind that queue. Use `Store::reader()` for independent history calls, maintain the lease through reader shutdown and writer close, and preserve every sidecar during recovery. Keep an independent backup before schema upgrade. See the [adoption guide](../design/echo-t7.md#t10-storage-handoff). The Windows desktop, its queue and UI, and a multi-day production workload were outside this hosted qualification.

## Reproduction

[Hosted run 49396200831](https://github.com/Kgray44/Astral-Forge/actions/runs/49396200831) · [Candidate fad6c7d](https://github.com/Kgray44/Astral-Forge/commit/fad6c7db30814ddc991f3a04a974c454bff23b74) · [Baseline c5b8ab5](https://github.com/Kgray44/Astral-Forge/commit/c5b8ab591683b6f55de6979bfeff097b1544edb1) · [30 traffic receipts](echo-retention/traffic.jsonl)

PR merge tree `b3f6a34a2c56e624ead823756ca786f981b128a5`, locked release builds, rustc 1.100.1, four logical CPUs. GitHub-hosted Linux x86-64 7.0.0-1020-azure for the paired comparison, 1,000 and 10,000 cases, 7.0.0-1018-aws for 5,000. VM scheduling and filesystem latency vary. The regression criterion requires zero observed timeouts for these workloads. It gives no universal latency guarantee.

Dispatch [Echo durable history](../../.github/workflows/echo-durable.yml) on hosted Linux. The reference checkout receives only the matching synthetic driver. Logs include the compiler, kernel, source SHA and per-process JSON. Each process has its own temporary directory, a 150 s watchdog and bounded input, RSS and write checks. Failed cases stay on ephemeral runners. These commands from the repository root verify the stored receipts without generating another workload.

```sh
python3 crates/echo/examples/durable/compare.py docs/evidence/echo-retention/default.jsonl
python3 crates/echo/examples/durable/verify.py docs/evidence/echo-retention/traffic.jsonl
```
