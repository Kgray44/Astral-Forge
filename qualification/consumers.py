"""Reconcile T7 storage, T9 display and hosted T10 receipts against pinned reports."""

import json
import math
import statistics
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ECHO = "5eb1bfb542953ce5cee5ecb8e35a5b4faa68ac3c"
EXPLORER = "0c5bf37c417b660e6d12b908174f8dc8362c5fb0"
FUSION_REPORT = "ba2b67795c29d315f200c055db473abf947fbf79"


def read(ref, name):
    spec = f"{ref}:docs/evidence/{name}"

    def git(*args):
        return subprocess.check_output(["git", "--no-replace-objects", *args], cwd=ROOT)

    if not 0 < int(git("cat-file", "-s", spec)) <= 128 * 1024:
        raise ValueError("unexpected receipt length")
    return git("cat-file", "blob", spec)


def trials(suffix):
    rows = list(map(json.loads, read(ECHO, f"echo-durable{suffix}.jsonl").splitlines()))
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
    a, b = trials(""), trials("-repeat")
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
            {"echo": echo(), "webview": explorer(), "fusion": verified}, allow_nan=False
        )
    )
