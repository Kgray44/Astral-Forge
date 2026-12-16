"""Validate closed AC cost receipts. No process, device or admission entry point."""

import json
import re
import statistics
import sys

if __package__:
    from .cost_windows import SECOND, STATES, integer, require, summarize
    from .review import FIELDS, MODES, bounds, check_isolation
else:
    from cost_windows import SECOND, STATES, integer, require, summarize
    from review import FIELDS, MODES, bounds, check_isolation


LIMIT = 1 << 20
# These are charges to the application tree only, never whole-machine counters.
CHARGES = ("cpu_percent", "rss_bytes", "handles", "write_bytes")
GATES = (
    "owner_approved",
    "exclusive",
    "ac",
    "storage",
    "thermal",
    "t0",
    "watchdog",
    "visible_stop",
    "quiet",
    "cleanup_verified",
    "released",
)


def digest(value):
    require(
        isinstance(value, str) and re.fullmatch("[0-9a-f]{64}", value), "bad digest"
    )
    return value


def unique(seen, value):
    require(isinstance(value, str) and value.strip() and value not in seen, "reused ID")
    seen.add(value)


def validate_ack(obs, start, end, clean):
    """Bind every observation, including settle and final recheck, to this arm."""
    mode = obs["mode"]
    idle = mode == "idle"
    expected = ("none", None, False) if idle else STATES[mode]
    ack = obs["ack"]
    require(
        ack["arm"] == obs["arm"]
        and ack["mode"] == mode
        and ack["window"] == expected[0]
        and ack["suspended"] is expected[1]
        and ack["paused"] is expected[2]
        and ack["tree"] == ("absent" if idle else "stable")
        and ack["continuous"] is True,
        "arm state not confirmed",
    )
    warm = obs["warmup"]
    points = obs["points"]
    require(
        type(warm) is list
        and type(points) is list
        and points
        and all(type(p) is list and p for p in points)
        and integer(obs["ready_us"]),
        "missing samples",
    )
    times = warm + [p[0] for p in points]
    require(
        20 <= len(warm)
        and 41 <= len(points)
        and len(times) <= 160
        and all(integer(t) for t in times)
        and obs["ready_us"] == warm[0]
        and 10 * SECOND <= start - warm[0] < 10_500_000
        and warm[-1] - warm[0] < 10 * SECOND
        and (start, end) == (points[0][0], points[-1][0])
        and 20 * SECOND <= end - start < 20_500_000,
        "invalid coverage",
    )
    # Each check precedes its snapshot, after the previous snapshot. The
    # independent final check follows the last point, before any teardown.
    stamps = ack["checks_us"]
    require(type(stamps) is list and len(stamps) == len(times) + 1, "missing checks")
    previous = None
    for stamp, t in zip(stamps, times):
        require(
            integer(stamp)
            and 0 <= t - stamp <= 500_000
            and (previous is None or previous < stamp <= t <= previous + 500_000),
            "late, stale or reordered check",
        )
        previous = t
    require(
        integer(stamps[-1]) and end < stamps[-1] <= min(end + 500_000, clean),
        "missing final check",
    )
    if idle:
        require(all(len(p) == 1 for p in points), "idle has process data")
        return dict.fromkeys(CHARGES, 0)
    return summarize(obs)


def compare_sessions(study):
    """Only three independently approved AB, BA, AB sessions on one boot."""
    require(type(study["version"]) is int and study["version"] == 2, "bad version")
    require(type(study["synthetic"]) is bool, "missing evidence class")
    rows = study["pairs"]
    require(type(rows) is list and len(rows) == 3, "need three pairs")
    sessions, arms, evidence = set(), set(), set()
    last = 0
    spans, busy = [], []
    setup = rows[0]["setup"]
    require(
        setup["mode"] in MODES
        and setup["workload"] == "quiet-idle"
        and setup["clock"] == "boot-qpc-us"
        and integer(setup["logical_cpus"], 1),
        "unsupported setup",
    )
    for k in ("boot", "environment", "observer", "plan"):
        digest(setup[k])
    roles = ("baseline", "candidate")
    scope = tuple(setup[k]["mode"] for k in roles)
    require(
        scope == ("idle", "collector") or scope[0] == scope[1] in STATES,
        "unmatched UI",
    )
    for role in roles:
        spec = setup[role]
        if spec["mode"] == "idle":
            require(spec["package"] is None, "idle has a package")
        else:
            digest(spec["package"])
    deltas = {k: [] for k in CHARGES}
    for i, pair in enumerate(rows):
        require(
            pair["setup"] == setup and integer(pair["setup"]["logical_cpus"], 1),
            "changed setup",
        )
        unique(sessions, pair["session"])
        for k in ("approval_sha256", "supervisor_sha256"):
            unique(evidence, digest(pair[k]))
        require(all(pair.get(k) is True for k in GATES), "guard or release missing")
        begin, approved, released = bounds(pair["lease_us"], 3)
        require(
            last < begin <= approved < released and released - begin <= 170 * SECOND,
            "unbounded or overlapping lease",
        )
        last = released
        spans.append((begin, released))
        check_isolation([pair])
        require(type(pair["busy_us"]) is list, "missing interference record")
        busy.extend(bounds(interval, 2) for interval in pair["busy_us"])
        order = roles if i % 2 == 0 else roles[::-1]
        cursor = approved
        results = {}
        for role in order:
            entry = pair[role]
            require(
                not set(FIELDS).intersection(entry), "unexpected precomputed metrics"
            )
            require(
                entry["mode"] == setup["mode"]
                and entry["workload"] == setup["workload"]
                and entry["environment"] == setup["environment"]
                and entry["config"] == setup["plan"]
                and integer(entry["logical_cpus"], 1)
                and entry["logical_cpus"] == setup["logical_cpus"],
                "unmatched arm setup",
            )
            unique(evidence, digest(entry["receipt_sha256"]))
            obs = entry["observation"]
            unique(arms, obs["arm"])
            unique(evidence, digest(obs["ack"]["sha256"]))
            pre, start, end, clean = bounds(entry["window_us"], 4)
            results[role] = validate_ack(obs, start, end, clean)
            require(
                entry["session"] == pair["session"]
                and entry["role"] == role
                and entry["package"] == setup[role]["package"]
                and obs["mode"] == setup[role]["mode"]
                and integer(obs["logical_cpus"], 1)
                and obs["logical_cpus"] == setup["logical_cpus"]
                and cursor <= pre <= obs["ack"]["checks_us"][0] <= obs["ready_us"]
                and end < clean <= released
                and entry["duration_us"] == 20 * SECOND
                and integer(entry["duration_us"])
                and all(
                    entry.get(k) is True
                    for k in ("admitted", "isolated", "complete", "cleanup_verified")
                ),
                "wrong arm, timing or admission",
            )
            cursor = clean
        for k in CHARGES:
            deltas[k].append(results["candidate"][k] - results["baseline"][k])
    for a, b in busy:
        require(not any(a < end and b > start for start, end in spans), "interference")
    return {
        "scope": "application tree only",
        "synthetic": study["synthetic"],
        "modes": list(scope),
        "pairs": 3,
        "charges": {
            k: dict(deltas=v, mean_delta=statistics.mean(v), sd=statistics.stdev(v))
            for k, v in deltas.items()
        },
    }


def unique_fields(items):
    obj = dict(items)
    require(len(obj) == len(items), "duplicate JSON field")
    return obj


if __name__ == "__main__":
    try:
        require(len(sys.argv) == 2, "expected one receipt")
        with open(sys.argv[1], "rb") as stream:
            raw = stream.read(LIMIT + 1)
        require(len(raw) <= LIMIT, "oversized evidence")
        result = compare_sessions(json.loads(raw, object_pairs_hook=unique_fields))
        print(json.dumps(result, allow_nan=False))
    except (
        IndexError,
        KeyError,
        ValueError,
        TypeError,
        OverflowError,
        RecursionError,
        OSError,
    ):
        sys.exit("Invalid or incomplete cost sessions.")
