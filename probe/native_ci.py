"""Hosted Windows user-path check. Only the smoke binary reports DOM stages in its title."""

import os
from pathlib import Path
import time
from native_check import finish, tray, environment, psutil
import win32gui
import win32process
import win32con
import subprocess


def smoke():
    assert os.environ.get("GITHUB_ACTIONS") == "true"
    exe = Path("native/target/debug/astral-forge.exe")
    env = environment()
    env["WEBVIEW2_USER_DATA_FOLDER"] = str(
        Path(os.environ["RUNNER_TEMP"]) / "af-webview"
    )
    p = psutil.Popen([exe], env=env, stderr=subprocess.PIPE)

    def stage(label):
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
                    print(title, flush=True)
                    last = title
                assert "failed" not in title
                if title == "AF test " + label:
                    return hwnd
            time.sleep(0.1)
        raise RuntimeError("Missing stage " + label)

    def hide_show():
        hwnd = stage("hide")
        win32gui.ShowWindow(hwnd, win32con.SW_HIDE)
        time.sleep(3)
        assert not win32gui.IsWindowVisible(hwnd)
        win32gui.ShowWindow(hwnd, win32con.SW_SHOW)

    try:
        hide_show()
        hwnd = stage("minimize")
        win32gui.ShowWindow(hwnd, win32con.SW_MINIMIZE)
        time.sleep(4)
        assert win32gui.IsIconic(hwnd)
        win32gui.ShowWindow(hwnd, win32con.SW_RESTORE)
        stage("pause")
        tray(p, "Pause Sentinel")
        stage("resume")
        tray(p, "Resume Sentinel")
        stage("done")
        win32gui.PostMessage(hwnd, win32con.WM_CLOSE, 0, 0)
        time.sleep(2)
        assert not win32gui.IsWindow(hwnd) and p.poll() is None
        subprocess.run([exe], timeout=10, check=True, env=env)
        hide_show()
        stage("minimize")
    finally:
        finish(p)


if __name__ == "__main__":
    smoke()
