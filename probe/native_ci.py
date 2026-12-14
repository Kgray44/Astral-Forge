"""Hosted Windows user-path check. Only the smoke binary reports DOM stages in its title."""

import os
import statistics
from pathlib import Path
import time
from native_check import finish, tray, environment, psutil, enrolled_process, qualification_lease
import win32gui
import win32process
import win32con
import subprocess


def smoke():
    assert os.environ.get("GITHUB_ACTIONS") == "true"
    exe = Path("native/target/debug/astral-forge.exe")
    env = environment()
    env["AF_SMOKE_MEMORY"]="1"
    env["WEBVIEW2_USER_DATA_FOLDER"] = str(
        Path(os.environ["RUNNER_TEMP"]) / "af-webview"
    )
    p = enrolled_process([exe, "--background"], env)

    def sample_tree(mode):
        # Repeated short observations on this hosted job only. Discard a
        # window if membership changes. Never export process identifiers.
        def snapshot():
            result={}
            for proc in [p,*p.children(recursive=True)]:
                try:
                    cpu=proc.cpu_times()
                    result[(proc.pid,proc.create_time())]=(cpu.user+cpu.system,proc.memory_info().rss)
                except psutil.NoSuchProcess:
                    return {}
            return result
        windows=[]
        for _ in range(3):
            a=snapshot()
            start=time.monotonic()
            time.sleep(2)
            b=snapshot()
            elapsed=time.monotonic()-start
            if a and a.keys()==b.keys():
                windows.append((100*sum(b[k][0]-a[k][0] for k in a)/elapsed/psutil.cpu_count(),
                    sum(x[1] for x in b.values())/1048576))
        print("T10 hosted",mode,len(windows),"complete windows",flush=True)
        for label,values in zip(["normalized CPU percent","tree RSS MiB"],zip(*windows)):
            print(label,[round(x,3) for x in values],"mean",round(statistics.mean(values),3),
                "SD",round(statistics.stdev(values),3) if len(values)>1 else None,flush=True)

    def stage(label, counters=False):
        last = ""
        for _ in range(240):
            assert p.poll() is None
            hits = []

            def find(hwnd, hits):
                if win32process.GetWindowThreadProcessId(hwnd)[1] == p.pid:
                    title = win32gui.GetWindowText(hwnd)
                    if title.startswith("AF test "):
                        hits.append((hwnd, title))

            win32gui.EnumWindows(find, hits)
            for hwnd, title in hits:
                if title != last:
                    print(" ".join(title.split()[:3]), flush=True)
                    last = title
                if title.startswith("AF test failed display worker "):
                    # Only expose a known public Sentinel fault, never a metric.
                    fault = title.split()[-1]
                    if fault in {"Invalid", "Dependency", "Exhausted", "Timeout", "Disconnected", "Failed", "Conflict", "Incompatible"}:
                        print("Display worker", fault, flush=True)
                assert "failed" not in title
                expected = "AF test " + label
                if counters and title.startswith(expected + " "):
                    run, seq, mono = map(int, title[len(expected) :].split())
                    return hwnd, (run, seq, mono)
                if not counters and title == expected:
                    return hwnd
            time.sleep(0.1)
        raise RuntimeError("Missing stage " + label)

    def hide_show(opened_at, previous=None):
        hwnd, (run, seq, mono) = stage("hide", counters=True)
        # Discount startup/replay time and one possible immediate sample.
        # Only credit samples beyond what 1 Hz foreground polling could produce.
        foreground = 1 + int(time.monotonic() - opened_at)
        if previous is None:
            assert seq >= foreground + 3, "no background samples before first open"
        else:
            old_run, old_seq, old_mono = previous
            assert run == old_run, "sampler restarted when the window closed"
            assert seq >= old_seq + foreground + 3 and mono >= old_mono + 4500
            print("Same collector advanced while the window was closed", flush=True)
        win32gui.ShowWindow(hwnd, win32con.SW_HIDE)
        time.sleep(3)
        assert not win32gui.IsWindowVisible(hwnd)
        win32gui.ShowWindow(hwnd, win32con.SW_SHOW)

    try:
        time.sleep(2)
        sample_tree("background")
        assert p.poll() is None
        windows = []

        def visible(hwnd, found):
            if win32process.GetWindowThreadProcessId(hwnd)[1] != p.pid:
                return
            if not win32gui.IsWindowVisible(hwnd):
                return
            kind = win32gui.GetClassName(hwnd)
            # Tao 0.38 and single-instance 2.5.5 set WS_VISIBLE on their
            # layered event targets even when no observatory exists.
            if kind in {
                "Tao Thread Event Target",
                "com.astralforge.observatory-sic",
            } and (
                win32gui.GetWindowLong(hwnd, win32con.GWL_EXSTYLE)
                & win32con.WS_EX_LAYERED
            ):
                return
            found.append(kind)

        win32gui.EnumWindows(visible, windows)
        assert not windows, f"background launch opened a visible window {windows}"
        assert not any(
            child.name().lower() == "msedgewebview2.exe"
            for child in p.children(recursive=True)
        ), "WebView2 started before opening the observatory"
        opened_at = time.monotonic()
        tray(p, "Open observatory")
        hide_show(opened_at)
        stage("explorer-cost")
        sample_tree("visible Explorer")
        hwnd = stage("minimize")
        win32gui.ShowWindow(hwnd, win32con.SW_MINIMIZE)
        time.sleep(1)
        sample_tree("minimized")
        assert win32gui.IsIconic(hwnd)
        win32gui.ShowWindow(hwnd, win32con.SW_RESTORE)
        stage("pause")
        tray(p, "Pause Sentinel")
        stage("resume")
        tray(p, "Resume Sentinel")
        stage("settings")
        _, previous = stage("done", counters=True)
        win32gui.PostMessage(hwnd, win32con.WM_CLOSE, 0, 0)
        time.sleep(1)
        assert not win32gui.IsWindow(hwnd) and p.poll() is None
        time.sleep(6)
        assert p.poll() is None
        opened_at = time.monotonic()
        subprocess.run([exe], timeout=10, check=True, env=env)
        hide_show(opened_at, previous)
        stage("minimize")
    finally:
        finish(p)


if __name__ == "__main__":
    with qualification_lease():
        smoke()
