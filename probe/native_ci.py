"""Hosted public WebView2 smoke. No screenshots, serials, host data or sensor values in CI logs."""

import os
from pathlib import Path
import time
from native_check import button, connect, finish, launch, tray, window, sync_playwright
import win32gui
import win32con
import subprocess


def smoke():
    assert os.environ.get("GITHUB_ACTIONS") == "true"
    folder = Path("native/target/debug")
    work = Path(os.environ["RUNNER_TEMP"]) / "af-webview"
    work.mkdir()
    with sync_playwright() as play:
        p, port = launch(folder, work)
        try:
            page = connect(play, port)
            errors = []
            page.on("pageerror", lambda _: errors.append(True))
            assert page.locator(".node").count() == 8
            assert page.evaluate("document.documentElement.scrollWidth<=innerWidth")
            button(page, "Hardware Atlas").focus()
            page.keyboard.press("Enter")
            page.wait_for_selector(".subsystems")
            button(page, "CPU").click()
            button(page, "Flat").click()
            page.wait_for_selector("[data-render=suspended]")
            assert not page.locator("canvas").count()
            button(page, "Spatial").click()
            page.emulate_media(reduced_motion="reduce")
            page.wait_for_selector("[data-render=suspended]")
            button(page, "Signals").click()
            page.get_by_label("Search metrics").fill("die")
            assert "Unsupported" in page.locator(".signal").first.inner_text()
            button(page, "History").click()
            page.wait_for_selector(".archive")
            button(page, "System Core").click()
            page.emulate_media(reduced_motion="no-preference")
            page.wait_for_selector("[data-render=spatial]")
            hwnd = window(p, "main")
            win32gui.ShowWindow(hwnd, win32con.SW_MINIMIZE)
            page.wait_for_timeout(1600)
            assert page.evaluate(
                "document.querySelector('.native').dataset.render==='suspended'"
            )
            win32gui.ShowWindow(hwnd, win32con.SW_RESTORE)
            page.wait_for_selector("[data-render=spatial]")
            tray(p, "Pause Sentinel")
            page.wait_for_selector(".status strong:text('Paused')")
            tray(p, "Resume Sentinel")
            page.wait_for_selector(".status .on")
            win32gui.PostMessage(hwnd, win32con.WM_CLOSE, 0, 0)
            time.sleep(2)
            assert not win32gui.IsWindow(hwnd) and p.poll() is None
            subprocess.run([folder / "astral-forge.exe"], timeout=8, check=True)
            window(p, "main")
            assert not errors
        finally:
            finish(p)


if __name__ == "__main__":
    smoke()
