"""Hosted source check only. No desktop attachment, trace export or PresentMon."""

import ctypes
import os
from pathlib import Path
import time

from explorer_check import sync_playwright, transport


def require(ok, reason):
    if not ok:
        raise RuntimeError(reason)


def qpc():
    n = ctypes.c_longlong()
    require(ctypes.windll.kernel32.QueryPerformanceCounter(ctypes.byref(n)), "QPC")
    return n.value


def collect(ctx, page):
    # Isolated, previously empty browser with one offline synthetic page.
    session = ctx.new_cdp_session(page)
    events, complete = [], []
    overflow = False

    def append(params):
        nonlocal overflow
        if len(events) + len(params["value"]) > 80000:
            overflow = True
        elif not overflow:
            events.extend(params["value"])

    session.on("Tracing.dataCollected", append)
    session.on("Tracing.tracingComplete", lambda item: complete.append(item))
    marks = {}
    session.send("Tracing.start", {
        "transferMode": "ReportEvents",
        "traceConfig": {
            "recordMode": "recordUntilFull", "traceBufferSizeInKb": 16384,
            "includedCategories": ["graphics.pipeline", "blink.user_timing", "cc"],
            "excludedCategories": ["*"],
        },
    })
    try:
        page.wait_for_timeout(300)
        for name in ("forgeA", "forgeB"):
            for i in range(5):
                key = name + str(i)
                lo = qpc()
                page.evaluate("key => { performance.mark(key); }", key)
                marks[key] = lo, qpc()
            if name == "forgeA":
                page.wait_for_timeout(1800)
    finally:
        session.send("Tracing.end")
    deadline = time.monotonic() + 10
    while not complete and time.monotonic() < deadline:
        page.wait_for_timeout(40)
    session.detach()
    require(not overflow and len(complete) == 1 and complete[0].get("dataLossOccurred") is False,
            "missing or partial renderer trace")
    return events, marks


def frequency():
    n = ctypes.c_longlong()
    require(ctypes.windll.kernel32.QueryPerformanceFrequency(ctypes.byref(n))
            and n.value > 0, "QPC frequency")
    return n.value


def positive(n):
    return type(n) is int and n > 0


def scene_qpc(events, marks, hz):
    """Map a single renderer's submit markers to QPC with a common offset interval.

    Chromium cc/trees/layer_tree_host_impl.cc emits this marker on the
    submission path before handing the frame to the client. Delivery,
    ownership of the presenting chain and scanout require separate evidence.
    """
    keys = ["forge" + group + str(i) for group in "AB" for i in range(5)]
    require(set(marks) == set(keys) and positive(hz), "invalid clock inputs")
    anchors = {}
    for event in events:
        name = event.get("name")
        if name in marks:
            require(name not in anchors and "blink.user_timing" in event["cat"].split(","),
                    "ambiguous timing mark")
            anchors[name] = event
    require(len(anchors) == len(keys), "missing scene clock markers")
    pid, tid = anchors[keys[0]]["pid"], anchors[keys[0]]["tid"]
    require(positive(pid) and positive(tid), "invalid renderer")
    lower, upper = [], []
    prev_ts = prev_hi = 0
    for key in keys:
        e = anchors[key]
        ts = e["ts"]
        lo, hi = marks[key]
        require((e["pid"], e["tid"]) == (pid, tid) and positive(ts)
                and positive(lo) and positive(hi) and prev_hi <= lo < hi
                and prev_ts < ts, "invalid clock order or renderer change")
        # One microsecond for trace rounding. Work in millionths of a
        # counter tick until final conversion to avoid cancellation.
        lower.append(lo * 1_000_000 - hz * (ts + 1))
        upper.append(hi * 1_000_000 - hz * (ts - 1))
        prev_ts, prev_hi = ts, hi
    left, right = max(lower), min(upper)
    require(0 <= right - left <= hz * 5000, "unstable clock offset")
    begin, end = anchors["forgeA4"]["ts"], anchors["forgeB0"]["ts"]
    require(end - begin >= 1_500_000, "short scene")
    stamps, threads, frames = [], set(), set()
    for e in events:
        if e.get("pid") != pid or e.get("name") != "Graphics.Pipeline":
            continue
        data = e.get("args", {}).get("chrome_graphics_pipeline", {})
        if data.get("step") != "STEP_SUBMIT_COMPOSITOR_FRAME":
            continue
        require(positive(e["ts"]), "invalid trace time")
        if not begin < e["ts"] < end:
            continue
        require(e["ph"] == "X" and positive(e["tid"])
                and "graphics.pipeline" in e["cat"].split(","), "invalid submission")
        frame = data.get("surface_frame_trace_id")
        if isinstance(frame, str):
            frame = int(frame, 16 if frame.startswith("0x") else 10)
        require(type(frame) is int, "submission ID missing or mistyped")
        # ChromeGraphicsPipeline.surface_frame_trace_id is a signed int64.
        require(-(1 << 63) <= frame < (1 << 63) and frame not in (0, -1),
                "invalid submission ID")
        require(frame not in frames, "duplicate submission ID")
        frames.add(frame)
        threads.add(e["tid"])
        stamps.append(e["ts"])
    stamps.sort()
    require(len(threads) == 1 and len(stamps) >= 2
            and stamps[0] - begin < 500_000 and end - stamps[-1] < 500_000,
            "no continuous renderer endpoints")

    def tick(ts):
        return (2 * hz * ts + left + right + 1_000_000) // 2_000_000

    ticks = [tick(ts) for ts in stamps]
    require(all(0 < a < b for a, b in zip(ticks, ticks[1:])), "duplicate submit time")
    # Half-width plus one trace microsecond and half a QPC tick, rounded up.
    error_us = (right - left + 1_000_000 + 2 * hz - 1) // (2 * hz) + 1
    return ticks, error_us


def test_mapping():
    marks, events = {}, []
    hz = 10_000_000
    for i in range(10):
        t = 1_000_000 + 200 * i + (2_000_000 if i >= 5 else 0)
        name = "forge" + "AB"[i // 5] + str(i % 5)
        marks[name] = (10 * t + 900, 10 * t + 1100)
        events.append(dict(name=name, pid=1, tid=2, ts=t, cat="blink.user_timing"))
    for i, t in enumerate((1_100_000, 2_900_000)):
        events.append(dict(name="Graphics.Pipeline", pid=1, tid=3, ts=t, ph="X", cat="graphics.pipeline", args={
            "chrome_graphics_pipeline": {"step": "STEP_SUBMIT_COMPOSITOR_FRAME",
                                         "surface_frame_trace_id": -10 + i}}))
    require(scene_qpc(events[::-1], marks, hz) == ([11_001_000, 29_001_000], 13),
            "fixture conversion failed")
    for mutation in (events[1:], events + events[:1], events + events[-1:],
                     events[:10] + [dict(name="AnimationFrame", pid=1)],
                     [dict(events[0], pid=2)] + events[1:],
                     [dict(events[0], ts=999_950)] + events[1:],
                     *[events[:-1] + [dict(events[-1], **change)] for change in (
                         dict(pid=2), dict(cat="other"), dict(tid=4), dict(ph="I"), dict(ts=1_100_000),
                         dict(args=events[-2]["args"]), dict(ts=2_000_000))]):
        try:
            scene_qpc(mutation, marks, hz)
        except RuntimeError:
            continue
        raise RuntimeError("invalid scene accepted")


def check(events, marks):
    pid = next(e["pid"] for e in events if e.get("name") in marks)
    ids = [v.get("surface_frame_trace_id") for e in events
           if e.get("name") == "Graphics.Pipeline" and e.get("pid") == pid
           and (v := e["args"].get("chrome_graphics_pipeline", {})).get("step")
           == "STEP_SUBMIT_COMPOSITOR_FRAME"]
    print("Submission IDs total, distinct, strings, signed-negative, missing, unsafe numeric",
          len(ids), len(set(ids)), sum(type(i) is str for i in ids),
          sum(type(i) is int and i < 0 for i in ids), ids.count(None),
          sum(type(i) is int and abs(i) >= 2**53 for i in ids), flush=True)
    ticks, error_us = scene_qpc(events, marks, frequency())
    print("Mapped renderer submissions", len(ticks), "clock bound us", error_us,
          "bracketed marks", len(marks), flush=True)


def run(pw, native):
    with pw.chromium.launch(channel="msedge", chromium_sandbox=True) as browser:
        ctx = browser.new_context(offline=True, reduced_motion="no-preference",
                                  viewport={"width": 1200, "height": 780})
        page = ctx.new_page()
        page.set_default_timeout(12000)
        path = Path("dist/index.html")
        if native:
            path = Path("dist/native/index.html")
            page.add_init_script(transport + """
              localStorage.setItem("ignition.preference", "Instant");
              localStorage.setItem("ignition.depth", "spatial");
              localStorage.setItem("ignition.centerpiece", "globe");
            """)
        page.goto(path.resolve().as_uri())
        if not native:
            page.wait_for_function("typeof window.ingest === 'function'")
            page.evaluate("""() => {
              const update=()=>window.ingest({busy:21, memory:42, gpu:25,
                t:Date.now()/1000,age:0});
              update();setInterval(update,1000);
            }""")
        page.wait_for_selector(".space .node")
        page.wait_for_timeout(1200)
        require(len(ctx.pages) == 1 and page.evaluate("!document.hidden && document.hasFocus()"),
                "unexpected visibility")
        print("Phase", int(native), "Edge", browser.version, flush=True)
        events, marks = collect(ctx, page)
        require(len(ctx.pages) == 1 and page.evaluate("!document.hidden && document.hasFocus()"),
                "visibility lost")
        check(events, marks)


if __name__ == "__main__":
    require(os.environ.get("GITHUB_ACTIONS") == "true"
            and os.environ.get("RUNNER_ENVIRONMENT") == "github-hosted"
            and os.name == "nt", "requires disposable hosted Windows")
    test_mapping()
    with sync_playwright() as pw:
        for native in (False, True):
            run(pw, native)
