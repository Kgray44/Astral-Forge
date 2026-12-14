"""Bounded estimates for the public Windows CI binary. Never use on the AERO."""

import json
import os
from pathlib import Path
import time

from native_check import (
    button,
    connect,
    environment,
    enrolled_process,
    finish,
    launch,
    observe_cost,
    psutil,
    sync_playwright,
    window,
    win32con,
    win32gui,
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

    def measure(mode, process=None, page=None, hwnd=None):
        def verify():
            if time.monotonic() - start > 210:
                raise InterruptedError("Hosted time limit")
            if process is not None and process.poll() is not None:
                raise InterruptedError("Observer stopped")
            if mode == "minimized" and not win32gui.IsIconic(hwnd):
                raise InterruptedError("Window restored")
            if mode == "closed" and win32gui.IsWindow(hwnd):
                raise InterruptedError("Window still open")

        time.sleep(1)
        verify()
        row = observe_cost(mode, 6, verify, process, page)
        print("Hosted window", json.dumps(row, allow_nan=False), flush=True)

    for _ in range(3):
        measure("baseline")
    sampler = enrolled_process([folder / "hosted_collector.exe"], environment())
    try:
        for _ in range(3):
            measure("collector", sampler)
        assert sampler.wait(timeout=12) == 0
    finally:
        if sampler.poll() is None:
            sampler.kill()
            sampler.wait()
        sampler.controller_job.Close()

    with sync_playwright() as play:
        p, port = launch(folder, prefix)
        try:
            page = connect(play, port)
            page.evaluate(
                """() => document.querySelector('[aria-label="Skip First Ignition"]')?.click()"""
            )
            page.wait_for_selector(".status .on", timeout=25000)
            main = window(p, "main")
            page.wait_for_timeout(4000)
            # Each presentation takes first, middle and last position once.
            views = ("spatial", "flat", "minimized")
            for shift in range(3):
                for mode in views[shift:] + views[:shift]:
                    if win32gui.IsIconic(main):
                        win32gui.ShowWindow(main, win32con.SW_RESTORE)
                    page.wait_for_selector('.native[data-visible="true"] .status .on')
                    button(page, "Flat" if mode == "flat" else "Spatial").click()
                    if mode == "minimized":
                        win32gui.ShowWindow(main, win32con.SW_MINIMIZE)
                        measure(mode, p, hwnd=main)
                    else:
                        measure(mode, p, page)
            if win32gui.IsIconic(main):
                win32gui.ShowWindow(main, win32con.SW_RESTORE)
            counts = page.evaluate("""async () => {
                const {saved,dropped,faults} = await window.__TAURI_INTERNALS__.invoke("snapshot");
                return {saved,dropped,faults}
            }""")
            print("Hosted desktop counters", counts, flush=True)
            assert counts["faults"] == 0
            win32gui.PostMessage(main, win32con.WM_CLOSE, 0, 0)
            time.sleep(3)
            for _ in range(3):
                measure("closed", p, hwnd=main)
        finally:
            finish(p)


if __name__ == "__main__":
    with qualification_lease():
        run()
