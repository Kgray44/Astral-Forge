"""Reconcile T7 storage, T9 display and hosted T10 receipts against pinned reports."""

import json
import math
import statistics
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ECHO = "5eb1bfb542953ce5cee5ecb8e35a5b4faa68ac3c"
RETENTION = "04ecb5c4795b1758e125e320635116b60f639ac9"
EXPLORER = "0c5bf37c417b660e6d12b908174f8dc8362c5fb0"
FUSION_REPORT = "ba2b67795c29d315f200c055db473abf947fbf79"


def read(ref, name):
    spec = f"{ref}:docs/evidence/{name}"

    def git(*args):
        return subprocess.check_output(["git", "--no-replace-objects", *args], cwd=ROOT)

    if not 0 < int(git("cat-file", "-s", spec)) <= 128 * 1024:
        raise ValueError("unexpected receipt length")
    return git("cat-file", "blob", spec)


def trials(name, ref=ECHO):
    rows = list(map(json.loads, read(ref, name).splitlines()))
    keyed = {(r["active"], r["mode"], r["rep"]): r for r in rows}
    expected = {
        (n, mode, rep)
        for n in (1000, 5000, 10000)
        for mode in ("control", "plain", "zlib", "paced")
        for rep in range(1 if mode == "paced" else 3)
    }
    if len(rows) != len(expected) or keyed.keys() != expected:
        raise ValueError("incomplete storage comparison")
    return keyed


def echo():
    a, b = trials("echo-durable.jsonl"), trials("echo-durable-repeat.jsonl")
    result = []
    for key, left in a.items():
        right = b[key]
        fields = [
            "events",
            "input_frames",
            "input_samples",
            "nulls",
            "source_catalog_bytes",
            "source_frame_bytes",
        ]
        if key[1] != "control":
            fields += ["before_expiry", "layout", "retained_samples", "pressure"]
        if any(left[f] != right[f] for f in fields):
            raise ValueError("unmatched storage cases")
        if key[1] == "control":
            continue
        for run, r in (("A", left), ("B", right)):
            v = r["recovery"]["verified"]
            if (
                r["rejected"]
                or r["dropped"]
                or r["recovery"]["exit"] != 23
                or v["reread_samples"] != r["retained_samples"]
                or v["epoch_checksums"] != r["epochs"]
                or v["reread_frames"] != r["layout"]["frames"]
            ):
                raise ValueError("storage or recovery mismatch")
            if key[1] != "paced":
                continue
            if (
                r["virtual_seconds"] != 60
                or r["overdue"]
                or not r["pressure"]["full_rejected"]
                or not r["pressure"]["lease_revocation_and_resume"]
            ):
                raise ValueError("incomplete paced trial")
            timeouts = sum(t["timeouts"] for t in r["reads"])
            result.append(
                {
                    "active": key[0],
                    "run": run,
                    "committed": r["input_samples"],
                    "retained": r["retained_samples"],
                    "write_bytes": r["io"]["write_bytes"],
                    "database_bytes": r["layout"]["database_bytes"],
                    "timeouts": timeouts,
                    "attempts": timeouts
                    + sum(t["latency_us"]["n"] for t in r["reads"]),
                    "max_tick_us": r["work_us"]["max"],
                }
            )
    return result


def readers(row):
    queries = row["reads"]
    if (
        sorted(q["kind"] for q in queries) != ["history", "series_p95"]
        or any(q["latency_us"]["n"] <= 0 or q["timeouts"] < 0 for q in queries)
        or not any(q["overlapping_reader"] for q in queries)
        or not any(q["started_during_retention"] for q in queries)
    ):
        raise ValueError("incomplete concurrent reads")
    timeouts = sum(q["timeouts"] for q in queries)
    return timeouts + sum(q["latency_us"]["n"] for q in queries), timeouts


def recovered(row, reference):
    # Match logical inputs and retained data independently of the on-disk layout.
    fields = (
        "events",
        "input_frames",
        "input_samples",
        "nulls",
        "source_catalog_bytes",
        "source_frame_bytes",
    )
    if any(row[k] != reference[k] for k in fields):
        raise ValueError("changed workload")
    if row["mode"] == "control":
        return
    db, recovery = row["layout"], row["recovery"]
    v = recovery["verified"]
    if (
        row["dropped"]
        or row["rejected"]
        or row["virtual_seconds"] != 60
        or row["io"]["closed"] != [db["database_bytes"], 0, 0, 0]
        or not recovery["marker"]
        or recovery["exit"] != 23
        or v["epoch_checksums"] != row["epochs"]
        or v["reread_samples"] != row["retained_samples"]
        or v["reread_frames"] != db["frames"]
        or row["retained_samples"] != reference["retained_samples"]
        or db["summaries"] != reference["layout"]["summaries"]
        or (row["mode"] == "paced" and row["elapsed_us"] < 60_000_000)
    ):
        raise ValueError("incomplete storage or recovery receipt")


def retention():
    original = trials("echo-durable.jsonl")
    traffic = trials("echo-retention/traffic.jsonl", RETENTION)
    attempts = 0
    for key, row in traffic.items():
        recovered(row, original[key])
        if row["mode"] == "control":
            continue
        total, failures = readers(row)
        if failures or row["overdue"] or row["layout"]["journal_mode"] != "wal":
            raise ValueError("retention regression")
        attempts += total

    lines = read(RETENTION, "echo-retention/default.jsonl").splitlines()
    pairs = {}
    for line in lines:
        row = json.loads(line)
        key = row["active"], row["mode"], row["rep"]
        recovered(row, traffic[key])
        pairs[key, row["layout"]["journal_mode"]] = row
    expected = {k for k in traffic if k[0] == 10000 and k[1] in ("zlib", "paced")}
    if len(lines) != 8 or set(pairs) != {
        (k, j) for k in expected for j in ("delete", "wal")
    }:
        raise ValueError("incomplete or duplicate storage pair")
    totals = {}
    for journal in ("delete", "wal"):
        counts = [readers(pairs[k, journal]) for k in expected]
        paced = pairs[(10000, "paced", 0), journal]
        if paced["recovery"]["verified"]["summary_audit"] != {
            "count": 49100,
            "crc": 2107485759,
        }:
            raise ValueError("changed logical summaries")
        totals[journal] = dict(
            attempts=sum(t for t, _ in counts),
            timeouts=sum(f for _, f in counts),
            paced_bytes=paced["io"]["closed"][0],
            late_ticks=paced["overdue"],
        )
    if totals["wal"]["timeouts"] or totals["wal"]["late_ticks"]:
        raise ValueError("candidate missed reader or writer deadline")
    cycle = json.loads(read(RETENTION, "echo-retention/cycle.json"))
    minutes = cycle["per_minute"]
    reads, failures = readers(cycle)
    if (
        cycle["active"] != 10000
        or not cycle["reopened"]
        or failures
        or cycle["virtual_seconds"] != 240
        or len(minutes) != 4
        or cycle["committed"] != 755744
        or cycle["removed_streams"] != 14
        or any(m["frames"] != 5275 or m["database_bytes"] > 32 << 20 for m in minutes)
        or any(m["summaries"] != 69100 for m in minutes[1:])
        or minutes[-1]["database_bytes"] != minutes[-2]["database_bytes"]
    ):
        raise ValueError("incomplete retention cycle")
    return dict(paired=totals, traffic_reads=attempts, cycle_reads=reads)


def explorer():
    runs = json.loads(read(EXPLORER, "explorer-scale.json"))["runs"]
    result = []
    for run in runs:
        if run["tray"] != "success" or run["directory"] != "success":
            continue
        rows = run["measurements"]
        if [r["size"] for r in rows] != [20000, 32768, 65536, 100000]:
            raise ValueError("incomplete display coverage")
        for r in rows:
            rate = r["delivered"] * 1000 / r["subscriptionMs"]
            throughput = r["bytes"] * 1000 / r["loadMs"] / (1 << 20)
            if (
                r["delivered"] < 8
                or abs(rate - r["observationsPerSecond"]) > 0.01
                or abs(throughput - r["catalogMiBs"]) > 0.06
            ):
                raise ValueError("inconsistent rounded rates")
            result.append(
                {
                    key: r[key]
                    for key in (
                        "size",
                        "firstMs",
                        "loadMs",
                        "frameP95Us",
                        "observationsPerSecond",
                    )
                }
            )
    if not result:
        raise ValueError("no complete display journey")
    return result


def fusion(receipt, report):
    # Static rendering on a hosted machine. No causal deltas or AERO comparison.
    if (
        receipt["revision"] != "61ec4d166268d250582905b6a066f8d35ab91553"
        or receipt["source"]
        != "https://github.com/Kgray44/Astral-Forge/actions/runs/49392764464/job/152021123692"
        or receipt["source"] not in report
        or receipt["policy"] != "Hosted render policy static"
        or receipt["engine"] != "Hosted engine saved=27 dropped=0"
        or receipt["desktop"] != "Hosted desktop saved dropped faults 85 0 0"
    ):
        raise ValueError("wrong build, view or incomplete storage receipt")
    windows = receipt["windows"]
    views = ["static", "flat", "minimized"]
    rotated = [mode for i in range(3) for mode in views[i:] + views[:i]]
    order = ["baseline"] * 3 + ["collector"] * 3 + rotated + ["closed"] * 3
    if [r["mode"] for r in windows] != order or receipt["callbacks"] != [
        [mode, 64, 15.7] for mode in rotated if mode != "minimized"
    ]:
        raise ValueError("incomplete view sequence")
    for row in windows:
        if (
            row["wall"] < 6
            or not math.isclose(row["wall"] * row["units_per_second"], 18)
            or row["cpu"] is None
            or not 0 <= row["cpu"] <= 100
            or (row["mode"] == "baseline" and (row["cpu"] or row["rss"]))
            or (row["mode"] != "baseline" and row["rss"] <= 0)
        ):
            raise ValueError("incomplete window or process tree")
    for mode in dict.fromkeys(order):
        fields = ["cpu", "rss", "compile_ms", "units_per_active_second"]
        summary = [mode, "3 / 3"]
        for field, digits in zip(fields, [3, 2, 3, 1], strict=True):
            v = [r[field] for r in windows if r["mode"] == mode]
            mean, sd = statistics.mean(v), statistics.stdev(v)
            summary.append(f"{mean:.{digits}f} ± {sd:.{digits}f}")
        if "| " + " | ".join(summary) + " |" not in report:
            raise ValueError("published Windows statistics disagree with raw windows")
    directory = receipt["directory"]
    if [r["size"] for r in directory] != [20000, 32768, 65536, 100000]:
        raise ValueError("incomplete hosted directory")
    for r in directory:
        if (
            r["delivered"] < 8
            or not 0 < r["firstMs"] <= r["loadMs"]
            or round(1000 * r["delivered"] / r["subscriptionMs"], 2)
            != r["observationsPerSecond"]
            or round(1000 * r["bytes"] / (r["loadMs"] * 2**20), 2) != r["catalogMiBs"]
        ):
            raise ValueError("inconsistent hosted directory timing")
    return {"hosted_windows": len(windows), "synthetic_directories": len(directory)}


if __name__ == "__main__":
    path = ROOT / "docs/evidence/qualification-t8-fusion.json"
    verified = fusion(
        json.loads(path.read_text(encoding="utf8")),
        read(FUSION_REPORT, "fusion-t10.md").decode(),
    )
    print(
        json.dumps(
            {
                "echo": echo(),
                "retention": retention(),
                "webview": explorer(),
                "fusion": verified,
            },
            allow_nan=False,
        )
    )
