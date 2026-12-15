"""Offline review of the closed AERO HWiNFO exit and restart receipt."""

from collections import Counter
import hashlib
import json
import math
from pathlib import Path
import sys


SHA256 = "767017d733952a98254263dbab3092fa75784f87027bc2d0b5316e8e456c20f2"
KEY = "f0000501.0:01000000.current"


def require(condition):
    if not condition:
        raise ValueError("unexpected lifecycle evidence")


def verify(rows):
    checks, stop = rows[:-1], rows[-1]
    require(stop["exit"] == 0 and stop["stop"] == {"Ok": "Stopped"})
    require(all(a["time_ns"] < b["time_ns"] for a, b in zip(rows, rows[1:])))
    require(len({r["worker_pid"] for r in checks}) == 1)
    require(all(r["session_count"] in (35, 36) for r in checks))
    expected = ["Unavailable"] * 59 + ["Good"] * 8 + ["Gone"]
    expected += ["Unavailable"] * 6 + ["Good"] * 4
    require([r["state"] for r in checks] == expected)
    for r in checks:
        if r["state"] == "Unavailable":
            require("reply" not in r and r["discover"] == {"Err": "Unavailable"})
    delivered = [r for r in checks if "reply" in r]
    require(len(delivered) == 13)
    stamps, ticks = [], {1: [], 2: []}
    ages, values, producers = [], [], {1: set(), 2: set()}
    for seq, row in enumerate(delivered, 1):
        batch = row["reply"]["Ok"]["Batch"]
        gen = 1 if seq <= 9 else 2
        if seq in (1, 10):
            require(row["catalog"] == [gen, 19, 1396, KEY])
        else:
            require("catalog" not in row)
        require(batch["provider"] == "hardware.hwinfo")
        require(batch["provider_version"] == "0.1.0/SM2.1")
        require(batch["generation"] == gen and batch["sequence"] == seq)
        require(batch["gap"] is (seq in (1, 9, 10)))
        stamps.append(batch["stamp"])
        sample, = batch["samples"]
        require(sample["id"] == KEY and sample["quality"] == row["state"])
        if seq == 9:
            require(sample["value"] is None)
            continue
        require(row["producer_count"] == 1 and row["producer_pid"])
        producers[gen].add(row["producer_pid"])
        value = sample["value"]["Gauge"]
        require(type(value) in (int, float) and math.isfinite(value))
        require(type(sample["age_us"]) is int and sample["age_us"] >= 0)
        values.append(value)
        ages.append(sample["age_us"])
        stamp = batch["stamp"]
        require(all(type(stamp[k]) is int and stamp[k] >= ages[-1] for k in ("mono_us", "utc_us")))
        # Projection from a shared SM2 tick. No per-row clock or First Light timer.
        ticks[gen].append(stamp["utc_us"] - ages[-1])
    require(len({(s["boot"], s["run"]) for s in stamps}) == 1)
    require(all(a["mono_us"] < b["mono_us"] for a, b in zip(stamps, stamps[1:])))
    require(all(len(p) == 1 for p in producers.values()))
    require(producers[1].isdisjoint(producers[2]))
    steps = [[b - a for a, b in zip(group, group[1:])] for group in ticks.values()]
    require(all(dt > 0 for group in steps for dt in group))
    gap = ticks[2][0] - ticks[1][-1]
    require(gap > 0)
    return {
        "publisher_gap_us": gap,
        "publisher_steps_us_by_generation": steps,
        "first_light_collection_elapsed_us": None,
        "per_field_age_us": None,
        "states": dict(Counter(r["state"] for r in checks)),
        "good_age_us": [min(ages), max(ages)],
        "reported_C": [min(values), max(values)],
        "loss_to_recovery_us": stamps[9]["mono_us"] - stamps[8]["mono_us"],
    }


def replay(path):
    with path.open("rb") as f:
        raw = f.read((2 << 20) + 1)
    require(len(raw) <= 2 << 20 and hashlib.sha256(raw).hexdigest() == SHA256)
    return verify([json.loads(line) for line in raw.splitlines()])


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("Supply the private 21:59 lifecycle log.")
    try:
        print(json.dumps(replay(Path(sys.argv[1])), allow_nan=False))
    except (KeyError, TypeError, ValueError, OSError, IndexError):
        sys.exit("SM2 lifecycle receipt refused.")
