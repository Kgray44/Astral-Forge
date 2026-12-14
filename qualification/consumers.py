"""Reconcile completed T7 storage and T9 display receipts from pinned Git objects."""

import json
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ECHO = "5eb1bfb542953ce5cee5ecb8e35a5b4faa68ac3c"
EXPLORER = "0c5bf37c417b660e6d12b908174f8dc8362c5fb0"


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


if __name__ == "__main__":
    print(json.dumps({"echo": echo(), "webview": explorer()}, allow_nan=False))
