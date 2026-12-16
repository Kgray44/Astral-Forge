"""Check one completed T10 Windows hosted_cost log without running the desktop."""

import hashlib
import json
import math
from pathlib import Path
import re
import statistics
import sys

LIMIT = 8 << 20
STAMP = re.compile(r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?Z\s+")
EVENT = re.compile(r"Hosted (?:window|engine|render|suspension|callback|desktop)\b")


def require(ok):
    if not ok:
        raise ValueError("Unmatched or incomplete hosted windows")


def unique(items):
    fields = dict(items)
    require(len(fields) == len(items))
    return fields


def stats(rows, field):
    values = [r[field] for r in rows]
    return [statistics.mean(values), statistics.stdev(values)]


def rotation_differences(groups):
    """Each full rotation has exactly one observation of each desktop state."""
    result = {}
    for mode in ("flat", "minimized"):
        fields = {}
        for field in ("cpu", "rss", "compile_ms"):
            values = [
                current[field] - visible[field]
                for current, visible in zip(groups[mode], groups["spatial"], strict=True)
            ]
            fields[field] = dict(
                differences=values, mean=statistics.mean(values),
                sample_sd=statistics.stdev(values),
            )
        result[mode + "_minus_spatial"] = fields
    return result


def review(raw):
    require(0 < len(raw) <= LIMIT)
    lines = (STAMP.sub("", s.strip()) for s in raw.decode("utf-8-sig").splitlines())
    events = (s for s in lines if EVENT.match(s))
    groups = {}
    delays = {}

    def take(pattern):
        match = re.fullmatch(pattern, next(events, ""))
        require(match is not None)
        return match.groups()

    def window(mode):
        (payload,) = take(r"Hosted window (.+)")
        require(len(payload) < 4096)
        row = json.loads(payload, object_pairs_hook=unique)
        require(isinstance(row, dict) and row.get("mode") == mode)
        for field in (
            "wall",
            "cpu",
            "rss",
            "compile_ms",
            "units_per_second",
            "units_per_active_second",
        ):
            v = row.get(field)
            require(type(v) in (int, float) and math.isfinite(v) and v >= 0)
        require(6 <= row["wall"] <= 210 and row["cpu"] <= 100)
        require(row["compile_ms"] > 0 and row["units_per_active_second"] > 0)
        require(math.isclose(row["wall"] * row["units_per_second"], 18))
        if mode == "baseline":
            require(row["cpu"] == row["rss"] == 0)
        else:
            require(row["rss"] > 0)
        groups.setdefault(mode, []).append(row)

    for mode in ("baseline", "collector"):
        for _ in range(3):
            window(mode)
    (engine,) = take(r"Hosted engine saved=([1-9]\d*) dropped=0")
    (policy,) = take(r"Hosted render policy \['(native|emulated)', 'spatial'\]")
    # Exact rotation and arm numbers from the hosted harness at 8aa7938.
    for arm, mode in enumerate(
        "spatial flat minimized flat minimized spatial minimized spatial flat".split(),
        1,
    ):
        if mode == "minimized":
            (delay,) = take(rf"Hosted suspension acknowledged {arm} (\d+(?:\.\d+)?)")
            delays[arm] = float(delay)
            # Printed to three decimals after a strict <6 s check by the harness.
            require(delays[arm] <= 6)
        window(mode)
        if mode != "minimized":
            rate, p95 = take(
                rf"Hosted callback Hz and p95 ms {mode} \['([\d.]+)', '([\d.]+)'\]"
            )
            require(all(math.isfinite(float(x)) and float(x) > 0 for x in (rate, p95)))
    (desktop,) = take(r"Hosted desktop saved dropped faults ([1-9]\d*) 0 0")
    for _ in range(3):
        window("closed")
    require(next(events, None) is None)
    return {
        "sha256": hashlib.sha256(raw).hexdigest(),
        "policy": policy,
        "ack_seconds": delays,
        "collector_saved": int(engine),
        "desktop_saved": int(desktop),
        "within_rotation": rotation_differences(groups),
        "mean_and_sample_sd": {
            mode: {field: stats(rows, field) for field in ("cpu", "rss")}
            for mode, rows in groups.items()
        },
    }


if __name__ == "__main__":
    try:
        require(len(sys.argv) == 2)
        with Path(sys.argv[1]).open("rb") as f:
            print(json.dumps(review(f.read(LIMIT + 1)), indent=2, allow_nan=False))
    except (OSError, ValueError, OverflowError, RecursionError):
        sys.exit("Excluded. Supply one completed, acknowledged Windows cost log.")
