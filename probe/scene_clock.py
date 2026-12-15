"""Hosted source check only. No desktop attachment, trace export or PresentMon."""

from collections import Counter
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
    require(not overflow and len(complete) == 1 and not complete[0].get("dataLossOccurred"),
            "missing or partial renderer trace")
    return events, marks


def check(events, marks):
    anchors = [e for e in events if e.get("name") in marks]
    require(len(anchors) == len(marks), "missing scene clock markers")
    pid, = {e["pid"] for e in anchors}
    rows = [e for e in events if e.get("pid") == pid and e.get("ph") in ("X", "I", "i", "B")]
    graphics = [e for e in rows if e["name"] == "Graphics.Pipeline"]
    # No raw trace, identifiers, timing anchors or arguments leave the runner.
    print("Pipeline fields", Counter(tuple(sorted(e.get("args", {}))) for e in graphics).most_common(5))
    print("Renderer events", Counter(e["name"] for e in rows
                                     if "Submit" in e["name"] or "Frame" in e["name"]).most_common(25))
    print("Pipeline count", len(graphics))
    print("Submit markers", Counter(e.get("ph") for e in rows if "STEP_SUBMIT_COMPOSITOR_FRAME" in str(e.get("args", {}))))
    require(len(graphics) > 0, "no pipeline data")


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
        check(*collect(ctx, page))


if __name__ == "__main__":
    require(os.environ.get("GITHUB_ACTIONS") == "true"
            and os.environ.get("RUNNER_ENVIRONMENT") == "github-hosted"
            and os.name == "nt", "requires disposable hosted Windows")
    with sync_playwright() as pw:
        for native in (False, True):
            run(pw, native)
