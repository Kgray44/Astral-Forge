"""Check recorded T2 thermal display timing. No live acquisition or admission."""

import argparse
import hashlib
from collections import Counter
import json
from pathlib import Path

from thermal_freshness import CPU, GPU, PROVIDER, SECOND, CpuContinuity, Publisher


def binding(catalog, key, boot):
    """Match the AERO device, current field and unit before using its cadence."""
    group, original = key.split(":")
    anchor = PROVIDER + "/" + hashlib.sha256(group.encode("ascii")).hexdigest()
    label, name, taxonomy = {
        CPU: ("CPU [#0]: AMD Ryzen AI 7 350: Enhanced", "CPU (Tctl/Tdie)",
              "cpu.temperature.tctl_tdie.report"),
        GPU: ("dGPU [#0]: NVIDIA GeForce RTX 5070 Laptop", "GPU Temperature",
              "gpu.temperature.core.report"),
    }[key]
    device, = (d for d in catalog["devices"] if d["local_id"] == group)
    metric, = (m for m in catalog["metrics"] if m["id"] == key)
    if (catalog["dependencies"].get("HWiNFO_SENS_SM2") != "Available"
            or catalog["provider_version"] != "0.1.0/SM2.1"
            or catalog["provider"] != PROVIDER or device["label"] != label
            or device["kind"] != "Sensor" or device["state"] != "Available"
            or device["anchor"] != {"Boot": {"boot": boot, "key": anchor}}
            or metric["original_id"] != original or metric["device"] != group
            or metric["source"] != PROVIDER):
        raise ValueError("SM2 field or anchor changed")
    # The early mobile catalog tagged this field as generic vendor data.
    # Keep its omission visible without upgrading its recorded semantics.
    if key == GPU and metric["taxonomy"] == "vendor.temperature":
        return None
    if (metric["name"] != name or metric["taxonomy"] != taxonomy
            or metric["semantics"] != f"{taxonomy}/{original}"
            or metric["verification"] not in ("Observed", "Recorded")
            or metric["unit"] != "°C" or metric["original_unit"] != "°C"
            or metric["kind"] != "Gauge" or metric["state"] != "Available"
            or not metric["description"].startswith("HWiNFO SM2 type 1, current,")):
        raise ValueError("Unrecognized AERO temperature source")
    cadence = metric["cadence"]
    expected = {"min_us": SECOND, "default_us": 2 * SECOND,
                "max_us": 60 * SECOND, "stale_us": 10 * SECOND}
    if cadence != expected or any(type(v) is not int for v in cadence.values()):
        raise ValueError("Unexpected SM2 cadence")
    return Publisher(key, cadence["default_us"], cadence["stale_us"])


def review(batches, catalog=None):
    # Reduced watch receipts contain one series and no full descriptor.
    # Count timing only. Never reconstruct a device or qualify its readings.
    counts = Counter()
    feeds = {}
    ages = []
    max_between = 0
    generation = None
    timing = CpuContinuity()
    for b in batches:
        if b is None:
            counts["unavailable"] += 1
            feeds.clear()
            timing.invalidate()
            continue
        if b["generation"] != generation or not feeds:
            if not b["gap"] or (generation is not None and b["generation"] <= generation):
                raise ValueError("Missing SM2 rediscovery boundary")
            generation = b["generation"]
            if catalog is None:
                feeds = {CPU: Publisher(CPU, 2 * SECOND, 10 * SECOND)}
            else:
                if generation != catalog["generation"]:
                    raise ValueError("Changed SM2 catalog")
                for key in (CPU, GPU):
                    source = binding(catalog, key, b["stamp"]["boot"])
                    if source is None:
                        counts["unclassified_gpu_series"] += 1
                    else:
                        feeds[key] = source
            counts["generations"] += 1
        if catalog and b["provider_version"] != catalog["provider_version"]:
            raise ValueError("Changed SM2 adapter")
        counts["gaps"] += int(b["gap"])
        for key, feed in feeds.items():
            # Check the old value just before the next observed packet, too.
            # This catches silence between otherwise good, low-age samples.
            before = b["stamp"]["mono_us"] - 1
            if feed.value is not None:
                max_between = max(max_between, before - feed.tick)
                if feed.read(before) is None:
                    counts["silent_expiries"] += 1
            if key == CPU:
                # The tapes record the batch stamp, not an independent delivery
                # timestamp. These counts are optimistic offline bounds only.
                status = timing.update(feed, b, b["stamp"]["mono_us"])
                counts["nominal_" + status] += 1
                value = feed.value
            else:
                value = feed.update(b)
            if value is None:
                counts["cleared"] += 1
            else:
                counts["cpu_current" if key == CPU else "gpu_current"] += 1
                ages.append(b["stamp"]["mono_us"] - feed.tick)
    if not ages:
        raise ValueError("No current samples")
    return dict(scope="catalog" if catalog else "timing only", **counts,
                age_range_us=[min(ages), max(ages)], max_between_us=max_between)


def _replay(path):
    with path.open("rb") as stream:
        raw = stream.read((8 << 20) + 1)
    if len(raw) > 8 << 20:
        raise ValueError("Oversize recording")
    if path.suffix == ".json":
        tape = json.loads(raw)
        body = tape["body"]
        tape_id = body.get("id")
        if (type(tape["version"]) is not int or tape["version"] != 1
                or not isinstance(tape_id, str) or not tape_id.strip()
                or any(ord(c) < 32 or 127 <= ord(c) <= 159 for c in tape_id)
                or len(tape_id.encode("utf-8")) > 512
                or body["closed"] is not True or not isinstance(body["catalog"], dict)
                or type(body["catalog"]["generation"]) is not int
                or not isinstance(body["batches"], list) or not 1 <= len(body["batches"]) <= 4096
                or any(not isinstance(b, dict) for b in body["batches"])):
            raise ValueError("Expected a closed v1 tape")
        return review(body["batches"], body["catalog"])
    rows = [json.loads(line) for line in raw.splitlines()]
    if not rows:
        raise ValueError("Empty watch log")
    lifecycle = "state" in rows[0]
    if lifecycle:
        timestamps = [row["time_ns"] for row in rows]
        if (any(type(t) is not int or t < 0 for t in timestamps)
                or any(a >= b for a, b in zip(timestamps, timestamps[1:]))):
            raise ValueError("Unordered lifecycle receipt")
        end = rows.pop()
        if (end.get("stop") != {"Ok": "Stopped"} or type(end.get("exit")) is not int
                or end["exit"] != 0 or "state" in end):
            raise ValueError("Incomplete lifecycle receipt")
    batches = []
    for row in rows:
        if lifecycle != ("state" in row):
            raise ValueError("Mixed log formats")
        if row.get("discover") == {"Err": "Unavailable"}:
            if not lifecycle or row["state"] != "Unavailable" or "reply" in row or "sample" in row:
                raise ValueError("Inconsistent discovery loss")
            batches.append(None)
            continue
        health = row["health"]["Ok"]["Health"]
        period = health["diagnostics"]["polling_period_raw"]
        if type(period) is not int or period != 2000:
            raise ValueError("Unrecognized watch period")
        if ("reply" in row) != lifecycle or ("sample" in row) == lifecycle:
            raise ValueError("Ambiguous watch packet")
        batch = row["reply" if lifecycle else "sample"]["Ok"]["Batch"]
        sample, = batch["samples"]
        if lifecycle and row["state"] != sample["quality"]:
            raise ValueError("Inconsistent watch status")
        if sample["quality"] == "Good" and (
            health["state"] != "Available" or health.get("last_fault") is not None
        ):
            raise ValueError("Inconsistent watch health")
        batches.append(batch)
    return review(batches)


def replay(path):
    """Project selected fields only. Validate the original tape with the SDK separately."""
    try:
        return _replay(path)
    except (KeyError, TypeError, IndexError, AttributeError, OverflowError, RecursionError) as exc:
        raise ValueError("Malformed SM2 record") from exc


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("receipt", type=Path)
    print(json.dumps(replay(parser.parse_args().receipt)))
