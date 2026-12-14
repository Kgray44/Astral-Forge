"""Offline T3 functional windows only. Never open a device or emit its identifiers."""

from collections import Counter
import hashlib
import json
from pathlib import Path
import re
import sys


def require(ok):
    if not ok:
        raise ValueError("unverified T3 receipt")


def verify(rows):
    source = rows[0]["source"]
    require(source in {"pnp", "engines", "dxgi", "nvml", "nvapi", "adl"})
    require(rows[0]["event"] == "requested" and rows[0]["sleeping_target"] is None)
    require(rows[1]["event"] == "locked" and rows[1]["source"] == source)
    require(rows[-1]["event"] == "end" and rows[-1]["incomplete"] is False)
    require(rows[-1]["source"] == source)
    build = rows[1]["sha256"]
    require(
        set(build)
        == {
            "astral-gpu.exe",
            "gpu-admission.exe",
            "Cargo.lock",
            "cost.py",
            "probe.py",
            "lab.py",
            "sensors.py",
            "machine_lease.py",
        }
    )
    require(all(re.fullmatch("[a-f0-9]{64}", h) for h in build.values()))
    require(
        build["machine_lease.py"]
        == "196ec815ccc1709a87a38074a5ecf4d10c6a264a7a66ab78bea7afbd8aa9061a"
    )
    samples = []
    claims = []
    reference = []
    safety = []
    active = None
    discovered = {}
    for i, row in enumerate(rows[2:-1], 2):
        match row["event"]:
            case "t0":
                op = row["operation"]
                c, d = row["free"]
                require(c > (30 << 30) + (64 << 20) and d > 30 << 30)
                claims.append(op)
                active = None if op in ("release", "done", "pnp") else op
            case "first-light":
                require(
                    active == "nvml"
                    and len(reference)
                    == (3 if not safety else (5 if source == "pnp" else 11))
                    and row["reason"] is None
                    and row["values"]["ac"] is True
                )
                safety.append(row["phase"])
            case "acquired":
                name = row["source"]
                require(claims and claims[0] == "pnp" and claims[-1] != "done")
                require(
                    name == "pnp"
                    or (name == source == active and safety == ["preflight"])
                )
                require(row["fault"] is None and row["rediscover"] == 0)
                identity = (row["generation"], row["version"], row["series"])
                if row["operation"] == "discover":
                    require(name not in discovered)
                    discovered[name] = identity
                    continue
                require(row["operation"] == "sample" and discovered[name] == identity)
                require(all(type(n) is int and n > 0 for n in row["quality"].values()))
                require(sum(row["quality"].values()) == row["series"] > 0)
                if name == "pnp":
                    require(rows[i + 1]["event"] == "power")
                    require(row["sequence"] == len(reference) + 1)
                    require(row["quality"] == {"Good": row["series"]})
                else:
                    require(row["sequence"] == len(samples) + 1)
                    samples.append(row)
            case "power":
                require(rows[i - 1].get("source") == "pnp")
                require(row["utc_us"] == rows[i - 1]["captured_us"])
                states = row["states"]
                require(
                    [v for k, v in states.items() if k.startswith("pci.")]
                    == ["D0", "D0"]
                )
                require(sorted(states.values()) == ["D0", "D0", "D3"])
                require(not reference or states == reference[0])
                reference.append(states)
            case _:
                raise ValueError("unexpected event or interrupted trial")
    extra = [] if source == "pnp" else [source, "release"]
    require(claims == ["pnp", "nvml", "release", *extra, "nvml", "release", "done"])
    require(safety == ["preflight", "postflight"])
    require(len(reference) == (10 if source == "pnp" else 16))
    require(len(samples) == (0 if source == "pnp" else 3))
    require(
        rows[-1]["outcome"]
        == {
            k: "already-D0" if v == "D0" else "no-transition-observed"
            for k, v in reference[0].items()
        }
    )
    quality = Counter()
    for sample in samples:
        quality.update(sample["quality"])
    return {
        "source": source,
        "power_checks": len(reference),
        "candidate_quality": quality,
    }


def review(files):
    require(1 <= len(files) <= 30)
    trials = set()
    last = 0
    build = None
    result = []
    for path in files:
        with Path(path).open("rb") as stream:
            data = stream.read(65537)
        require(0 < len(data) <= 65536)
        rows = list(map(json.loads, data.splitlines()))
        require(len(rows) >= 2)
        trial = rows[0]["trial"]
        require(trial and trial not in trials)
        trials.add(trial)
        for row in rows:
            require(
                row["trial"] == trial
                and type(row["monotonic_ns"]) is int
                and row["monotonic_ns"] >= last
            )
            last = row["monotonic_ns"]
        record = {"sha256": hashlib.sha256(data).hexdigest()}
        if rows[-1]["event"] != "end" or rows[-1].get("incomplete") is not False:
            record["excluded"] = True
        else:
            record.update(verify(rows))
            if build is None:
                build = rows[1]["sha256"]
            require(build == rows[1]["sha256"])
        result.append(record)
    return result


if __name__ == "__main__":
    try:
        print(json.dumps(review(sys.argv[1:]), allow_nan=False, indent=2))
    except (ValueError, KeyError, IndexError, TypeError, OSError, RecursionError):
        sys.exit("Cannot verify T3 receipts. Preserve the original inputs privately.")
