"""Bounded estimates for the public Windows CI binary. Never use on the AERO."""

import json
import os
from pathlib import Path
import time

from native_check import (
    environment,
    finish,
    observe_cost,
    psutil,
    win32con,
    win32gui,
    win32process,
)
from machine_lease import qualification_lease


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

    def measure(mode, process=None, hwnd=None):
        def verify():
            if time.monotonic() - start > 210:
                raise InterruptedError("Hosted time limit")
            if process is not None and process.poll() is not None:
                raise InterruptedError("Observer stopped")
            if mode == "minimized" and not win32gui.IsIconic(hwnd):
                raise InterruptedError("Window restored")
            if mode == "closed" and win32gui.IsWindow(hwnd):
                raise InterruptedError("Window still open")
            if mode in ("flat", "spatial") and (
                not win32gui.IsWindowVisible(hwnd)
                or win32gui.IsIconic(hwnd)
                or not win32gui.GetWindowText(hwnd).endswith(" " + mode)
            ):
                raise InterruptedError("View changed during sample")

        time.sleep(1)
        verify()
        row = observe_cost(mode, 6, verify, process)
        print("Hosted window", json.dumps(row, allow_nan=False), flush=True)

    for _ in range(3):
        measure("baseline")
    sampler = psutil.Popen(
        [folder / "examples/hosted_collector.exe"], env=environment()
    )
    try:
        for _ in range(3):
            measure("collector", sampler)
        assert sampler.wait(timeout=12) == 0
    finally:
        if sampler.poll() is None:
            sampler.kill()
            sampler.wait()

    env = environment()
    env["WEBVIEW2_USER_DATA_FOLDER"] = str(prefix)
    p = psutil.Popen([folder / "astral-forge.exe", "--cost-ui"], env=env)

    def stage(label):
        def find(hwnd, found):
            if win32process.GetWindowThreadProcessId(hwnd)[1] == p.pid:
                title = win32gui.GetWindowText(hwnd)
                if title.startswith("AF test cost "):
                    found.append((hwnd, title.removeprefix("AF test cost ")))

        last = ""
        for _ in range(300):
            assert p.poll() is None
            hits = []
            win32gui.EnumWindows(find, hits)
            for hwnd, last in hits:
                if last.startswith("failed"):
                    raise RuntimeError(last)
                if last == label or last.startswith(label + " "):
                    return hwnd, last[len(label) :].split()
            time.sleep(0.1)
        raise RuntimeError(f"Missing {label}, last stage {last}")

    try:
        views = ("spatial", "flat", "minimized")
        index = 0
        for shift in range(3):
            for mode in views[shift:] + views[:shift]:
                main, _ = stage(f"{index} {mode}")
                if mode == "minimized":
                    win32gui.ShowWindow(main, win32con.SW_MINIMIZE)
                    measure(mode, p, main)
                    win32gui.ShowWindow(main, win32con.SW_RESTORE)
                else:
                    measure(mode, p, main)
                    _, fields = stage(f"frames {index}")
                    hz, p95 = map(float, fields)
                    print("Hosted callbacks", mode, hz, p95, flush=True)
                index += 1
        main, fields = stage("done")
        saved, dropped, faults, emulated = map(int, fields)
        print(
            "Hosted desktop",
            saved,
            dropped,
            faults,
            "emulated motion preference",
            emulated,
            flush=True,
        )
        assert faults == 0
        win32gui.PostMessage(main, win32con.WM_CLOSE, 0, 0)
        time.sleep(3)
        for _ in range(3):
            measure("closed", p, main)
    finally:
        finish(p)


if __name__ == "__main__":
    with qualification_lease():
        run()
