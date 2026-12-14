"""Offline evidence checks. Never grants admission, starts experiments or changes status."""

import json
import math
from pathlib import Path
import statistics
import sys
from datetime import date

ROOT = Path(__file__).resolve().parents[1]
MODES = ("passive", "standard", "engineering", "benchmark", "diagnostic")
FIELDS = (
    "cpu_percent",
    "rss_bytes",
    "handles",
    "write_bytes",
    "disk_growth_bytes",
    "dgpu_wakes",
    "energy_j",
    "sample_delay_p95_us",
    "lost_events",
    "queue_peak",
    "queue_growth",
    "ui_frame_p95_us",
    "ui_hidden_draws",
    "db_append_p95_us",
    "db_query_p95_us",
    "db_bytes",
)
STATES = {
    "planned",
    "implemented",
    "synthetic verification passed",
    "recorded-data verification passed",
    "physical verification passed",
    "qualified",
    "unsupported",
    "blocked",
}
GATES = {
    "synthetic",
    "recorded",
    "physical",
    "integrated",
    "overhead",
    "safety",
    "license",
    "review",
}


def evidence(path):
    if (
        not isinstance(path, str)
        or Path(path).is_absolute()
        or ".." in Path(path).parts
    ):
        raise ValueError("invalid evidence path")
    f = (ROOT / path).resolve()
    if not f.is_relative_to(ROOT) or not f.is_file() or not f.stat().st_size:
        raise ValueError("missing local evidence")


def validate(data):
    if set(data["states"]) != STATES or len(data["states"]) != len(STATES):
        raise ValueError("unknown acceptance states")
    if set(data["gates"]) != GATES or not all(data["gates"].values()):
        raise ValueError("incomplete gates")
    seen = set()
    owners = set()
    for r in data["records"]:
        env = data["environments"][r["environment"]]
        owners.add(r["owner"])
        key = (r["provider"], r["version"], r["environment"], r["target"])
        if key in seen or r["state"] not in data["states"]:
            raise ValueError("duplicate or unknown record")
        seen.add(key)
        if date.fromisoformat(r["date"]) > date.fromisoformat(data["asOf"]):
            raise ValueError("verification after registry date")
        if not all(
            r[k]
            for k in (
                "method",
                "provider",
                "dependency",
                "evidence",
                "privileges",
                "criterion",
                "target",
            )
        ):
            raise ValueError("incomplete record")
        if not all(
            isinstance(r[k], list) for k in ("conflicts", "supported", "evidence")
        ):
            raise ValueError("invalid record")
        if r["state"] in ("blocked", "unsupported") and not r.get("reason"):
            raise ValueError("missing reason")
        for path in r["evidence"]:
            evidence(path)
        gates = set(r["passed"])
        minimum = {
            "qualified": GATES,
            "synthetic verification passed": {"synthetic"},
            "recorded-data verification passed": {"recorded"},
            "physical verification passed": {"physical"},
        }
        if gates - GATES or not minimum.get(r["state"], set()) <= gates:
            raise ValueError("unsupported promotion")
        for gate, path in r["passed"].items():
            evidence(path)
            if gate == "physical" and not (
                env["hardware"]
                and env["os"]
                and env["firmware"]
                and env["drivers"]
                and all(env["drivers"].values())
                and env["driverEvidence"]
                and r["supported"]
                and r["version"]
                and path.startswith("docs/evidence/")
            ):
                raise ValueError("physical evidence needs a device-specific receipt")
            if gate == "physical":
                evidence(env["driverEvidence"])
    if not {f"T{i}" for i in range(10)} <= owners:
        raise ValueError("missing workstream")
    return len(seen)


def metric(x, key):
    if x is None:
        return None
    if type(x) not in (int, float) or not math.isfinite(x) or abs(x) > 2**53 - 1:
        raise ValueError("invalid measurement")
    if x < 0 and key not in ("disk_growth_bytes", "queue_growth"):
        raise ValueError("negative measurement")
    if key == "cpu_percent" and x > 100:
        raise ValueError("CPU must be normalized")
    return x


def paired(rows):
    if not 3 <= len(rows) <= 30:
        raise ValueError("need 3 to 30 matched pairs")
    seen = set()
    deltas = {k: [] for k in FIELDS}
    identity = None
    for pair in rows:
        if not pair["id"] or pair["id"] in seen:
            raise ValueError("missing or repeated trial")
        seen.add(pair["id"])
        for arm in ("baseline", "candidate"):
            r = pair[arm]
            context = tuple(
                r[k]
                for k in (
                    "mode",
                    "environment",
                    "workload",
                    "duration_us",
                    "logical_cpus",
                    "ui",
                    "config",
                )
            )
            if r["complete"] is not True or r["mode"] not in MODES or not all(context):
                raise ValueError("incomplete or unidentified trial")
            if any(
                type(n) is not int or n <= 0
                for n in (r["logical_cpus"], r["duration_us"])
            ):
                raise ValueError("bad denominator")
            if identity is None:
                identity = context
            if identity != context:
                raise ValueError("unmatched trial context")
        for k in FIELDS:
            a, b = (metric(pair[arm][k], k) for arm in ("baseline", "candidate"))
            if a is not None and b is not None:
                deltas[k].append(b - a)
    report = {}
    for k, v in deltas.items():
        report[k] = {
            "pairs": len(v),
            "missing": len(rows) - len(v),
            "mean_delta": None,
            "sd": None,
        }
        if len(v) == len(rows):
            report[k].update(mean_delta=statistics.mean(v), sd=statistics.stdev(v))
    return report


if __name__ == "__main__":
    try:
        if len(sys.argv) == 1:
            print(
                validate(
                    json.loads(
                        (ROOT / "qualification/registry.json").read_text(
                            encoding="utf8"
                        )
                    )
                ),
                "acceptance records checked",
            )
        elif len(sys.argv) == 2:
            with open(sys.argv[1], "rb") as stream:
                payload = stream.read((1 << 20) + 1)
            if len(payload) > 1 << 20:
                raise ValueError("receipt too large")
            print(json.dumps(paired(json.loads(payload)), allow_nan=False, indent=2))
        else:
            raise ValueError("supply one private trial report or no arguments")
    except (ValueError, KeyError, TypeError, OverflowError, RecursionError, OSError):
        sys.exit(
            "Invalid registry or comparison evidence. Check the qualification guide."
        )
