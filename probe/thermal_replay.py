"""Check recorded T2 thermal display timing. No live acquisition or admission."""

import argparse
from collections import Counter
import json
from pathlib import Path

from thermal_freshness import CPU, GPU, PROVIDER, SECOND, CpuContinuity, Publisher


def binding(catalog, key, boot):
    """Match the AERO device, current field and unit before using its cadence."""
    group = key.split(":")[0]
    label, name, taxonomy = {
        CPU: ("CPU [#0]: AMD Ryzen AI 7 350: Enhanced", "CPU (Tctl/Tdie)",
              "cpu.temperature.tctl_tdie.report"),
        GPU: ("dGPU [#0]: NVIDIA GeForce RTX 5070 Laptop", "GPU Temperature",
              "gpu.temperature.core.report"),
    }[key]
    device, = (d for d in catalog["devices"] if d["local_id"] == group)
    metric, = (m for m in catalog["metrics"] if m["id"] == key)
    # The early mobile catalog tagged this field as generic vendor data.
    # Keep its omission visible without upgrading its recorded semantics.
    if key == GPU and metric["taxonomy"] == "vendor.temperature":
        return None
    if (catalog["provider"] != PROVIDER or device["label"] != label
            or device["anchor"]["Boot"]["boot"] != boot
            or metric["source"] != PROVIDER or metric["device"] != group
            or metric["name"] != name or metric["taxonomy"] != taxonomy
            or metric["unit"] != "°C" or metric["original_unit"] != "°C"
            or metric["kind"] != "Gauge" or metric["state"] != "Available"
            or not metric["description"].startswith("HWiNFO SM2 type 1, current,")):
        raise ValueError("Unrecognized AERO temperature source")
    cadence = metric["cadence"]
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


def replay(path):
    with path.open("rb") as stream:
        raw = stream.read((8 << 20) + 1)
    if len(raw) > 8 << 20:
        raise ValueError("Oversize recording")
    if path.suffix == ".json":
        tape = json.loads(raw)
        body = tape["body"]
        if tape["version"] != 1 or body["closed"] is not True:
            raise ValueError("Expected a closed v1 tape")
        return review(body["batches"], body["catalog"])
    rows = [json.loads(line) for line in raw.splitlines()]
    if "state" in rows[0]:
        end = rows.pop()
        if end["stop"] != {"Ok": "Stopped"} or end["exit"] != 0:
            raise ValueError("Incomplete lifecycle receipt")
    batches = []
    for row in rows:
        if row.get("discover") == {"Err": "Unavailable"}:
            batches.append(None)
            continue
        health = row["health"]["Ok"]["Health"]
        if health["diagnostics"]["polling_period_raw"] != 2000:
            raise ValueError("Unrecognized watch period")
        batch = (row.get("reply") or row["sample"])["Ok"]["Batch"]
        sample, = batch["samples"]
        if sample["quality"] == "Good" and health["state"] != "Available":
            raise ValueError("Inconsistent watch health")
        batches.append(batch)
    return review(batches)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("receipt", type=Path)
    print(json.dumps(replay(parser.parse_args().receipt)))
