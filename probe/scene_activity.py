"""Count renderer submissions in matched intervals within one recovery trace."""
import re

from scene_swap import PIPE, SUBMIT, SURFACE, identifier, require, spacing

STATES = ("visible", "minimized", "restored")


# Renderer-side steps recognized for the Windows WebView trace. Refuse new
# schema variants instead of counting them as idle time.
OTHER_STEPS = {
    "STEP_DID_NOT_PRODUCE_FRAME", "STEP_DID_NOT_PRODUCE_COMPOSITOR_FRAME",
    "STEP_GENERATE_COMPOSITOR_FRAME", "STEP_GENERATE_RENDER_PASS",
    "STEP_ISSUE_BEGIN_FRAME", "STEP_RECEIVE_COMPOSITOR_FRAME",
    "STEP_RECEIVE_BEGIN_FRAME", "STEP_RECEIVE_BEGIN_FRAME_DISCARD",
    "STEP_SEND_BEGIN_MAIN_FRAME",
}


def arrow_id(e):
    """Allow one unsigned trace flow identifier, separate from surface IDs."""
    if ("id" in e) == ("id2" in e):
        return False
    if "id" in e:
        n = e["id"]
    else:
        scope = e["id2"]
        if not isinstance(scope, dict) or set(scope) not in ({"local"}, {"global"}):
            return False
        n = next(iter(scope.values()))
    if isinstance(n, str):
        if not re.fullmatch(r"0x[0-9a-fA-F]{1,16}|0|[1-9][0-9]{0,19}", n):
            return False
        n = int(n, 0)
    return type(n) is int and 0 <= n < 1 << 64


def check_visits(visits, lo, hi):
    """Bound the unobserved time using full spans, including both mark calls."""
    require(len(visits) >= 2 and visits[0][1] <= lo < hi <= visits[-1][0],
            "unbracketed window checks")
    prev = 0
    for start, end in visits:
        require(type(start) is int and type(end) is int and 0 < start <= end
                and prev <= start, "unordered window checks")
        prev = end
    gap = max(b[1] - a[0] for a, b in zip(visits, visits[1:]))
    require(gap <= 500_000_000, "window checks stalled")
    return gap


def activity(events, renderer, cycle, brackets, visits):
    """Trace microseconds for counts. Host nanoseconds cross-check the marks."""
    require(type(cycle) is int and 1 <= cycle <= 3 and type(renderer) is int
            and renderer > 0, "bad activity identity")
    prefix = f"forgeCycle{cycle}."
    names = [prefix + state + edge for state in STATES for edge in ("Start", "End")]
    require(list(brackets) == names, "incorrect mark sequence")
    marks, stamps, seen = {}, [], set()
    flows = dict(s=0, t=0, f=0)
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
        phase, args = e.get("ph"), e.get("args", {})
        require(isinstance(args, dict), "invalid pipeline arguments")
        if PIPE not in args:
            # Chrome exports separate start/step/finish flow arrows alongside
            # the actual complete events. Only ignore unambiguous bare arrows.
            graphics = "graphics.pipeline" in e.get("cat", "").split(",")
            flow_id = arrow_id(e)
            if phase not in flows or args or not graphics or not flow_id:
                label = phase if phase in ("X", "B", "E", "s", "t", "f", "I") else "other"
                raise ValueError(f"unclassified pipeline {label} graphics={graphics} "
                                 f"args={bool(args)} flow_id={flow_id}")
            flows[phase] += 1
            continue
        data = args[PIPE]
        require(isinstance(data, dict) and isinstance(data.get("step"), str)
                and (data["step"] == SUBMIT or data["step"] in OTHER_STEPS), "unknown pipeline step")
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
            points = [left, *times, right]
            require(all(b - a < 500_000 for a, b in zip(points, points[1:])),
                    "missing visible controls")
        gap = check_visits(visits[state], brackets[prefix + state + "Start"][0],
                           brackets[prefix + state + "End"][1])
        report[state] = dict(submits=len(times), check_gap_ns=gap,
                             spacing_ms=spacing(times) if len(times) >= 2 else None)
    return dict(cycle=cycle, offset_width_ns=width, windows=report, flow_arrows=flows)
