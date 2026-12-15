"""Offline, aggregate-only alignment of bounded First Light and native recordings."""

import argparse
import hashlib
import json
import math
from pathlib import Path
import statistics

UNITS = {
    "busy": "%",
    "gpu": "%",
    "memory": "%",
    "charge": "%",
    "cpuW": "W",
    "apuW": "W",
    "power": "W",
    "graphics": "MHz",
    "mhz": "MHz",
    "vram": "MiB",
    "temp": "°C",
    "zone": "°C",
    "read": "MiB/s",
    "write": "MiB/s",
    "rx": "MiB/s",
    "tx": "MiB/s",
}


def summarize(batches, rows):
    if not (1 <= len(batches) <= 32 and 1 <= len(rows) <= 32):
        raise ValueError("Expected one to 32 samples per stream")
    if any(b["version"] != 1 or b["run"] != batches[0]["run"] for b in batches):
        raise ValueError("Expected a single version 1 native run")
    times = [1000 * r["t"] for r in rows]
    for series in (times, [b["utc"] for b in batches], [b["mono"] for b in batches]):
        if not all(map(math.isfinite, series)) or any(
            a >= b for a, b in zip(series, series[1:])
        ):
            raise ValueError("Invalid or unordered recording clock")
    # Avoid reusing a reference row across closely spaced native batches.
    # Reject ambiguous windows and rates lacking a preceding native sample.
    eligible = [
        b
        for prev, b in zip(batches, batches[1:])
        if not b["gap"] and b["seq"] == prev["seq"] + 1
    ]
    pairs = []
    for b in eligible:
        matches = [i for i, t in enumerate(times) if abs(t - b["utc"]) < 500]
        if len(matches) != 1:
            continue
        i = matches[0]
        if sum(abs(x["utc"] - times[i]) < 500 for x in eligible) == 1:
            pairs.append((b, rows[i], abs(b["utc"] - times[i])))
    metrics = {}
    for key, unit in UNITS.items():
        delta = []
        for batch, ref, _ in pairs:
            m = batch["metrics"].get(key, {})
            a, b = m.get("value"), ref.get(key)
            if m and m["unit"] != unit:
                raise ValueError("Unit mismatch for " + key)
            if m.get("quality") not in ("Measured", "Derived"):
                continue
            if (
                a is not None
                and b is not None
                and math.isfinite(a)
                and math.isfinite(b)
            ):
                delta.append(abs(a - b))
        metrics[key] = dict(
            unit=unit,
            count=len(delta),
            median_abs=round(statistics.median(delta), 4) if delta else None,
            max_abs=round(max(delta), 4) if delta else None,
        )
    return dict(
        native=len(batches),
        reference=len(rows),
        pairs=len(pairs),
        max_offset_ms=max((dt for _, _, dt in pairs), default=None),
        metrics=metrics,
    )


def replay(folder):
    root = Path("captures").resolve()
    inputs, hashes = [], {}
    for filename in ("native.jsonl", "reference.jsonl"):
        path = (folder / filename).resolve(strict=True)
        if not path.is_relative_to(root) or not path.is_file():
            raise ValueError("Expected a private capture")
        with path.open("rb") as stream:
            data = stream.read((2 << 20) + 1)
        if len(data) > 2 << 20:
            raise ValueError("Recording exceeds 2 MiB")
        hashes[filename] = hashlib.sha256(data).hexdigest()
        lines = data.splitlines()
        if len(lines) > 32:
            raise ValueError("Too many samples")
        inputs.append([json.loads(line) for line in lines])
    report = summarize(*inputs)
    complete = folder / "complete.txt"
    report["comparison_completed"] = (
        not (folder / "interrupted.txt").exists()
        and not (folder / "pending.txt").exists()
        and complete.is_file()
        and complete.stat().st_size == 7
        and complete.read_bytes() == b"compare"
    )
    report["sha256"] = hashes
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    print(json.dumps(replay(parser.parse_args().folder), indent=2))
