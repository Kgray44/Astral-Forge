"""Hosted source check only. No desktop attachment, trace export or PresentMon."""

import base64
import ctypes
import json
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


def read_trace(session, complete):
    # ReturnAsStream preserves Chromium int64 tokens across Playwright's
    # JavaScript bridge. ReportEvents can round adjacent IDs to one Number.
    handle = complete["stream"]
    try:
        require(complete.get("dataLossOccurred") is False, "incomplete renderer trace")
        deadline = time.monotonic() + 15
        buf = bytearray()
        for _ in range(256):
            require(time.monotonic() < deadline, "renderer stream timeout")
            chunk = session.send("IO.read", {"handle": handle, "size": 512 * 1024})
            raw = chunk["data"]
            buf.extend(base64.b64decode(raw, validate=True)
                       if chunk.get("base64Encoded") else raw.encode("utf-8"))
            require(len(buf) <= 64 * 1024 * 1024, "renderer trace too large")
            if chunk["eof"]:
                events = json.loads(buf)["traceEvents"]
                require(0 < len(events) <= 180_000, "renderer event count")
                return events
        raise RuntimeError("renderer stream truncated")
    finally:
        session.send("IO.close", {"handle": handle})


def trace(ctx, page, observe):
    """Bound one isolated WebView trace. Always detach, including on failure."""
    session = ctx.new_cdp_session(page)
    complete = []
    failures = []
    try:
        session.on("Tracing.tracingComplete", lambda item: complete.append(item))
        session.send("Tracing.start", {
            "transferMode": "ReturnAsStream", "streamFormat": "json",
            "traceConfig": {
                "recordMode": "recordUntilFull", "traceBufferSizeInKb": 32768,
                "includedCategories": ["graphics.pipeline", "blink.user_timing"],
                "excludedCategories": ["*"],
            },
        })
        try:
            page.wait_for_timeout(300)
            value = observe()
        except BaseException as exc:
            # A failed observation still owns the trace and its stream.
            failures.append(exc)
        session.send("Tracing.end")
        deadline = time.monotonic() + 10
        while not complete and time.monotonic() < deadline:
            page.wait_for_timeout(40)
        require(len(complete) == 1, "missing renderer trace")
        events = read_trace(session, complete[0])
    except BaseException as exc:
        failures.append(exc)
    finally:
        try:
            session.detach()
        except BaseException as exc:
            failures.append(exc)
    if failures:
        raise BaseExceptionGroup("hosted trace failed", failures)
    return events, value


def collect(ctx, page):
    def measure():
        marks = {}
        for name in ("forgeA", "forgeB"):
            for i in range(5):
                key = name + str(i)
                lo = qpc()
                page.evaluate("key => { performance.mark(key); }", key)
                marks[key] = lo, qpc()
            if name == "forgeA":
                page.wait_for_timeout(22050)
        return marks

    return trace(ctx, page, measure)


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
    require(22_000_000 <= end - begin <= 23_000_000, "short scene")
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
            "missing renderer endpoints")

    def tick(ts):
        return (2 * hz * ts + left + right + 1_000_000) // 2_000_000

    ticks = [tick(ts) for ts in stamps]
    require(all(0 < a < b for a, b in zip(ticks, ticks[1:])), "duplicate submit time")
    # Half-width plus one trace microsecond and half a QPC tick, rounded up.
    error_us = (right - left + 1_000_000 + 2 * hz - 1) // (2 * hz) + 1
    start = tick(begin) + hz
    stop = start + 20 * hz
    # Endpoints must remain covered for the entire mapping interval.
    guard = (hz * error_us + 999_999) // 1_000_000
    window = [n for n in ticks if start + guard <= n < stop - guard]
    require(len(window) >= 2 and window[0] < start + hz - guard
            and window[-1] >= stop - hz + guard, "missing scene window endpoints")
    require(ticks[0] < start - guard and ticks[-1] >= stop + guard, "missing guard rows")
    return ticks, start, stop, error_us


def test_mapping():
    marks, events = {}, []
    hz = 10_000_000
    for i in range(10):
        t = 1_000_000 + 200 * i + (22_000_000 if i >= 5 else 0)
        name = "forge" + "AB"[i // 5] + str(i % 5)
        marks[name] = (10 * t + 900, 10 * t + 1100)
        events.append(dict(name=name, pid=1, tid=2, ts=t, cat="blink.user_timing"))
    for i, t in enumerate((1_100_000, 2_200_000, 21_900_000, 22_900_000)):
        events.append(dict(name="Graphics.Pipeline", pid=1, tid=3, ts=t, ph="X", cat="graphics.pipeline", args={
            "chrome_graphics_pipeline": {"step": "STEP_SUBMIT_COMPOSITOR_FRAME",
                                         "surface_frame_trace_id": -(1 << 60) + i}}))
    require(scene_qpc(events[::-1], marks, hz) == (
            [11_001_000, 22_001_000, 219_001_000, 229_001_000], 20_009_000, 220_009_000, 13),
            "fixture conversion failed")

    class Stream:
        closed = False

        def send(self, method, params):
            if method == "IO.close":
                self.closed = True
                return
            data = json.dumps({"traceEvents": events}).encode()
            return dict(eof=True, base64Encoded=True, data=base64.b64encode(data).decode())

    for lost in (False, True, None):
        stream = Stream()
        try:
            trace = read_trace(stream, dict(stream="fixture", dataLossOccurred=lost))
        except RuntimeError:
            require(lost is not False, "unexpected fixture loss")
        else:
            require(lost is False and events == trace, "precision loss or bad status")
        require(stream.closed, "unclosed trace")
    for mutation in (events[1:], events[:11] + events[12:], events + events[:1], events + events[-1:],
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
    hz = frequency()
    all_ticks, start, stop, error_us = scene_qpc(events, marks, hz)
    ticks = [n for n in all_ticks if start <= n < stop]
    deltas = sorted(b - a for a, b in zip(ticks, ticks[1:]))
    print("Mapped renderer submissions in 20s", len(ticks), "clock bound us", error_us,
          "bracketed marks", len(marks), "median/p95/max submit spacing ms",
          [round(deltas[(len(deltas) * p - 1) // 100] * 1000 / hz, 3)
           for p in (50, 95, 100)], flush=True)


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
        page.wait_for_timeout(10000)
        scene = ".app:not(.still)"
        if native:
            scene += ".native[data-render=spatial][data-visible=true]"
        page.evaluate("""selector => {
            const active = () => document.hasFocus() && !document.hidden &&
                !!document.querySelector(selector + ' .status .on') &&
                !!document.querySelector(selector + ' .space:not(.flat) .node');
            let failed = !active();
            const interrupt = () => { failed = true; };
            window.addEventListener('blur', interrupt);
            document.addEventListener('visibilitychange', interrupt);
            const watch = new MutationObserver(() => { if (!active()) interrupt(); });
            for (const node of document.querySelectorAll('.app, .space, .status strong'))
              watch.observe(node, {attributes:true, attributeFilter:['class','data-render','data-visible']});
            window.sceneActive = () => !failed && active();
        }""", scene)
        require(len(ctx.pages) == 1 and page.evaluate("window.sceneActive()"),
                "unexpected scene")
        print("Phase", int(native), "Edge", browser.version, flush=True)
        events, marks = collect(ctx, page)
        require(len(ctx.pages) == 1 and page.evaluate("window.sceneActive()"),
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
