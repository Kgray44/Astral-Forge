"""Opt-in Windows integration checks on the reference laptop. Run from project root."""

from contextlib import contextmanager
from collections import Counter
from pathlib import Path
import argparse
import base64
import json
import os
import re
import socket
import statistics
import subprocess
import tempfile
import time
import threading
import shutil
from lab import Sentinel, psutil, watch, guard, stop
from machine_lease import low_level_lease, qualification_lease
from native_pairs import summarize
from sensor_owners import SENSOR_TOOLS
from observe import sync_playwright
import win32con
import win32gui
import win32process
import win32ts

out = Path("captures")
clock = time.monotonic
COMPETITORS = {
    "cargo.exe",
    "rustc.exe",
    "link.exe",
    "msbuild.exe",
    "cl.exe",
    "ninja.exe",
    "observe.exe",
    "lab.exe",
    "sentinel-reference.exe",
    "presentmon.exe",
    "ffmpeg.exe",
    *SENSOR_TOOLS,
}


def competing(names=COMPETITORS):
    # Inspect image names in memory only. No PID, paths or command lines in evidence.
    return any(
        name and name.casefold() in names
        for _, _, name, _ in win32ts.WTSEnumerateProcesses(None, 1, 0)
    )


def check_sensor_owner():
    if competing(SENSOR_TOOLS):
        raise InterruptedError("Sensor session in use")


def open_reference():
    check_sensor_owner()
    return Sentinel()


class Monitor:
    """Apply First Light admission to the entire session, including transitions."""

    def __init__(self, *, walkthrough=False):
        self.walkthrough = walkthrough
        self.done = threading.Event()
        self.failure = None
        self.p = None
        self.latest = None
        self.delivered = None
        self.cache_lock = threading.Lock()
        self.thread = threading.Thread(target=self.loop, daemon=True)
        self.sensor = open_reference()

    def publish(self, started, sample):
        with self.cache_lock:
            self.latest = started, sample.copy()

    def reference(self):
        # Only the watchdog polls First Light. Never duplicate a reference
        # row for a pair, refresh its timestamp or accept a stalled watchdog.
        self.verify()
        check_sensor_owner()
        with self.cache_lock:
            if self.latest is None:
                raise InterruptedError("Missing reference sample")
            started, sample = self.latest
            if clock() - started > 1.5 or (
                self.delivered is not None and sample["t"] <= self.delivered
            ):
                raise InterruptedError("Stale reference sample")
            self.delivered = sample["t"]
            return sample.copy()

    def begin(self, prefix=None, *, desktop=False):
        # Summarize only checked samples. Never save the whole First Light row,
        # process identities, or individual input timestamps during admission.
        reasons = Counter()
        ranges = {
            key: []
            for key in (
                "zone", "temp", "ceiling", "apuW", "power", "busy", "gpu",
                "free", "age", "collection_seconds",
            )
        }
        longest = 0
        reason = None
        quiet = 0
        for _ in range(120):
            time.sleep(1)
            check_sensor_owner()
            started = clock()
            d = self.sensor.sample(identify_gpu=self.walkthrough)
            reason = watch(d, False, walkthrough=self.walkthrough) or ("overlapping work" if competing() else None)
            # The AERO lost 520 MiB during WebView startup. Reserve 768 MiB
            # before launch and keep First Light's full running floor.
            if desktop and not reason and d["free"] < 6144 + 768:
                reason = "desktop memory"
            quiet = 0 if reason else quiet + 1
            reasons[reason or "ready"] += 1
            longest = max(longest, quiet)
            for key, values in ranges.items():
                values.append(d[key])
            if prefix is not None and (quiet >= 4 or sum(reasons.values()) % 30 == 0):
                summary = {
                    "checks": sum(reasons.values()),
                    "reasons": reasons,
                    "longest_ready": longest,
                    "min_median_max": {
                        k: [min(v), statistics.median(v), max(v)]
                        for k, v in ranges.items()
                    },
                }
                with (prefix / "admission.jsonl").open("a", encoding="ascii") as log:
                    print(json.dumps(summary, allow_nan=False), file=log)
                print("Admission", summary, flush=True)
            if quiet >= 4:
                self.publish(started, d)
                self.thread.start()
                return
        raise InterruptedError(
            f"No steady admission window ({reason or 'short quiet period'})"
        )

    def own(self, p):
        self.p = p
        if self.failure and p.poll() is None:
            p.kill()
            p.wait()
        self.verify()

    def loop(self):
        start = clock()
        try:
            while not self.done.wait(0.7):
                if clock() - start > 170 or any(
                    shutil.disk_usage(v + ":/").free <= 31 * 1024**3 for v in "CD"
                ):
                    raise InterruptedError("Time or storage budget")
                if competing():
                    raise InterruptedError("overlapping work")
                started = clock()
                d = self.sensor.sample(identify_gpu=self.walkthrough)
                try:
                    watch(d, True, walkthrough=self.walkthrough)
                    self.publish(started, d)
                except InterruptedError:
                    print(
                        "Last check",
                        {
                            k: d.get(k)
                            for k in (
                                "zone",
                                "temp",
                                "busy",
                                "gpu",
                                "free",
                                "apuW",
                                "power",
                            )
                        },
                        flush=True,
                    )
                    raise
        except Exception as e:
            self.failure = e
            print("Hold", e, flush=True)
            if self.p is not None and self.p.poll() is None:
                self.p.kill()

    def verify(self):
        if self.failure:
            raise self.failure

    def end(self):
        self.done.set()
        # Keep the lease through the last possible in-flight sensor read.
        self.thread.join()
        self.verify()


def environment():
    return {k: v for k, v in os.environ.items() if k.upper() != "REACTBITS_LICENSE_KEY"}


def reserve_receipt():
    subprocess.run(
        [
            "powershell.exe",
            "-MTA",
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            str(guard),
            "-EstimatedCBytes",
            str(768 << 20),
            "-EstimatedDBytes",
            str(256 << 20),
        ],
        check=True,
    )


def ready():
    if stop.exists():
        raise InterruptedError("manual stop")
    if any(
        p.info["name"] in ("astral-forge.exe", "sentinel-check.exe")
        for p in psutil.process_iter(["name"])
    ):
        raise RuntimeError("Exit existing Astral Forge first")


def compare(folder, prefix, monitor):
    with (
        (prefix / "native.jsonl").open("x") as data,
        (prefix / "reference.jsonl").open("x") as reference,
        (prefix / "storage.jsonl").open("x") as receipt,
    ):
        monitor.verify()
        rows = []
        with enrolled_collector(
            [folder / "sentinel-check.exe", "compare"],
            monitor,
            stdout=data,
            stderr=receipt,
        ) as p:
            for _ in range(18):
                time.sleep(1)
                monitor.verify()
                d = monitor.reference()
                print(json.dumps(d), file=reference, flush=True)
                if (
                    stop.exists()
                    or not d["ac"]
                    or d["throttle"]
                    or d["limit"] < 100
                    or d["temp"] >= 74
                    or d["zone"] >= 88
                ):
                    raise InterruptedError("reference hold")
                rows.append(d)
                if p.poll() is not None:
                    break
            assert p.wait(timeout=3) == 0
    batches = [
        json.loads(v)
        for v in (prefix / "native.jsonl").read_text(encoding="utf8").splitlines()
    ]
    last = batches[-1]["metrics"]
    print(
        "native",
        {
            k: (m["value"], m["quality"])
            for k, m in last.items()
            if not k.startswith("lp.")
        },
    )
    print("LPs", sum(k.startswith("lp.") for k in last))
    result = summarize(batches, rows)
    print(json.dumps(result))
    if not result["pairs"]:
        raise InterruptedError("No unambiguous paired samples")
    print((prefix / "storage.jsonl").read_text())


def window(p, name):
    def match(hwnd, hits):
        if win32process.GetWindowThreadProcessId(hwnd)[1] != p.pid:
            return
        if name == "main":
            if win32gui.GetWindowText(hwnd) == "Astral Forge":
                hits.append(hwnd)
        elif win32gui.GetClassName(hwnd) == name:
            hits.append(hwnd)

    for _ in range(40):
        hits = []
        win32gui.EnumWindows(match, hits)
        if hits:
            return hits[0]
        time.sleep(0.05)
    raise RuntimeError("Missing native window " + name)


def tray(p, label, proof=None):
    # Request a right-click from our own tray-icon 0.27 window only.
    # Verify the actual native menu and target item before dispatching it.
    hwnd = window(p, "tray_icon_app")
    win32gui.PostMessage(hwnd, 6002, 0, win32con.WM_RBUTTONUP)
    menu_window = window(p, "#32768")
    menu = win32gui.SendMessage(menu_window, 0x01E1, 0, 0)  # MN_GETHMENU
    import ctypes

    api = ctypes.windll.user32
    entries = {}
    for pos in range(api.GetMenuItemCount(menu)):
        text = ctypes.create_unicode_buffer(100)
        api.GetMenuStringW(menu, pos, text, 100, 0x400)
        entries[text.value.replace("&", "")] = api.GetMenuItemID(menu, pos)
    print("Tray", list(entries), flush=True)
    if proof:
        # Owned native menu only. Never copy pixels from the desktop.
        import win32ui

        x, y, right, bottom = win32gui.GetWindowRect(menu_window)
        width, height = right - x, bottom - y
        assert 0 < width <= 1600 and 0 < height <= 1600
        dc = win32gui.GetWindowDC(menu_window)
        src = win32ui.CreateDCFromHandle(dc)
        mem = src.CreateCompatibleDC()
        bmp = win32ui.CreateBitmap()
        try:
            bmp.CreateCompatibleBitmap(src, width, height)
            mem.SelectObject(bmp)
            if api.PrintWindow(menu_window, mem.GetSafeHdc(), 0):
                bmp.SaveBitmapFile(mem, str(proof))
        finally:
            mem.DeleteDC()
            win32gui.ReleaseDC(menu_window, dc)
            win32gui.DeleteObject(bmp.GetHandle())
    win32gui.PostMessage(hwnd, win32con.WM_CANCELMODE, 0, 0)
    if label not in entries:
        raise RuntimeError("Menu mismatch")
    time.sleep(0.2)
    win32gui.PostMessage(hwnd, win32con.WM_COMMAND, entries[label], 0)
    time.sleep(0.5)


def connect(play, port):
    for _ in range(120):
        try:
            with socket.create_connection(("127.0.0.1", port), timeout=0.1):
                break
        except OSError:
            time.sleep(0.1)
    browser = play.chromium.connect_over_cdp(f"http://127.0.0.1:{port}", timeout=7000)
    return await_observatory(browser)


def await_observatory(browser):
    # The dedicated profile owns one window. Playwright's sync event loop
    # must run for the initial about:blank target to commit navigation.
    if len(browser.contexts) != 1:
        raise RuntimeError("Unexpected WebView context count")
    context = browser.contexts[0]
    pages = context.pages
    if len(pages) > 1:
        raise RuntimeError("Ambiguous WebView target")
    page = pages[0] if pages else context.wait_for_event("page", timeout=7000)
    origin = re.compile(r"^https?://tauri\.localhost/")
    page.wait_for_url(origin, wait_until="commit", timeout=12000)
    if not origin.match(page.url):
        raise RuntimeError("Unexpected WebView origin")
    page.set_default_timeout(5000)
    page.wait_for_selector(".ignition, .native", timeout=12000)
    return page


CONTROLLER_JOB = r"Global\AstralForge.NativeController.v1"


def controller_job(walkthrough):
    """The outer owner enrolls the suspended child. Never inherit the job handle."""
    import ctypes
    import win32api
    import win32job

    win32api.SetLastError(0)
    job = win32job.CreateJobObject(None, CONTROLLER_JOB)
    if win32api.GetLastError() == 183:
        job.Close()
        raise BlockingIOError("Native controller job already exists")
    kind = win32job.JobObjectExtendedLimitInformation
    limits = win32job.QueryInformationJobObject(job, kind)
    limits["BasicLimitInformation"]["LimitFlags"] |= win32job.JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
    win32job.SetInformationJobObject(job, kind, limits)
    if not walkthrough:
        return job
    # JobObjectCpuRateControlInformation, ENABLE | HARD_CAP, 8% of the host.
    rate = (ctypes.c_uint32 * 2)(1 | 4, 800)
    if not ctypes.windll.kernel32.SetInformationJobObject(
        ctypes.c_void_p(int(job)), 15, ctypes.byref(rate), ctypes.sizeof(rate)
    ):
        raise ctypes.WinError()
    return job


def launch(folder, prefix, walkthrough=False):
    env = environment()
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        port = s.getsockname()[1]
    env["WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"] = (
        f"--remote-debugging-port={port} --disk-cache-size=8388608"
    )
    env["WEBVIEW2_USER_DATA_FOLDER"] = str((prefix / "webview").resolve())
    return enrolled_process([folder / "astral-forge.exe"], env, walkthrough), port


def enrolled_process(
    args, env, walkthrough=False, *, stdout=None, stderr=subprocess.PIPE
):
    import win32job
    import win32api

    job = controller_job(walkthrough)
    flags = win32process.CREATE_SUSPENDED
    if walkthrough:
        flags |= subprocess.BELOW_NORMAL_PRIORITY_CLASS
    try:
        p = psutil.Popen(
            args, env=env, stdout=stdout, stderr=stderr, creationflags=flags
        )
        try:
            handle = win32api.OpenProcess(
                win32con.PROCESS_SET_QUOTA | win32con.PROCESS_TERMINATE, False, p.pid
            )
            try:
                win32job.AssignProcessToJobObject(job, handle)
            finally:
                handle.Close()
            p.controller_job = job
            p.resume()
            return p
        except BaseException:
            if p.poll() is None:
                p.kill()
            p.wait(timeout=6)
            raise
    except BaseException:
        job.Close()
        raise


def close_job(p):
    import win32job

    job = getattr(p, "controller_job", None)
    if job is not None:
        try:
            for _ in range(60):
                info = win32job.QueryInformationJobObject(
                    job, win32job.JobObjectBasicAccountingInformation
                )
                if not info["ActiveProcesses"]:
                    break
                time.sleep(0.1)
            else:
                raise InterruptedError("Native worker cleanup unconfirmed")
        finally:
            job.Close()


@contextmanager
def enrolled_collector(args, monitor, **streams):
    monitor.verify()
    p = enrolled_process(args, environment(), **streams)
    try:
        monitor.own(p)
        yield p
    finally:
        try:
            if p.poll() is None:
                p.kill()
            p.wait(timeout=6)
        finally:
            try:
                close_job(p)
            finally:
                if p.stderr is not None:
                    p.stderr.close()


def finish(p):
    try:
        close_desktop(p)
    finally:
        close_job(p)


def close_desktop(p):
    if p.poll() is not None:
        print("Shell exited", p.returncode, flush=True)
        if os.environ.get("GITHUB_ACTIONS") == "true":
            print(p.stderr.read(1024).decode(errors="replace"))
    if p.poll() is None:
        try:
            tray(p, "Exit Astral Forge")
            assert p.wait(timeout=4) == 0
        except Exception as error:
            print("Tray shutdown failed", error)
            if p.poll() is None:
                p.kill()
                p.wait()
            raise


def button(page, name):
    return page.get_by_role("button", name=name, exact=True).first


def dashboard(page):
    # The accessible name includes the current count of pinned lanes.
    # Match the workspace only, never a saved dashboard or a metric action.
    return page.get_by_role("group", name="Telemetry explorer", exact=True).get_by_role(
        "button", name=re.compile(r"^Dashboard\s*[0-6]$")
    )


def check(page, prefix, p, folder, port):
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    cdp = page.context.new_cdp_session(page)
    frames = []
    size = 0

    def record(event):
        nonlocal size
        cdp.send("Page.screencastFrameAck", {"sessionId": event["sessionId"]})
        timestamp = event["metadata"]["timestamp"]
        if (frames and timestamp - frames[-1][0] < 1 / 25) or len(frames) >= 800:
            return
        raw = base64.b64decode(event["data"])
        if size + len(raw) > 128 * 1024**2:
            return
        size += len(raw)
        name = f"motion-{len(frames):04d}.jpg"
        (prefix / name).write_bytes(raw)
        with (prefix / "frames.jsonl").open("a", encoding="ascii") as log:
            print(json.dumps([timestamp, name]), file=log)
        frames.append((timestamp, name))

    cdp.on("Page.screencastFrame", record)
    cdp.send(
        "Page.startScreencast",
        {
            "format": "jpeg",
            "quality": 90,
            "everyNthFrame": 2,
            "maxWidth": 1600,
            "maxHeight": 1000,
        },
    )

    def capture(label):
        if stop.exists():
            raise InterruptedError("stop")
        page.wait_for_timeout(950)
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
        page.screenshot(path=prefix / (label + ".png"), full_page=label != "dpi")
        print(
            label,
            page.locator(".status strong").inner_text(),
            page.locator("canvas").count(),
            flush=True,
        )

    print("Connected to native observatory", flush=True)
    # The screencast already records the opening. A simultaneous full-size
    # PNG capture competes with renderer initialization on the laptop.
    page.wait_for_selector(".status .on", timeout=34000)
    page.wait_for_selector(".approachVeil", state="detached")
    print(
        "Handoff",
        page.locator(".native").evaluate("e=>[e.dataset.release,e.dataset.textures]"),
        flush=True,
    )
    capture("core")
    button(page, "Hardware Atlas").focus()
    page.keyboard.press("Enter")
    for name in ["CPU", "Storage", "GPU", "iGPU"]:
        button(page, name).click()
        capture(name)
        if name == "Storage":
            for index, disk in enumerate(page.locator(".drives button").all()[1:3]):
                disk.click()
                capture(f"disk-{index}")
    button(page, "Signals").click()
    # This source is owned by Core. The old NVML path is intentionally
    # absent. Require real history through the new T9 and legacy views.
    page.get_by_label("Search metrics").fill("GlobalMemoryStatusEx")
    page.get_by_role("button", name="Pin Available", exact=True).click()
    capture("signals")
    dashboard(page).click()
    page.locator(".comparison").get_by_role("button", name="History", exact=True).click()
    page.wait_for_function(
        r"""() => Array.from(document.querySelectorAll(".comparison .lane"))
          .some(l => l.querySelector("strong")?.textContent === "Available" &&
            /\b[1-9][0-9]* samples/.test(l.textContent))"""
    )
    # Compare a committed batch in the owned WebView. Export only the
    # result of the equality check, with the actual data kept in the app.
    matched = page.evaluate(
        """async () => {
          const call = window.__TAURI_INTERNALS__.invoke.bind(window.__TAURI_INTERNALS__);
          const page = await call("telemetry", {run: "", after: 0, known: {}});
          const b = page.body.frames.map(f => f.batch).find(b =>
            b.provider === "phase1.sentinel" && b.samples.some(s =>
              s.id === "free" && s.quality === "Good" && Number.isFinite(s.value?.Gauge)));
          if (!b) return false;
          const result = await call("echo_series", {
            provider: b.provider, id: "free", start: b.stamp.utc_us - 1, end: b.stamp.utc_us
          });
          return !result.truncated && result.epochs.flatMap(e => e.batches).some(r =>
            r.sequence === b.sequence && r.generation === b.generation &&
            r.provider_version === b.provider_version &&
            JSON.stringify(r.stamp) === JSON.stringify(b.stamp) &&
            JSON.stringify(r.samples[0]) === JSON.stringify(b.samples.find(s => s.id === "free")));
        }"""
    )
    if not matched:
        raise InterruptedError("Windows memory sample mismatch")
    (prefix / "echo-match.txt").write_text("phase1.sentinel free matched")
    capture("dashboard")
    button(page, "Observation").click()
    page.locator(".provider-state").filter(has_text="phase1.sentinel").locator(".ok").wait_for()
    capture("observation")
    button(page, "Catalog").click()
    page.get_by_label("Search metrics").fill("GlobalMemoryStatusEx")
    page.get_by_role("button", name="History for Available", exact=True).click()
    page.get_by_label("Time range").select_option("30000")
    page.get_by_label("Inspect recorded sample").press("ArrowLeft")
    capture("history")
    button(page, "System Core").click()
    button(page, "Flat").click()
    capture("flat")
    assert not page.locator("canvas").count()
    button(page, "Spatial").click()
    page.emulate_media(reduced_motion="reduce")
    capture("reduced")
    assert not page.locator("canvas").count()
    cdp.send("Page.stopScreencast")
    if len(frames) > 1:
        with (prefix / "motion.txt").open("x") as stream:
            for (at, name), (next_at, _) in zip(frames, frames[1:]):
                print(f"file {name}\nduration {next_at - at:.6f}", file=stream)
            print("file", frames[-1][1], file=stream)
    cdp.send(
        "Emulation.setDeviceMetricsOverride",
        dict(width=1100, height=760, deviceScaleFactor=2, mobile=False),
    )
    capture("dpi")
    cdp.send("Emulation.clearDeviceMetricsOverride")
    page.emulate_media(reduced_motion="no-preference")
    # Hold one real reply inside this disposable WebView to exercise IPC latency.
    # Do not alter values, backend clocks, or the normal application build.
    page.evaluate("""() => {
      const callbacks = window.__TAURI_INTERNALS__.callbacks;
      callbacks.set = function(k, f) {
        return Map.prototype.set.call(this, k, value => {
          if (value?.latest && Object.hasOwn(value, 'age')) {
            delete callbacks.set;
            setTimeout(() => f(value), 6000);
          } else f(value);
        });
      };
    }""")
    page.wait_for_selector(".status strong:text('Stale')", timeout=8000)
    assert not page.locator("canvas").count()
    capture("stale")
    page.wait_for_selector(".status .on", timeout=7500)
    main = window(p, "main")
    win32gui.ShowWindow(main, win32con.SW_MINIMIZE)
    page.wait_for_timeout(1800)
    print(
        "minimize",
        page.evaluate(
            "[document.hidden,document.querySelector('.native').dataset.render]"
        ),
    )
    assert not page.locator("canvas").count()
    win32gui.ShowWindow(main, win32con.SW_RESTORE)
    capture("restored")
    tray(p, "Pause Sentinel", prefix / "tray.bmp")
    page.wait_for_selector(".status strong:text('Paused')")
    capture("paused")
    tray(p, "Resume Sentinel")
    page.wait_for_selector(".status .on")
    win32gui.PostMessage(main, win32con.WM_CLOSE, 0, 0)
    time.sleep(6)
    assert p.poll() is None and not win32gui.IsWindow(main)
    child = subprocess.run([folder / "astral-forge.exe"], env=environment(), timeout=6)
    assert child.returncode == 0
    print("reopened", window(p, "main"), flush=True)
    assert not errors, errors


def usage(p):
    if not p:
        return {}, 0
    cpu, rss = {}, 0
    for child in [p, *p.children(recursive=True)]:
        try:
            t = child.cpu_times()
            cpu[(child.pid, child.create_time())] = t.user + t.system
            rss += child.memory_info().rss
        except psutil.NoSuchProcess:
            raise InterruptedError("Process tree changed during measurement")
    return cpu, rss / 1048576


def tree_cpu(before, after, wall, processors):
    if before.keys() != after.keys() or any(after[k] < t for k, t in before.items()):
        return None
    return 100 * sum(after[k] - t for k, t in before.items()) / wall / processors


def observe_cost(mode, seconds, verify, p=None, page=None, sample=None):
    """Matched in-memory work. All sensor ownership stays with the caller."""
    if not 1 <= seconds <= 10:
        raise ValueError("Window outside time budget")
    source = "\n".join(f"def f{i}(x): return x * {i} + 11" for i in range(128))
    if page:
        if mode not in ("spatial", "flat"):
            raise ValueError("Do not drive the hidden renderer")
        render = "spatial" if mode == "spatial" else "suspended"
        page.wait_for_selector(
            f'.native[data-visible="true"][data-render="{render}"] .status .on'
        )
        page.wait_for_selector(
            f'button[aria-label="{mode.title()}"][aria-pressed=true]'
        )
        page.evaluate(
            """ms=>{
          const times=window.afFrames=[];
          const end=performance.now()+ms;
          function step(t){
            if(document.hidden || window.afFrames!==times || t>end || times.length>=4000)return;
            times.push(t);requestAnimationFrame(step);
          }
          requestAnimationFrame(step);
        }""",
            seconds * 1000,
        )
    before, _ = usage(p)
    # Python 3.12 on Windows may use 15.625 ms GetTickCount64 for monotonic.
    # These short compile units need the same high-resolution timer as First Light.
    timer = time.perf_counter
    begin = timer()
    samples, durations = [], []
    for i in range(seconds):
        verify()
        if sample:
            samples.append(sample())
        for _ in range(3):
            scope = {}
            start = timer()
            exec(compile(source, "reference", "exec"), scope)
            assert scope["f127"](2) == 265
            elapsed = timer() - start
            if elapsed <= 0:
                raise InterruptedError("Compile interval below timer resolution")
            durations.append(elapsed)
            time.sleep(0.1)
        time.sleep(max(0, begin + i + 1 - timer()))
    after, mem = usage(p)
    wall = timer() - begin
    verify()
    row = dict(
        mode=mode,
        wall=wall,
        cpu=tree_cpu(before, after, wall, psutil.cpu_count()),
        rss=mem,
        compile_ms=1000 * statistics.median(durations),
        units_per_active_second=len(durations) / sum(durations),
        units_per_second=len(durations) / wall,
    )
    if samples:
        for k in ("zone", "temp", "busy", "gpu", "power", "apuW"):
            row[k] = statistics.mean(d[k] for d in samples)
    if page:
        times = page.evaluate("afFrames.slice()")
        intervals = sorted(b - a for a, b in zip(times, times[1:]) if b > a)
        row.update(
            hidden=page.evaluate("document.hidden"),
            canvases=page.locator("canvas").count(),
            raf_hz=1000 / statistics.mean(intervals) if intervals else None,
            p95_ms=intervals[(95 * len(intervals) - 1) // 100] if intervals else None,
        )
        if row["hidden"] or not page.locator(".status .on").count():
            raise InterruptedError(
                "Lost foreground or live telemetry during measurement"
            )
    return row


def cost(folder, prefix, monitor):
    def measure(mode, p=None, page=None):
        time.sleep(2)
        monitor.verify()
        row = observe_cost(mode, 10, monitor.verify, p, page, monitor.reference)
        print(row, flush=True)
        with (prefix / "cost.jsonl").open("a") as f:
            print(json.dumps(row), file=f)
        if row["cpu"] is None:
            raise InterruptedError("Process identity or CPU clock changed")

    measure("baseline")
    monitor.verify()
    with enrolled_collector(
        [folder / "sentinel-check.exe", "collector"],
        monitor,
        stderr=subprocess.DEVNULL,
    ) as collector:
        measure("collector", collector)
        assert collector.wait(timeout=38) == 0
    with sync_playwright() as play:
        monitor.verify()
        p, port = launch(folder, prefix)
        try:
            monitor.own(p)
            page = connect(play, port)
            if page.locator(".ignition").count():
                button(page, "Skip First Ignition").click()
            page.wait_for_selector(".status .on")
            page.wait_for_timeout(4000)
            main = window(p, "main")
            measure("spatial", p, page)
            button(page, "Flat").click()
            measure("flat", p, page)
            button(page, "Spatial").click()
            win32gui.ShowWindow(main, win32con.SW_MINIMIZE)
            assert win32gui.IsIconic(main)
            measure("minimized", p)
            assert win32gui.IsIconic(main)
            win32gui.PostMessage(main, win32con.WM_CLOSE, 0, 0)
            time.sleep(3)
            assert not win32gui.IsWindow(main)
            measure("closed", p)
        finally:
            finish(p)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("mode", choices=["compare", "journey", "cost"])
    parser.add_argument("folder", type=Path)
    args = parser.parse_args()
    # No path creation, preflight, sensor initialization or second owner if
    # the machine slot is held. Denied outer attempts leave a console receipt.
    prefix = None
    try:
        with qualification_lease():
            reserve_receipt()
            out.mkdir(exist_ok=True)
            # Windows can return the same clock tick for consecutive attempts.
            prefix = Path(tempfile.mkdtemp(prefix="native-", dir=out))
            print(prefix, flush=True)
            ready()
            with low_level_lease():
                monitor = Monitor(walkthrough=args.mode == "journey")
                try:
                    exercise(args, prefix, monitor)
                finally:
                    monitor.sensor.close()
                # Check the last watchdog interval before releasing either lease.
                check_sensor_owner()
            pending = prefix / "pending.txt"
            pending.write_text(args.mode, encoding="ascii")
        # A failed mutex release or crash must never leave an eligible attempt.
        pending.rename(prefix / "complete.txt")
    except (Exception, KeyboardInterrupt) as exc:
        print("Interrupted", args.mode, type(exc).__name__, flush=True)
        if prefix is not None:
            reason = (
                str(exc)
                if isinstance(exc, (InterruptedError, BlockingIOError))
                else type(exc).__name__
            )
            try:
                (prefix / "interrupted.txt").write_text(args.mode + " " + reason)
            except OSError:
                # Preserve the original failure. Without completion the run is excluded.
                pass
        raise


def exercise(args, prefix, monitor):
    monitor.begin(prefix, desktop=args.mode in ("journey", "cost"))
    try:
        if args.mode == "compare":
            compare(args.folder, prefix, monitor)
        elif args.mode == "cost":
            cost(args.folder, prefix, monitor)
        else:
            with sync_playwright() as play:
                monitor.verify()
                p, port = launch(args.folder, prefix, walkthrough=True)
                try:
                    monitor.own(p)
                    page = connect(play, port)
                    check(page, prefix, p, args.folder, port)
                finally:
                    finish(p)
    finally:
        monitor.end()


if __name__ == "__main__":
    main()
