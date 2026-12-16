"""Disposable Windows only. Public Standard Core, disk Echo, actual WebView2."""
import os
from pathlib import Path
import time

from hosted_restart import capacity, closed
from native_check import (
    close_job, connect, launch, qualification_lease, win32gui, win32process,
)
from scene_activity import activity
from scene_clock import trace, collect, frequency, require, scene_qpc, sync_playwright, test_mapping
from scene_swap import correlate, describe, spacing


def children(p):
    return [c for c in p.children(recursive=True)
            if c.name().lower() == "msedgewebview2.exe"]


def listener(p, port):
    deadline = time.monotonic() + 12
    while p.poll() is None and time.monotonic() < deadline:
        hits = [(c.pid, c.create_time(), s.laddr.ip) for c in children(p)
                for s in c.net_connections(kind="tcp4")
                if s.status == "LISTEN" and s.laddr.port == port]
        if hits:
            require(len(hits) == 1 and hits[0][-1] == "127.0.0.1", "unexpected listener")
            return hits[0]
        time.sleep(0.1)
    raise RuntimeError("no owned WebView listener")


def desktop(p):
    windows = []

    def visit(hwnd, _):
        if (win32process.GetWindowThreadProcessId(hwnd)[1] == p.pid
                and win32gui.GetWindowText(hwnd) == "Astral Forge"):
            windows.append(hwnd)

    win32gui.EnumWindows(visit, None)
    require(len(windows) == 1, "ambiguous desktop count")
    return windows[0]


def owners(p, page):
    hwnd = desktop(p)
    require(win32gui.IsWindowVisible(hwnd), "desktop invisible")
    require(not win32gui.IsIconic(hwnd), "desktop still minimized")
    require(win32gui.GetForegroundWindow() == hwnd, "desktop lacks foreground")
    require(len(page.context.pages) == 1 and page.context.pages[0] == page, "unexpected target")
    roles = {"gpu-process": {}, "renderer": {}}
    for child in children(p):
        for role, members in roles.items():
            if "--type=" + role in child.cmdline():
                members[child.pid] = child.create_time()
    require(len(roles["gpu-process"]) == 1 and roles["renderer"], "missing WebView roles")
    return hwnd, roles


def checkpoint(page):
    result = page.evaluate("""async () => {
        const s = await window.__TAURI_INTERNALS__.invoke('snapshot');
        if (!window.sceneActive() || s.observation?.profile !== 'Standard' ||
            s.paused !== false || s.dropped !== 0 || s.faults !== 0 || !s.latest) return null;
        const {run, seq, mono} = s.latest;
        if (![run, seq, mono, s.saved, s.age].every(n => Number.isSafeInteger(n) && n >= 0)
            || s.age >= 3100 || !s.saved) return null;
        return [run, seq, mono, s.saved];
    }""")
    require(result, "inactive scene or unhealthy snapshot")
    return result


def recovery_cycles(p, page, owner, renderer):
    """After the compositor window, verify the same native view three times."""
    import win32api
    import win32con

    # A disposable runner has no ordinary second application to receive
    # foreground when our desktop minimizes. Give it a real, owned peer.
    peer = win32gui.CreateWindowEx(
        0, "STATIC", "Recovery check", win32con.WS_OVERLAPPEDWINDOW,
        20, 20, 240, 120, 0, 0, win32api.GetModuleHandle(None), None,
    )
    try:
        return switch_windows(p, page, owner, peer, renderer)
    finally:
        win32gui.DestroyWindow(peer)


def switch_windows(p, page, owner, peer, renderer):
    import ctypes
    import win32con

    hwnd = owner[0]
    show = ctypes.WinDLL("user32", use_last_error=True).ShowWindowAsync
    show.argtypes = (ctypes.c_void_p, ctypes.c_int)
    show.restype = ctypes.c_int
    page.evaluate(Path(__file__).with_name("hosted_recovery.js").read_text(encoding="utf8"))

    def iconic():
        require(p.poll() is None and win32gui.IsWindow(hwnd)
                and win32process.GetWindowThreadProcessId(hwnd)[1] == p.pid
                and win32gui.GetWindowText(hwnd) == "Astral Forge", "lost recovery window")
        return win32gui.IsIconic(hwnd)

    def activate():
        # This runs on a disposable Windows desktop only. Restoration is
        # asynchronous. Request foreground at most once for our own HWND.
        deadline = time.monotonic() + 3
        while iconic() or not win32gui.IsWindowVisible(hwnd):
            win32gui.PumpWaitingMessages()
            require(time.monotonic() < deadline, "restore did not show desktop")
            page.wait_for_timeout(50)
        # Let the asynchronous restore finish first. The Windows BOOL from
        # our one optional request is diagnostic only. Observe the actual HWND.
        natural = min(deadline, time.monotonic() + 0.75)
        outcome = "unrequested"
        while win32gui.GetForegroundWindow() != hwnd:
            win32gui.PumpWaitingMessages()
            if win32gui.GetForegroundWindow() == hwnd:
                break
            require(not iconic() and win32gui.IsWindowVisible(hwnd), "restore regressed")
            now = time.monotonic()
            require(now < deadline, "foreground unavailable")
            if now >= natural and outcome == "unrequested":
                require(win32gui.GetForegroundWindow() == peer, "unknown foreground owner")
                foreground = ctypes.WinDLL("user32").SetForegroundWindow
                foreground.argtypes = (ctypes.c_void_p,)
                foreground.restype = ctypes.c_int
                outcome = "accepted" if foreground(hwnd) else "declined"
                print("Hosted foreground request", outcome, flush=True)
            page.wait_for_timeout(50)
        require(owners(p, page) == owner and time.monotonic() <= deadline,
                "late or changed foreground owner")
        return outcome

    def receipt(minimized):
        result = page.evaluate("""async expected => {
            const s = await window.__TAURI_INTERNALS__.invoke('snapshot');
            if (s.minimized !== expected || s.observation?.profile !== 'Standard' ||
                s.paused !== false || s.dropped !== 0 || s.faults !== 0 ||
                !s.latest || !Number.isSafeInteger(s.age) || s.age < 0 || s.age >= 3100) return null;
            return [s.latest.run, s.latest.seq, s.latest.mono];
        }""", minimized)
        require(result and all(type(n) is int and 0 < n < 2**53 for n in result),
                "invalid native recovery snapshot")
        return result

    def moving():
        require(owners(p, page) == owner, "changed window or child identity")
        initial, first = page.evaluate("() => recovery.sample()")
        page.wait_for_timeout(400)
        latest, last = page.evaluate("() => recovery.sample()")
        require(initial[0] == latest[0] and len(first) == len(last) in (1, 2)
                and all(a != b for a, b in zip(first, last)), "cloud motion stopped")
        return latest, len(last)

    def mark(state, edge):
        key = f"forgeCycle{cycle}." + state + edge
        lo = time.perf_counter_ns()
        page.evaluate("key => { performance.mark(key); }", key)
        brackets[key] = lo, time.perf_counter_ns()

    def dwell(state):
        # No DevTools calls into the document inside a measured interval.
        visits[state] = []

        def check():
            begin_check = time.perf_counter_ns()
            win32gui.PumpWaitingMessages()
            if state == "minimized":
                require(iconic() and win32gui.GetForegroundWindow() == peer,
                        "lost minimized state")
            else:
                require(not iconic() and win32gui.IsWindowVisible(hwnd)
                        and win32gui.GetForegroundWindow() == hwnd, "lost visible state")
            visits[state].append((begin_check, time.perf_counter_ns()))

        check()
        mark(state, "Start")
        begin = time.perf_counter()
        check()
        while time.perf_counter() - begin < 4.05:
            page.wait_for_timeout(100)
            check()
        mark(state, "End")
        check()

    def foreground(state, previous):
        first, planes = moving()
        require(first[0] == previous[0] and first[1] >= previous[1]
                and first[2] >= previous[2], "changed visible run")
        dwell(state)
        last, final_planes = moving()
        require(planes == final_planes, "motion policy changed within interval")
        require(first[0] == last[0] and first[1] < last[1] and first[2] < last[2]
                and owners(p, page) == owner, "stale visible control")
        return last, planes

    def compare():
        start, before_planes = foreground("visible", prior)
        # Place the peer behind the app without activating either window.
        win32gui.SetWindowPos(peer, hwnd, 0, 0, 0, 0,
                              win32con.SWP_NOMOVE | win32con.SWP_NOSIZE |
                              win32con.SWP_NOACTIVATE | win32con.SWP_SHOWWINDOW)
        win32gui.PumpWaitingMessages()
        require(owners(p, page) == owner, "changed owner before minimize")
        page.evaluate("() => recovery.arm()")
        require(show(hwnd, win32con.SW_MINIMIZE), "minimize dispatch")
        # Keep the wait independent of animation frames in a minimized WebView.
        deadline = time.monotonic() + 5
        while True:
            win32gui.PumpWaitingMessages()
            if (iconic() and win32gui.GetForegroundWindow() == peer
                    and page.evaluate("() => recovery.hold()")):
                break
            require(time.monotonic() < deadline, "missing minimized scene or peer foreground")
            page.wait_for_timeout(100)
        first = receipt(True)
        begin = time.monotonic()
        require(begin <= deadline and iconic(), "late minimized acknowledgement")
        require(first[0] == start[0] and first[1] >= start[1] and first[2] >= start[2],
                "collector reversed on minimize")
        dwell("minimized")
        hidden = receipt(True)
        require(hidden[0] == first[0] and hidden[1] > first[1] and hidden[2] > first[2]
                and iconic(), "no continuity through minimized dwell")
        win32gui.PumpWaitingMessages()
        require(win32gui.GetForegroundWindow() == peer, "lost peer before restore")
        page.evaluate("() => recovery.release()")
        require(show(hwnd, win32con.SW_RESTORE), "restore dispatch")
        deadline = time.monotonic() + 7
        activation = activate()
        remaining = deadline - time.monotonic()
        require(remaining > 0, "late activation")
        page.wait_for_function("x => recovery.ready(x)", arg=hidden, timeout=remaining * 1000)
        # Require another rendered sample acquired beyond a new native snapshot.
        require(owners(p, page) == owner, "foreground changed before reference")
        reference = receipt(False)
        require(reference[0] == hidden[0] and reference[1] > hidden[1]
                and reference[2] > hidden[2], "collector reversed on restore")
        page.wait_for_function("x => recovery.ready(x)", arg=reference, timeout=5000)
        page.evaluate("() => recovery.settling()")
        page.wait_for_timeout(5100)
        signals = page.evaluate("() => recovery.settle()")
        start, _ = moving()
        require(start[0] == reference[0] and start[1] > reference[1]
                and start[2] > reference[2] and owners(p, page) == owner,
                "lost restored reading")
        latest, after_planes = foreground("restored", start)
        return latest, [cycle, *signals, activation], [before_planes, after_planes]

    rows, intervals = [], []
    prior, _ = moving()
    for cycle in range(1, 4):
        print("Starting hosted recovery", cycle, flush=True)
        brackets, visits = {}, {}
        events, (prior, row, planes) = trace(page.context, page, compare)
        require(owners(p, page) == owner, "changed ownership during trace")
        page.evaluate("() => { recovery.sample(); }")
        result = activity(events, renderer, cycle, brackets, visits)
        result.update(planes=planes, matched=planes[0] == planes[1])
        intervals.append(result)
        rows.append(row)
        del events
    require(sum(r["matched"] for r in intervals) >= 2, "insufficient matched controls")
    return rows, intervals


def observe(p, page, hwnd):
    page.emulate_media(reduced_motion="no-preference")
    page.evaluate("""() => {
        localStorage.setItem("ignition.preference", "Instant");
        localStorage.setItem("ignition.depth", "spatial");
        localStorage.setItem("ignition.centerpiece", "globe");
    }""")
    page.reload(wait_until="domcontentloaded", timeout=15000)
    errors = []
    page.on("pageerror", lambda _: errors.append(True))
    page.wait_for_selector(".native .status .on", timeout=25000)
    page.wait_for_timeout(10000)
    mode = page.evaluate("""() => {
        const visible = '.app.native:not(.still)[data-render=spatial][data-visible=true]';
        const el = selector => document.querySelector(visible + ' ' + selector);
        const view = () => [innerWidth, innerHeight, devicePixelRatio,
          !!document.querySelector(visible + '.compact'), !!el('.world[data-ready]')];
        const initial = JSON.stringify(view());
        const active = () => document.hasFocus() && !document.hidden &&
            !!el('.status .on') && !!el('.space:not(.flat) .node') &&
            !!el('.sun.shell') && initial === JSON.stringify(view());
        let failed = !active();
        const interrupt = () => { failed = true; };
        for (const event of ['blur','resize','pagehide']) window.addEventListener(event, interrupt);
        document.addEventListener('visibilitychange', interrupt);
        const watch = new MutationObserver(() => { if (!active()) interrupt(); });
        for (const node of document.querySelectorAll('.app,.space,.status strong,.world'))
            watch.observe(node, {attributes:true,
                attributeFilter:['class','data-render','data-visible','data-ready']});
        const bounds = JSON.stringify(view().slice(0, 3));
        window.sceneProfile = () => bounds === JSON.stringify(view().slice(0, 3)) &&
            !!el('.space:not(.flat) .node') && !!el('.sun.shell');
        window.sceneActive = () => !failed && active();
        return view();
    }""")
    print("Hosted WebView", page.context.browser.version, "width height DPR compact WebGL", mode)
    owner = owners(p, page)
    require(owner[0] == hwnd, "initial desktop changed")
    before = checkpoint(page)
    events, marks = collect(page.context, page)
    after = checkpoint(page)
    require(owners(p, page) == owner and not errors, "WebView changed or script error")
    require(before[0] == after[0] and all(x < y for x, y in zip(before[1:], after[1:])),
            "collection did not advance")
    hz = frequency()
    ticks, start, stop, error = scene_qpc(events, marks, hz)
    anchors = {e["name"]: e for e in events if e.get("name") in marks}
    renderer = anchors["forgeA4"]["pid"]
    require(renderer in owner[1]["renderer"], "unknown renderer")
    gpu = next(iter(owner[1]["gpu-process"]))
    describe(events, renderer, gpu)
    mask = [start <= n < stop for n in ticks]
    pairs, gaps = correlate(events, renderer, gpu, anchors["forgeA4"]["ts"],
                            anchors["forgeB0"]["ts"], mask)
    print("Submit count, exact links, unmatched", sum(mask), len(pairs), gaps)
    require(len(pairs) >= 2 and len(pairs) + sum(gaps.values()) == sum(mask),
            "no linked swap interval")
    begin = anchors["forgeA4"]["ts"] + 1_000_000
    require(pairs[0][0] < begin + 1_000_000 and pairs[-1][0] >= begin + 19_000_000,
            "incomplete linked endpoints")
    selected = [t for t, take in zip(ticks, mask) if take]
    del events
    cycles, intervals = recovery_cycles(p, page, owner, renderer)
    require(not errors, "script error during recovery")
    return dict(recovery_cycles=cycles, intervals=intervals, submits=len(selected), linked=len(pairs), unmatched=gaps, bound_us=error,
                submit_ms=spacing([t * 1_000_000 / hz for t in selected]),
                ack_ms=spacing([t for _, t in pairs]), saved_delta=after[-1] - before[-1])


def close_view(p, hwnd):
    import win32con

    require(win32gui.IsWindow(hwnd) and win32gui.GetWindowText(hwnd) == "Astral Forge"
            and win32process.GetWindowThreadProcessId(hwnd)[1] == p.pid,
            "lost desktop before close")
    win32gui.PostMessage(hwnd, win32con.WM_CLOSE, 0, 0)
    require(p.wait(timeout=8) == 0, "unclean hosted exit")


def run():
    require(capacity(), "insufficient hosted capacity")
    folder = Path("native/target/debug")
    parent = Path(os.environ["LOCALAPPDATA"]) / "com.astralforge.observatory"
    prefix = Path(os.environ["RUNNER_TEMP"]) / "af-native-scene"
    require(not any(parent.glob("sentinel*")) and not os.path.lexists(prefix)
            and sorted(f.name for f in folder.glob("*.exe")) == ["astral-forge.exe"]
            and not any(k.startswith(("AF_", "WEBVIEW2_")) or k in ("ASTRAL_MIB", "ASTRAL_DAYS")
                        for k in os.environ), "nonempty hosted configuration")
    prefix.mkdir()
    test_mapping()
    with qualification_lease(), sync_playwright() as play:
        require(capacity(), "capacity lost before launch")
        os.environ["AF_HOSTED_SCENE"] = "1"
        try:
            p, port = launch(folder, prefix)
        finally:
            del os.environ["AF_HOSTED_SCENE"]
        failures = []
        hwnd = None
        try:
            identity = listener(p, port)
            page = connect(play, port)
            require(listener(p, port) == identity, "listener changed")
            hwnd = desktop(p)
            report = observe(p, page, hwnd)
            require(p.poll() is None and listener(p, port) == identity, "lost ownership")
        except BaseException as exc:
            failures.append(exc)
        if hwnd is not None:
            try:
                # A lost foreground is a failed test, but must not block shutdown.
                require(p.poll() is None and p.is_running(), "desktop exited before close")
                close_view(p, hwnd)
            except BaseException as exc:
                failures.append(exc)
        try:
            close_job(p)
        except BaseException as exc:
            failures.append(exc)
        if failures:
            raise BaseExceptionGroup("native scene failed", failures)
        require(capacity(), "capacity lost at exit")
        closed(parent / "sentinel.echo.sqlite")
    print("Normal hosted exit, job empty and closed Echo integrity verified")
    print("Three verified restores [cycle, suspends, restores, document hidden at ack, foreground request result]",
          report.pop("recovery_cycles"))
    for row in report.pop("intervals"):
        print("Renderer three-second intervals, median/p95/max spacing ms", row)
    print("Native 20s, median/p95/max ms, compositor only", report)


if __name__ == "__main__":
    run()
