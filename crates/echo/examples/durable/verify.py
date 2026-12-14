"""Check matched Echo receipts. Run with a JSONL path and optionally one scale."""
import json
from pathlib import Path
from statistics import median
import sys


def check(active, rows):
    gpu, tasks = {1000: (48, 400), 5000: (248, 2300), 10000: (748, 4550)}[active]
    trials = {(r["mode"], r["rep"]): r for r in rows}
    assert len(trials) == len(rows) == 10
    for rep in range(3):
        control = trials["control", rep]
        events = sum(
            60 + (144 if s % 15 == 0 else 8 + (s + rep + 17) % 5)
            for s in range(1, 61)
        )
        assert control["events"] == events
        assert control["input_frames"] == events + 60 * 15 + 24
        assert control["input_samples"] == events + 60 * (438 + gpu + 64) + 24 * tasks
        assert control["nulls"] > 0 and control["cpu_us"] > 0
        cases = [trials[m, rep] for m in ("plain", "zlib")]
        if rep == 0:
            cases.append(trials["paced", 0])
        for r in cases:
            for k in ("events", "nulls", "input_frames", "input_samples",
                      "source_frame_bytes", "source_catalog_bytes"):
                assert r[k] == control[k], (active, rep, k)
            assert r["catalog_series"] == 18013 and r["epochs"] == 10
            assert r["dropped"] == r["rejected"] == 0
            assert r["compacted"] > 0 and r["layout"]["summaries"] > 0
            assert r["layout"]["synchronous"] == 2
            assert r["layout"]["cache_size"] == -12288
            assert len(r["growth"]) == 6
            if "summary_records" in r["layout"]:
                assert r["layout"]["journal_mode"] == "wal"
                assert r["sampled_peaks"][2] > 0 and r["sampled_peaks"][3] > 0
                assert r["io"]["closed"] == [r["layout"]["database_bytes"], 0, 0, 0]
                assert r["recovery"]["wal_bytes"] > 262144 and r["recovery"]["marker"]
            else:
                assert r["layout"]["journal_mode"] == "delete"
                assert r["sampled_peaks"][2:] == [0, 0]
                assert r["growth"][-1][0] == r["layout"]["database_bytes"]
                assert r["recovery"]["hot_journal_bytes"] > 512
            assert r["before_expiry"]["layout"]["summaries"] == 0
            assert r["retained_samples"] == events + 35 * (438 + gpu + 64) + 14 * tasks
            checked = r["recovery"]["verified"]
            assert checked["epoch_checksums"] == 10 and checked["task_epochs"] == 3
            assert checked["reread_samples"] == r["retained_samples"]
            assert checked["reread_frames"] == r["layout"]["frames"]
            # Original v2 receipts remain verifiable. v3 must resolve contention
            # and reduce storage at equal fidelity. Never discard timed-out reads.
            if "summary_records" in r["layout"]:
                assert r["layout"]["summaries"] == {1000: 4800, 5000: 24600, 10000: 49100}[active]
                assert r["layout"]["summary_records"] < r["layout"]["summaries"]
                assert all(q["timeouts"] == 0 for q in r["reads"])
                if r["mode"] == "paced":
                    assert r["overdue"] == 0
                    if active == 10000:
                        assert checked["summary_audit"] == {"count": 49100, "crc": 2107485759}
                        assert r["layout"]["database_bytes"] < 10 << 20
            assert [b["s"] for b in r["bursts"]] == [15, 30, 45, 60]
            assert len(r["reads"]) == 2
            for phase in ("started_during_ingest", "started_during_retention", "overlapping_reader"):
                assert sum(q[phase] for q in r["reads"]) > 0
            for q in r["reads"]:
                p = q["latency_us"]
                assert p["n"] and 0 < p["p50"] <= p["p95"] <= p["p99"] <= p["max"]
    paced = trials["paced", 0]
    pressure = paced["pressure"]
    assert paced["elapsed_us"] >= 60_000_000
    assert pressure["full_rejected"] and pressure["lease_revocation_and_resume"]
    assert pressure["preserved_frames"] == 20 and pressure["overflow_samples"] == 150
    assert pressure["database_bytes"] <= pressure["cap_bytes"] == 4 << 20
    for mode in ("plain", "zlib"):
        rates = [trials[mode, i]["samples_s"] for i in range(3)]
        print(active, mode, "samples/s min median max", min(rates), median(rates), max(rates))
    print(active, "late ticks", paced["overdue"], "timeouts",
          sum(q["timeouts"] for q in paced["reads"]))


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Enable assertions for receipt checks")
    records = [json.loads(line) for line in Path(sys.argv[1]).read_text().splitlines()]
    sizes = {int(sys.argv[2])} if len(sys.argv) == 3 else {1000, 5000, 10000}
    assert {r["active"] for r in records} == sizes
    for size in sorted(sizes):
        check(size, [r for r in records if r["active"] == size])
