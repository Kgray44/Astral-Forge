"""Read-only verification of Phase 0 receipts. Never imports hardware adapters."""

import hashlib
import json
import math
from pathlib import Path
import statistics as stats
import sys

LAB = "lab-1797272672569182200.jsonl"
COST = "cost-1797273021483569200.jsonl"
HASHES = {
    LAB: "b7d0e9c1731b5cbd4736e7359cacb562bbecea6e9eb6150be59f6308d1859640",
    COST: "1774eccfc429ab6bb8b214b1e979fb5abe03f56bd11da290077d09ac2e18e59c",
}
CASES = "idle single dual burst memory storage-C storage-D development raster compute mixed".split()


def load(folder, name):
    with (folder / name).open("rb") as file:
        raw = file.read(1024 * 1024 + 1)
    if len(raw) > 1024 * 1024 or hashlib.sha256(raw).hexdigest() != HASHES[name]:
        raise ValueError("unrecognized or incomplete recording")
    return [json.loads(line) for line in raw.splitlines()]


def number(value):
    if type(value) not in (int, float) or not math.isfinite(value):
        raise ValueError("missing or invalid measurement")
    return value


def summary(values):
    return dict(
        n=len(values),
        mean=round(stats.mean(values), 5),
        sd=round(stats.stdev(values), 5),
        maximum=max(values),
    )


def replay(rows):
    """Preserve sample ordering. Age is acquisition duration, not a monotonic stamp."""
    if not rows or rows[-1] != {"complete": True}:
        raise ValueError("incomplete run")
    remaining = {(case, rep) for case in CASES for rep in range(3)}
    active = None
    start, window = None, []
    last = 0
    ages, spacings, cases = [], [], {case: [] for case in CASES}
    for row in rows[:-1]:
        if "sample" in row:
            sample = row["sample"]
            utc = number(sample["t"])
            age = number(sample["age"])
            if utc <= last or age < 0:
                raise ValueError("invalid sample time")
            if last:
                spacings.append(1000 * (utc - last))
            last = utc
            ages.append(1000 * age)
            if active:
                if utc < start:
                    raise ValueError("sample precedes case")
                window.append(sample)
            continue
        key = row["case"], row["rep"]
        if "start" in row and key in remaining and active is None:
            active, start, window = key, number(row["start"]), []
        elif (
            "result" in row and key == active and window and number(row["end"]) >= last
        ):
            cases[key[0]].extend(window)
            remaining.remove(active)
            active = None
        else:
            raise ValueError("unpaired or repeated case")
    if remaining or active:
        raise ValueError("missing cases")
    # Fixed allowlist. Never publish renderer strings or private values from other fields.
    return dict(
        acquisition_ms=summary(ages),
        spacing_ms=summary(spacings),
        cases={
            name: {
                field: summary([number(sample[field]) for sample in samples])
                for field in ("busy", "cpuW", "apuW", "zone", "temp", "power")
            }
            for name, samples in cases.items()
        },
    )


def overhead(rows):
    modes = ["sleep", "collector"] * 3
    for rep in range(3):
        visible = ["spatial", "flat", "background"]
        modes.extend(visible if rep % 2 == 0 else reversed(visible))
    if [row["mode"] for row in rows] != modes:
        raise ValueError("incomplete or reordered comparisons")
    report = {}
    for mode in sorted(set(modes)):
        group = [row for row in rows if row["mode"] == mode]
        if mode == "background" and any(r["canvases"] or r["focused"] for r in group):
            raise ValueError("scene still active")
        fields = ["cpu", "rss"]
        if mode != "sleep":
            fields.append("power")
        if mode in ("spatial", "flat"):
            fields.extend(("rafHz", "p95ms"))
        report[mode] = {k: summary([number(r[k]) for r in group]) for k in fields}
    return report


def verify(folder):
    return dict(
        sha256=HASHES, lab=replay(load(folder, LAB)), cost=overhead(load(folder, COST))
    )


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("Supply the existing private First Light captures directory.")
    try:
        report = verify(Path(sys.argv[1]))
        if report != verify(Path(sys.argv[1])):
            raise ValueError("inconsistent replay")
        print(json.dumps(report, allow_nan=False, sort_keys=True, indent=2))
    except (OSError, ValueError, KeyError, TypeError, OverflowError):
        sys.exit(
            "First Light verification failed. Check source, digest and completeness."
        )
