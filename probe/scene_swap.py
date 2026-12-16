"""Correlate Chromium submit, surface aggregation, swap and ack by exact IDs.

No timestamps as join keys. An ack is a compositor milestone, not scanout.
"""
from collections import Counter, defaultdict
import re

SUBMIT = "STEP_SUBMIT_COMPOSITOR_FRAME"
AGGREGATE = "STEP_SURFACE_AGGREGATION"
SEND = "STEP_SEND_BUFFER_SWAP"
ACK = "STEP_SWAP_BUFFERS_ACK"
SURFACE = "surface_frame_trace_id"
DISPLAY = "display_trace_id"
MEMBERS = "aggregated_surface_frame_trace_ids"
PIPE = "chrome_graphics_pipeline"


def require(ok, message):
    if not ok:
        raise ValueError(message)


def identifier(n):
    if isinstance(n, str):
        require(re.fullmatch(r"-?[1-9][0-9]{0,18}|0x[0-9a-fA-F]{1,16}", n), "invalid ID text")
        n = int(n, 16 if n.startswith("0x") else 10)
    require(type(n) is int and -(1 << 63) <= n < (1 << 63) and n not in (0, -1),
            "invalid trace ID")
    return n


def pipeline(events):
    for e in events:
        if e.get("name") != "Graphics.Pipeline":
            continue
        data = e.get("args", {}).get(PIPE, {})
        step = data.get("step")
        if step in (SUBMIT, AGGREGATE, SEND, ACK):
            yield e, data, step


def describe(events, renderer, gpu):
    # Only bounded schema indicators and counts can reach the hosted log.
    shapes = Counter()
    for e, d, step in pipeline(events):
        who = "renderer" if e["pid"] == renderer else "gpu" if e["pid"] == gpu else "other"
        phase = e["ph"] if e["ph"] in ("X", "B", "E", "I", "i") else "?"
        shapes[(who, step, phase, DISPLAY in d, isinstance(d.get(MEMBERS), list),
                len(e["args"]), tuple(sorted((k if k in (DISPLAY, MEMBERS, SURFACE, "step")
                    else k if re.fullmatch(r"[a-z_]{1,64}", k) else "other",
                    type(v).__name__) for k, v in d.items())))] += 1
    field_counts = Counter()
    for _, d, step in pipeline(events):
        if step == AGGREGATE:
            for field, values in d.items():
                if type(values) is list:
                    field_counts[(len(field), len(values), field.startswith("aggregated"),
                                  field.endswith("ids"), all(type(v) is int for v in values))] += 1
    print("Aggregate key lengths, list sizes, prefix, suffix, numeric", dict(field_counts))
    ends = Counter((e["ph"] if e.get("ph") in ("f", "s", "t", "X") else "?",
                    "gpu" if e.get("pid") == gpu else "other",
                    "id" in e, "id2" in e, MEMBERS in e.get("args", {}).get(PIPE, {}))
                   for e in events if e.get("name") == "Graphics.Pipeline" or
                   "graphics.pipeline" in e.get("cat", "").split(","))
    print("Pipeline flow and end field shapes", dict(ends))
    print("Pipeline role, step, phase, display ID, members, argument count", dict(shapes))


def correlate(events, renderer, gpu, begin, end, selected):
    """selected indexes the strictly time-sorted, clock-checked submissions."""
    require(renderer != gpu and all(type(n) is int and n > 0 for n in (renderer, gpu)),
            "invalid owners")
    submits, others, stages = {}, set(), defaultdict(dict)
    seen = set()
    for e, d, step in pipeline(events):
        if step == SUBMIT and e["pid"] != renderer:
            if SURFACE in d:
                others.add(identifier(d[SURFACE]))
            continue
        require(type(e["ts"]) is int and e["ts"] > 0 and type(e["tid"]) is int
                and e["tid"] > 0 and type(e["pid"]) is int
                and "graphics.pipeline" in e["cat"].split(",") and e["ph"] == "X",
                "invalid pipeline event")
        if step == SUBMIT:
            key = identifier(d[SURFACE])
            require(key not in seen, "duplicate surface submission")
            seen.add(key)
            if begin < e["ts"] < end:
                submits[key] = e["ts"]
            continue
        require(e["pid"] == gpu, "pipeline outside owned GPU process")
        display = identifier(d[DISPLAY])
        require(step not in stages[display], "ambiguous display stage")
        stages[display][step] = (e["ts"], d)

    require(len(submits) == len(selected) and len(set(submits.values())) == len(selected)
            and not others.intersection(submits), "unbound renderer submissions")
    wanted = {key: submits[key] for key, keep in zip(sorted(submits, key=submits.get), selected)
              if keep}
    by_surface = defaultdict(list)
    for display, steps in stages.items():
        if AGGREGATE not in steps:
            continue
        members = steps[AGGREGATE][1].get(MEMBERS, [])
        require(isinstance(members, list), "invalid aggregation list")
        ids = [identifier(n) for n in members]
        require(len(ids) == len(set(ids)), "duplicate aggregate member")
        local = set(ids).intersection(submits)
        require(len(local) <= 1, "several renderer frames in one swap")
        for key in local:
            by_surface[key].append(display)

    counts, pairs = Counter(), []
    for key, ts in wanted.items():
        matches = by_surface[key]
        if not matches:
            counts["no_aggregation"] += 1
            continue
        if len(matches) > 1:
            counts["multiple_aggregations"] += 1
            continue
        steps = stages[matches[0]]
        if SEND not in steps or ACK not in steps:
            counts["missing_send_or_ack"] += 1
            continue
        aggregated, sent, ack = (steps[step][0] for step in (AGGREGATE, SEND, ACK))
        require(ts <= aggregated <= sent <= ack, "reversed pipeline")
        pairs.append((ts, ack))
    require(all(a[1] < b[1] for a, b in zip(pairs, pairs[1:])), "unordered acks")
    return pairs, dict(counts)


def spacing(times):
    values = sorted(b - a for a, b in zip(times, times[1:]))
    require(values and min(values) > 0, "insufficient timing data")
    return [values[(len(values) * p - 1) // 100] / 1000 for p in (50, 95, 100)]
