"""Cost probes for an already supervised window. No launcher or hardware access.

The owner supplies live state and safety checks. A completed observation alone
does not attest admission, cleanup, isolation or a successful comparison.
"""

import time

import json
import sys

if __package__:
    from .review import FIELDS, paired
else:
    from review import FIELDS, paired

SECOND = 1_000_000
# UI, native window state, motion suspended, collection paused.
STATES = {
    "collector": ("none", None, False),
    "spatial": ("foreground", False, False),
    "flat": ("foreground", True, False),
    "minimized": ("iconic", True, False),
    "tray": ("destroyed", True, False),
    "paused": ("destroyed", True, True),
}


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def integer(n, minimum=0):
    return type(n) is int and minimum <= n < 2**53


def snapshot(root):
    """Take an endpoint from a psutil.Process tree. Failed reads must propagate."""
    rows = {}
    for proc in [root, *root.children(recursive=True)]:
        key = (proc.pid, round(proc.create_time() * SECOND))
        require(key not in rows and proc.is_running(), "duplicate or lost process")
        cpu = proc.cpu_times()
        rows[key] = (
            round((cpu.user + cpu.system) * SECOND),
            proc.memory_info().rss,
            proc.num_handles(),
            proc.io_counters().write_bytes,
        )
        require(proc.is_running(), "lost process")
    require(1 <= len(rows) <= 256, "invalid process count")
    require(
        all(integer(n) for values in rows.values() for n in values),
        "bad process counter",
    )
    return rows


def clock_us():
    return time.perf_counter_ns() // 1000


def observe(
    arm,
    mode,
    root,
    logical_cpus,
    verify,
    state,
    *,
    retain=None,
    clock=clock_us,
    sleep=time.sleep,
):
    """Return private timing evidence for one 10 s settle + 20 s idle arm.

    verify() must positively confirm continued admission. state() must observe a fresh
    arm-specific acknowledgment and the *actual* native/renderer state.
    The caller owns watchdog, timeout, process, recording and both leases.
    """
    require(mode in STATES and isinstance(arm, str) and arm.strip(), "unknown arm")
    require(integer(logical_cpus, 1), "bad CPU count")
    expected = (arm, mode, *STATES[mode])

    def check():
        if verify() is not True:
            raise InterruptedError("admission lost")
        got = state()
        if (
            type(got) is not tuple
            or len(got) != 5
            or got[:3] != expected[:3]
            or got[3] is not expected[3]
            or got[4] is not expected[4]
        ):
            raise InterruptedError("missing acknowledgment or state changed")

    warmup = []
    reference = previous = None
    started = None
    points = []
    elapsed_cpu = writes = 0
    last = None

    # Periodic identity checks also catch transient membership changes missed
    # by a before/after-only measurement. Do not make up lost time in a burst.
    for _ in range(160):
        check()
        current = snapshot(root)
        now = clock()
        require(integer(now), "invalid monotonic time")
        if previous is not None:
            require(0 < now - last <= 500_000, "missed observation or clock reset")
            require(current.keys() == previous.keys(), "process tree changed")
            for k, (cpu, _, _, written) in current.items():
                require(
                    cpu >= previous[k][0] and written >= previous[k][3], "counter reset"
                )
        else:
            ready = now
        last, previous = now, current
        if now - ready < 10 * SECOND:
            warmup.append(now)
            if retain is not None:
                retain((now,))
        else:
            if reference is None:
                reference = current
                started = now
            elapsed_cpu = sum(v[0] - reference[k][0] for k, v in current.items())
            writes = sum(v[3] - reference[k][3] for k, v in current.items())
            rss = sum(v[1] for v in current.values())
            handles = sum(v[2] for v in current.values())
            points.append([now, elapsed_cpu, rss, handles, writes])
            if retain is not None:
                retain(tuple(points[-1]))
            if now - started >= 20 * SECOND:
                check()
                require(0 <= clock() - now <= 500_000, "late final check")
                result = dict(
                    arm=arm,
                    mode=mode,
                    logical_cpus=logical_cpus,
                    ready_us=ready,
                    warmup=warmup,
                    points=points,
                )
                summarize(result)
                return result
        sleep(0.25)
    raise InterruptedError("measurement deadline")


def summarize(observation):
    """Derive whole-tree metrics. Writes include nondisk I/O. Keep disk growth separate."""
    cpus = observation["logical_cpus"]
    points = observation["points"]
    ready = observation["ready_us"]
    require(integer(cpus, 1) and integer(ready), "invalid denominator")
    require(observation["mode"] in STATES and 41 <= len(points) <= 160, "bad window")
    warmup = observation["warmup"]
    require(
        20 <= len(warmup) <= 160 - len(points) and warmup[0] == ready, "missing warmup"
    )
    prev = None
    for t in warmup:
        require(
            integer(t)
            and t - ready < 10 * SECOND
            and (prev is None or 0 < t - prev <= 500_000),
            "warmup discontinuity",
        )
        prev = t
    last = None
    for point in points:
        require(len(point) == 5 and all(integer(n) for n in point), "bad counters")
        t, cpu, rss, handles, written = point
        require(rss > 0 and handles > 0, "lost process")
        if last is None:
            require(
                0 < t - prev <= 500_000
                and cpu == written == 0
                and 10 * SECOND <= t - ready < 10_500_000,
                "invalid warmup",
            )
        else:
            require(
                0 < t - last[0] <= 500_000 and cpu >= last[1] and written >= last[4],
                "counter discontinuity",
            )
        last = point
    wall = points[-1][0] - points[0][0]
    require(20 * SECOND <= wall < 20_500_000, "short or overlong measurement")
    require(cpu <= wall * cpus, "bad normalized CPU")
    return dict(
        cpu_percent=100 * cpu / (wall * cpus),
        rss_bytes=rss,
        handles=handles,
        write_bytes=written,
    )


def compare(rows):
    """Validate controller envelopes, then use T8's common isolation and statistics."""
    require(isinstance(rows, list) and 3 <= len(rows) <= 30, "invalid pair count")
    checked = []
    names = set()
    for i, pair in enumerate(rows):
        group = dict(pair)
        for role in ("baseline", "candidate"):
            r = dict(pair[role])
            obs = r.pop("observation")
            require(
                isinstance(obs["arm"], str)
                and obs["arm"].strip()
                and obs["arm"] not in names,
                "reused acknowledgment",
            )
            names.add(obs["arm"])
            measured = summarize(obs)
            begin, start, end, _ = r["window_us"]
            require(
                r["logical_cpus"] == obs["logical_cpus"]
                and r["ui"] == obs["mode"]
                and r["duration_us"] == 20 * SECOND
                and begin <= obs["ready_us"]
                and start == obs["points"][0][0]
                and end == obs["points"][-1][0],
                "window mismatch",
            )
            for field in FIELDS:
                r.setdefault(field, None)
            for field, value in measured.items():
                require(
                    r[field] is None
                    or (type(r[field]) in (int, float) and r[field] == value),
                    "inconsistent summary",
                )
                r[field] = value
            group[role] = r
        baseline_first = (
            group["baseline"]["window_us"][0] < group["candidate"]["window_us"][0]
        )
        require(baseline_first == (i % 2 == 0), "unbalanced run order")
        checked.append(group)
    return paired(checked)


if __name__ == "__main__":
    try:
        with open(sys.argv[1], "rb") as stream:
            payload = stream.read((1 << 20) + 1)
        require(len(sys.argv) == 2 and len(payload) <= 1 << 20, "invalid input")
        print(json.dumps(compare(json.loads(payload)), allow_nan=False, indent=2))
    except (
        IndexError,
        ValueError,
        KeyError,
        TypeError,
        OverflowError,
        RecursionError,
        OSError,
    ):
        sys.exit("Invalid or incomplete private cost evidence.")
