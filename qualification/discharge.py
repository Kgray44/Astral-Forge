"""Analyse closed pack-side discharge measurements. Never opens a device or app."""

from fractions import Fraction
from hashlib import sha256
import json
import re
import statistics
import sys

if __package__:
    from .cost_sessions import digest, unique_fields
    from .cost_windows import SECOND, integer, require
else:
    from cost_sessions import digest, unique_fields
    from cost_windows import SECOND, integer, require


SOURCE = "hardware.platform"
FIELDS = {"PowerState": "bitmask", "Capacity": "mWh", "Rate": "mW",
          "FullChargedCapacity": "mWh", "Voltage": "mV"}
OPTIONAL = {"BatteryTemperature": "0.1 K", "CycleCount": "cycles", "DesignedCapacity": "mWh"}
CADENCE = dict(min_us=5*SECOND, default_us=30*SECOND, max_us=300*SECOND, stale_us=90*SECOND)
CLEAR = ("attended", "owner_approved_discharge", "unplugged_throughout",
         "matched_conditions", "no_gpu_poll", "no_sleep_or_gap", "exclusive",
         "thermal", "watchdog", "visible_stop", "fresh_publisher",
         "independent_non_waking_meter", "clean_exit", "released")


def whole(n):
    require(type(n) in (float, int) and abs(n) < 2**53 and int(n) == n, "bad gauge")
    return int(n)


def catalog_ids(catalog, plan):
    # The T2 key includes the interface *and* the battery tag. Do not
    # infer pack continuity from model, name, voltage or design capacity.
    pack = digest(plan["pack"])
    key = SOURCE + "/" + sha256(pack.encode("ascii")).hexdigest()
    device, = catalog["devices"]
    require(device["local_id"] == pack and device["kind"] == "Battery"
            and device["state"] == "Available"
            and device["anchor"] == {"Boot": {"boot": plan["boot"], "key": key}},
            "pack changed")
    require(catalog["provider"] == SOURCE
            and catalog["provider_version"] == plan["version"]
            and integer(catalog["generation"], 1), "wrong provider")
    ids = {}
    names = set()
    require(catalog['modes'] == ['Poll'], 'not a polling catalog')
    for d in catalog["metrics"]:
        field = d["original_id"]
        require(field in FIELDS or field in OPTIONAL, "unknown field")
        require(field not in names and d["id"] not in ids and d["device"] == pack
                and d["id"] == pack + ":" + field
                and d["taxonomy"] == "battery.windows"
                and d["semantics"] == "battery.windows/" + field
                and d["original_unit"] == d["unit"] == (FIELDS | OPTIONAL)[field]
                and d["source"] == SOURCE and d["class"] == "DriverReport"
                and d["kind"] == "Gauge" and d["cadence"] == CADENCE
                and (field in OPTIONAL or d["state"] == "Available")
                and d["verification"] == "Observed", "unsupported descriptor")
        names.add(field)
        ids[d["id"]] = field
    require(names == (FIELDS | OPTIONAL).keys(), "incomplete catalog")
    return ids


def observation(batch, ids, plan):
    values = {}
    ages, seen = set(), set()
    for s in batch["samples"]:
        require(s["id"] in ids and s["id"] not in seen, "unknown or duplicate sample")
        seen.add(s["id"])
        name = ids[s["id"]]
        if name in OPTIONAL:
            continue
        require(name not in values and s["quality"] == "Good"
                and type(s["value"]) is dict and set(s["value"]) == {"Gauge"}
                and s["uncertainty"] is None and integer(s["interval_us"])
                and s["interval_us"] == 0 and integer(s["age_us"])
                and s["age_us"] < 90 * SECOND, "unusable pack sample")
        ages.add(s["age_us"])
        values[name] = whole(s["value"]["Gauge"])
    require(values.keys() == FIELDS.keys() and len(ages) == 1, "mixed snapshot")
    cap = values["Capacity"]
    full = values["FullChargedCapacity"]
    # Only BATTERY_DISCHARGING alone. Exclude online, charging, critical
    # and unknown flags, zero or unavailable voltage and rate sentinels.
    require(values["PowerState"] == 2 and -(2**31) < values["Rate"] < 0
            and 0 < values["Voltage"] < 2**32 - 1, "not pure discharge")
    require(0 < cap <= full == plan["full_mwh"] < 2**32 - 1
            and plan["low_pct"] * full < 100 * cap <= plan["high_pct"] * full,
            "charge band or pack capacity changed")
    stamp = batch["stamp"]
    age = ages.pop()
    require(stamp["boot"] == plan["boot"] and integer(stamp["mono_us"], age + 1)
            and integer(stamp["utc_us"], age + 1), "clock mismatch")
    return stamp["mono_us"] - age, stamp["utc_us"] - age, cap


def watts(energy_uj, elapsed_us, endpoint_uj, clock_us):
    # Both endpoints may be wrong in opposite directions. Do not shrink
    # the worst-case bound with sample count or combine it with pair SD.
    error = 2 * endpoint_uj
    dt = 2 * clock_us
    require(energy_uj > error and elapsed_us > dt, "below resolution")
    return (Fraction(energy_uj, elapsed_us),
            Fraction(energy_uj - error, elapsed_us + dt),
            Fraction(energy_uj + error, elapsed_us - dt))


def fingerprint(value):
    encoded = json.dumps(value, sort_keys=True, separators=(",", ":"), allow_nan=False)
    return sha256(encoded.encode("ascii")).hexdigest()


def measure(arm, plan, role, previous, used):
    require(arm["role"] == role and arm["package"] == plan[role]
            and arm["environment"] == plan["environment"]
            and arm["meter"] == plan["meter"]
            and arm["plan_sha256"] == fingerprint(plan)
            and all(arm["checks"][key] is True for key in CLEAR),
            "incomplete discharge arm")
    for k in ("receipt", "meter_receipt", "publisher_receipt"):
        h = digest(arm[k])
        require(h not in used, "reused evidence")
        used.add(h)
    require(fingerprint([arm["receipt"], arm["meter_receipt"], arm["publisher_receipt"],
                         arm["points"]]) == arm["alignment"], "changed witness series")
    tape = arm["tape"]
    name = tape["body"]["id"]
    require(type(name) is str and name.strip() and len(name.encode()) <= 512
            and not re.search(r"[\x00-\x1f\x7f-\x9f]", name), "bad tape ID")
    require(type(tape["version"]) is int and tape["version"] == 1
            and tape["body"]["closed"] is True
            and fingerprint(tape) == arm["receipt"], "unverified tape")
    cat = tape["body"]["catalog"]
    ids = catalog_ids(cat, plan)
    start = arm["start_us"]
    end = arm["end_us"]
    require(integer(start, previous + 1) and integer(end, start + 1)
            and end - start <= plan["maximum_us"], "arm overlap or timeout")
    require(2 <= len(arm["points"]) <= 256, "bad point count")
    run = None
    last = None
    for point, batch in zip(arm["points"], tape["body"]["batches"], strict=True):
        stamp = batch["stamp"]
        seq = batch["sequence"]
        require(batch["provider"] == SOURCE and batch["provider_version"] == plan["version"]
                and integer(batch["generation"], 1) and batch["generation"] == cat["generation"]
                and integer(seq, 2) and batch["gap"] is False
                and type(stamp["run"]) is str and stamp["run"].strip(),
                "missing continuity")
        mono, utc, cap = observation(batch, ids, plan)
        # External instrument and publisher freshness witness are normalized
        # to the same boot clock by the independent reader, outside this tool.
        tick = point["publisher_us"]
        t = point["meter_us"]
        energy = point["meter_uj"]
        require(integer(t, start) and t <= end and integer(energy)
                and integer(tick, start) and tick <= mono <= stamp["mono_us"] <= end
                and mono - tick <= plan["clock_us"]
                and abs(t - mono) <= plan["clock_us"]
                and stamp["mono_us"] - mono <= plan["clock_us"], "unmatched acquisition")
        if last is None:
            run = stamp["run"]
            first = mono, cap, t, energy, utc
        else:
            m, wall, c, mt, e, number, publisher, raw_m, raw_utc = last
            # Check the actual T2 boundary before the independently measured
            # witness tolerance. Neither can relax the other.
            dt = stamp["mono_us"] - raw_m
            require(0 < dt <= CADENCE["stale_us"]
                    and abs(stamp["utc_us"] - raw_utc - dt) <= 500_000,
                    "hardware.platform discontinuity")
            require(stamp["run"] == run and seq == number + 1 and tick > publisher
                    and 5 * SECOND <= mono - m <= plan["max_step_us"]
                    and utc > wall and abs((utc - wall) - (mono - m)) <= 2 * plan["clock_us"]
                    and t > mt and energy >= e and cap <= c, "gap or regression")
        last = mono, utc, cap, t, energy, seq, tick, stamp["mono_us"], stamp["utc_us"]
    m, c, mt, e, wall = first
    require(abs((utc - wall) - (mono - m)) <= 2 * plan["clock_us"], "clock drift")
    require(abs(mono - m - plan["duration_us"]) <= plan["clock_us"], "duration changed")
    pack = watts((c - cap) * 3_600_000, mono - m, plan["pack_error_mwh"] * 3_600_000, plan["clock_us"])
    meter = watts(energy - e, t - mt, plan["meter_error_uj"],
                  plan["clock_us"])
    require(pack[1] <= meter[2] and meter[1] <= pack[2], "energy references disagree")
    return end, {"pack": pack, "meter": meter}


def compare(study):
    plan = study["plan"]
    require(type(study["version"]) is int and study["version"] == 1
            and type(plan["synthetic"]) is bool
            and plan["scope"] == "single-pack-discharge"
            and type(plan["boot"]) is str and plan["boot"].strip()
            and re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+/poclass\.1", plan["version"]),
            "unknown discharge study")
    for k in ("pack", "meter", "environment", "candidate", "protocol"):
        digest(plan[k])
    require(plan["baseline"] is None or digest(plan["baseline"]) != plan["candidate"],
            "invalid baseline")
    for k in ("full_mwh", "low_pct", "high_pct", "maximum_us", "duration_us",
              "max_step_us", "clock_us", "pack_error_mwh", "meter_error_uj"):
        require(integer(plan[k], 1), "missing measurement limits")
    require(plan["low_pct"] < plan["high_pct"] <= 100
            and 5 * SECOND <= plan["max_step_us"] < 90 * SECOND
            and 4 * plan["clock_us"] < 5 * SECOND
            and 5 * SECOND <= plan["duration_us"] <= plan["maximum_us"],
            "invalid measurement limits")
    pairs = study["pairs"]
    require(3 <= len(pairs) <= 32, "insufficient or excessive pairs")
    used, previous = set(), 0
    deltas = {"pack": [], "meter": []}
    for i, pair in enumerate(pairs):
        order = ("baseline", "candidate") if i % 2 == 0 else ("candidate", "baseline")
        measured = {}
        for role, arm in zip(order, pair, strict=True):
            previous, measured[role] = measure(arm, plan, role, previous, used)
        for key in deltas:
            b, lo, hi = measured["baseline"][key]
            c, lower, upper = measured["candidate"][key]
            deltas[key].append((c - b, lower - hi, upper - lo))
    result = {}
    signs = []
    for key, rows in deltas.items():
        diff, minimum, maximum = zip(*rows)
        result[key] = dict(mean_delta_w=float(statistics.mean(diff)),
                           sample_sd_w=float(statistics.stdev(diff)),
                           bounds_w=[float(statistics.mean(minimum)),
                                     float(statistics.mean(maximum))],
                           pairs_w=[tuple(map(float, row)) for row in rows])
        signs.extend(1 if lo > 0 else -1 if hi < 0 else 0 for _, lo, hi in rows)
    direction = "unresolved"
    if len(set(signs)) == 1 and signs[0]:
        direction = "higher" if signs[0] > 0 else "lower"
    return dict(synthetic=plan['synthetic'], direction=direction, candidate_minus_baseline=result)


if __name__ == "__main__":
    try:
        require(len(sys.argv) == 2, "expected one receipt")
        with open(sys.argv[1], "rb") as stream:
            raw = stream.read(4 * 1024 * 1024 + 1)
        require(len(raw) <= 4 * 1024 * 1024, "invalid input")
        report = compare(json.loads(raw, object_pairs_hook=unique_fields))
        print(json.dumps(report, allow_nan=False, indent=2))
    except (ValueError, KeyError, TypeError, OverflowError, IndexError, RecursionError, OSError):
        sys.exit("Invalid or incomplete private discharge evidence.")
