"""Bounded estimates for the public Windows CI binary. Never use on the AERO."""

import json
import os
from pathlib import Path
import time
import win32process

from native_check import (
    close_job,
    environment,
    enrolled_process,
    finish,
    observe_cost,
    win32con,
    win32gui,
)
from machine_lease import qualification_lease


def window_title(process, hwnd, *, minimized):
    if (
        not win32gui.IsWindow(hwnd)
        or win32process.GetWindowThreadProcessId(hwnd)[1] != process.pid
        or bool(win32gui.IsIconic(hwnd)) != minimized
    ):
        raise InterruptedError("Window identity or visibility changed")
    return win32gui.GetWindowText(hwnd)


def suspend(process, hwnd, arm):
    requested = f"AF test {arm} minimized"
    expected = f"AF test {arm} suspended"
    if window_title(process, hwnd, minimized=False) != requested:
        raise InterruptedError("Stale suspension request")
    begin = time.perf_counter()
    win32gui.ShowWindow(hwnd, win32con.SW_MINIMIZE)
    while True:
        title = window_title(process, hwnd, minimized=True)
        elapsed = time.perf_counter() - begin
        if elapsed >= 6 or process.poll() is not None:
            raise InterruptedError("Missing suspension acknowledgment")
        if title == expected:
            return title, elapsed
        if title != requested:
            raise InterruptedError("Unexpected suspension acknowledgment")
        time.sleep(0.05)


def run():
    if (
        os.environ.get("GITHUB_ACTIONS") != "true"
        or os.environ.get("ASTRAL_RUNNER_KIND") != "github-hosted"
    ):
        raise RuntimeError("Requires a disposable hosted Windows runner")
    folder = Path("native/target/debug")
    prefix = Path(os.environ["RUNNER_TEMP"]) / "af-cost"
    prefix.mkdir()
    start = time.monotonic()

    def measure(mode, process=None, hwnd=None, title=None):
        def verify():
            if time.monotonic() - start > 210:
                raise InterruptedError("Hosted time limit")
            if process is not None and process.poll() is not None:
                raise InterruptedError("Observer stopped")
            if title is not None and window_title(
                process, hwnd, minimized=mode == "minimized"
            ) != title:
                raise InterruptedError("Mode or render state changed during comparison")
            if mode == "closed" and win32gui.IsWindow(hwnd):
                raise InterruptedError("Window still open")

        time.sleep(1)
        verify()
        row = observe_cost(mode, 6, verify, process)
        print("Hosted window", json.dumps(row, allow_nan=False), flush=True)

    for _ in range(3):
        measure("baseline")
    # Both modes ingest real samples into bounded in-memory Echo. Ordinary
    # builds retain their full disk checks. Never write history as a fallback.
    env = environment()
    env["AF_SMOKE_MEMORY"] = "1"
    sampler = enrolled_process([folder / "hosted_collector.exe"], env)
    try:
        for _ in range(3):
            measure("collector", sampler)
        assert sampler.wait(timeout=12) == 0
    finally:
        if sampler.poll() is None:
            sampler.kill()
            sampler.wait()
        close_job(sampler)

    env["AF_COST_OUTPUT"] = "1"
    env["WEBVIEW2_USER_DATA_FOLDER"] = str(prefix / "webview")
    p = enrolled_process([folder / "astral-forge.exe"], env)

    def stage(label, exact=False):
        wanted = "AF test " + label
        deadline = time.perf_counter() + 30
        while time.perf_counter() < deadline:
            assert p.poll() is None
            hits = []

            def visit(hwnd, _):
                if win32process.GetWindowThreadProcessId(hwnd)[1] == p.pid:
                    t = win32gui.GetWindowText(hwnd)
                    if t.startswith("AF test "):
                        hits.append((hwnd, t))

            win32gui.EnumWindows(visit, None)
            for hwnd, title in hits:
                if title.startswith("AF test failed"):
                    raise RuntimeError(title)
                if title == wanted or (not exact and title.startswith(wanted + " ")):
                    return hwnd, title
            time.sleep(0.05)
        raise RuntimeError("Unconfirmed cost window " + label)

    try:
        _, policy = stage("policy")
        spatial = policy.split()[-1]
        print("Hosted render policy", policy.split()[-2:], flush=True)
        assert spatial == "spatial", "No animated comparison available"
        modes = (spatial, "flat", "minimized")
        arm = 0
        for shift in range(3):
            for mode in modes[shift:] + modes[:shift]:
                arm += 1
                main, title = stage(f"{arm} {mode}", exact=True)
                if mode == "minimized":
                    title, elapsed = suspend(p, main, arm)
                    print("Hosted suspension acknowledged", arm, round(elapsed, 3), flush=True)
                measure(mode, p, main, title)
                if mode == "minimized":
                    win32gui.ShowWindow(main, win32con.SW_RESTORE)
                else:
                    _, receipt = stage("timing " + str(arm))
                    print("Hosted callback Hz and p95 ms", mode, receipt.split()[-2:], flush=True)
        main, receipt = stage("counts")
        saved, dropped, faults = map(int, receipt.split()[-3:])
        print("Hosted desktop saved dropped faults", saved, dropped, faults, flush=True)
        assert faults == dropped == 0 and saved > 0
        win32gui.PostMessage(main, win32con.WM_CLOSE, 0, 0)
        time.sleep(3)
        for _ in range(3):
            measure("closed", p, main)
    finally:
        finish(p)


if __name__ == "__main__":
    with qualification_lease():
        run()
