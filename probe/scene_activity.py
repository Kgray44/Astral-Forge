"""Count renderer submissions in matched intervals within one recovery trace."""
from scene_swap import PIPE, SUBMIT, SURFACE, identifier, require, spacing

STATES = ("visible", "minimized", "restored")


def activity(events, renderer, cycle, brackets):
    """Trace microseconds for counts. Host nanoseconds cross-check the marks."""
    require(type(cycle) is int and 1 <= cycle <= 3 and type(renderer) is int
            and renderer > 0, "bad activity identity")
    prefix = f"forgeCycle{cycle}."
    names = [prefix + state + edge for state in STATES for edge in ("Start", "End")]
    require(list(brackets) == names, "incorrect mark sequence")
    marks, stamps, seen = {}, [], set()
    for e in events:
        name = e.get("name", "")
        if name.startswith("forgeCycle"):
            require(name in names and name not in marks and e["pid"] == renderer
                    and "blink.user_timing" in e["cat"].split(",")
                    and all(type(e[k]) is int and e[k] > 0 for k in ("ts", "pid", "tid")),
                    "unexpected activity mark")
            marks[name] = e
        if name != "Graphics.Pipeline" or e.get("pid") != renderer:
            continue
        data = e["args"][PIPE]
        if data["step"] != SUBMIT:
            continue
        frame = identifier(data[SURFACE])
        require(e["ph"] == "X" and "graphics.pipeline" in e["cat"].split(",")
                and all(type(e[k]) is int and e[k] > 0 for k in ("ts", "pid", "tid"))
                and frame not in seen, "ambiguous renderer submission")
        seen.add(frame)
        stamps.append(e["ts"])
    require(len(marks) == len(names) and len({e["tid"] for e in marks.values()}) == 1,
            "missing mark or changed main thread")
    # Check every host bracket against the same offset at a common clock rate.
    # Count on the trace clock alone, without converting individual timestamps.
    lower, upper = [], []
    prev_ns = prev_us = 0
    for name in names:
        ts = marks[name]["ts"]
        lo, hi = brackets[name]
        require(type(lo) is int and type(hi) is int and prev_ns <= lo < hi
                and hi - lo <= 250_000_000 and ts > prev_us, "invalid mark timing")
        lower.append(lo - (ts + 1) * 1000)
        upper.append(hi - (ts - 1) * 1000)
        prev_ns, prev_us = hi, ts
    width = min(upper) - max(lower)
    require(0 <= width <= 5_000_000, "inconsistent activity clocks")
    stamps.sort()
    require(len(stamps) == len(set(stamps)), "duplicate submit time")
    report = {}
    for state in STATES:
        begin = marks[prefix + state + "Start"]["ts"]
        end = marks[prefix + state + "End"]["ts"]
        require(4_000_000 <= end - begin <= 5_500_000, "short or stalled dwell")
        # Drop the first half second and at least the final half second.
        left, right = begin + 500_000, begin + 3_500_000
        times = [ts for ts in stamps if left <= ts < right]
        if state != "minimized":
            require(len(times) >= 2 and times[0] - left < 500_000
                    and right - times[-1] < 500_000, "missing visible controls")
        report[state] = dict(submits=len(times),
                             spacing_ms=spacing(times) if len(times) >= 2 else None)
    return dict(cycle=cycle, offset_width_ns=width, windows=report)
