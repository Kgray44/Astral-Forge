"""Disposable Windows runner only. Echo's caller-available byte check."""

import ctypes
import os
import re
import sqlite3
import time
from pathlib import Path

MIB = 1 << 20
ECHO = (30 * 1024 + 392) * MIB
# Additional allowance for two WebView launches sharing a test profile.
ALLOWANCE = 512 * MIB


def capacity():
    if not (os.name == "nt" and os.getenv("GITHUB_ACTIONS") == "true"
            and os.getenv("ASTRAL_RUNNER_KIND") == "github-hosted"):
        raise RuntimeError("requires disposable hosted Windows")
    parent = Path(os.environ["LOCALAPPDATA"])
    if not parent.is_absolute() or not parent.is_dir():
        raise RuntimeError("app data missing")
    ok = True
    for label, root in [("C", "C:\\"), ("D", "D:\\"), ("app", str(parent))]:
        n = ctypes.c_ulonglong()
        if not ctypes.windll.kernel32.GetDiskFreeSpaceExW(root, ctypes.byref(n), None, None):
            print(label, "unavailable", flush=True)
            ok = False
        else:
            print(label, "available", n.value, "Echo margin", n.value - ECHO,
                  "remaining after allowance", n.value - ECHO - ALLOWANCE, flush=True)
            ok &= n.value > ECHO + ALLOWANCE
    return ok


def require(ok, reason):
    if not ok:
        raise RuntimeError(reason)


def closed(db):
    require(db.is_file() and not db.is_symlink() and 0 < db.stat().st_size <= 128 * MIB,
            "missing or invalid Echo file")
    require(all(not os.path.lexists(str(db) + suffix)
                for suffix in ("-wal", "-shm", "-journal")), "unclosed Echo sidecar")
    conn = sqlite3.connect(db.as_uri() + "?mode=ro&immutable=1", uri=True)
    try:
        require(conn.execute("PRAGMA integrity_check").fetchall() == [("ok",)]
                and conn.execute("PRAGMA application_id").fetchone() == (1162037327,),
                "Echo integrity check failed")
    finally:
        conn.close()


def launch(arm, db, env):
    import psutil
    import win32con
    import win32gui
    import win32process
    from native_check import close_job, enrolled_process, qualification_lease, tray

    with qualification_lease():
        require(capacity(), "lost disk capacity")
        p = enrolled_process([Path("native/target/debug/astral-forge.exe")], env)
        failures = []
        try:
            identity = (p.pid, p.create_time())
            deadline = time.monotonic() + 45
            digest = None
            owned = None
            while time.monotonic() < deadline:
                require(p.poll() is None, "unexpected desktop exit")
                results = []

                def inspect(hwnd, results):
                    if (win32process.GetWindowThreadProcessId(hwnd)[1] == p.pid
                            and win32gui.IsWindowVisible(hwnd)):
                        title = win32gui.GetWindowText(hwnd)
                        if title.startswith("AF test "):
                            results.append((hwnd, title))

                win32gui.EnumWindows(inspect, results)
                require(len(results) <= 1, "ambiguous dashboard")
                if results:
                    owned, title = results[0]
                    require(not title.startswith("AF test failed"), "dashboard failure")
                    match = re.fullmatch("AF test " + arm + r" ([A-Za-z0-9+/]{43}=)", title)
                    if match:
                        digest = match[1]
                        break
                time.sleep(0.1)
            require(digest, "missing dashboard result")
            print(arm, "Dashboard assertion complete", flush=True)
            time.sleep(2)
            require(win32process.GetWindowThreadProcessId(owned)[1] == p.pid
                    and win32gui.GetWindowText(owned) == title,
                    "lost main window")
            win32gui.PostMessage(owned, win32con.WM_CLOSE, 0, 0)
            for _ in range(80):
                try:
                    if not win32gui.IsWindow(owned) and not any(
                        child.name().lower() == "msedgewebview2.exe"
                        for child in p.children(recursive=True)
                    ):
                        break
                except psutil.NoSuchProcess:
                    require(p.poll() is None, "unexpected shutdown during drain")
                time.sleep(0.1)
            else:
                raise RuntimeError("window did not drain to tray")
            time.sleep(1)
        except BaseException as exc:
            failures.append(exc)
        finally:
            try:
                require(p.poll() is None, "premature shutdown")
                try:
                    tray(p, "Exit Astral Forge")
                except RuntimeError as error:
                    # No command was dispatched if the owned popup failed to
                    # open. On this disposable machine allow one more lookup.
                    if str(error) != "Missing native window #32768" or p.poll() is not None:
                        raise
                    time.sleep(1)
                    tray(p, "Exit Astral Forge")
                require(p.wait(timeout=8) == 0, "shutdown failure")
            except BaseException as exc:
                failures.append(exc)
            finally:
                try:
                    close_job(p)
                except BaseException as exc:
                    failures.append(exc)
        if failures:
            raise BaseExceptionGroup("cold restart failed", failures)
    require(capacity(), "lost postflight capacity")
    closed(db)
    print(arm, "process exited, job empty and closed Echo integrity verified", flush=True)
    return identity, digest


def run():
    if not capacity():
        print("::notice::HELD before disk proof, no restart result")
        return
    parent = Path(os.environ["LOCALAPPDATA"]) / "com.astralforge.observatory"
    db = parent / "sentinel.echo.sqlite"
    require(not any(parent.glob("sentinel*")), "existing history")
    profile = Path(os.environ["RUNNER_TEMP"]) / "af-disk-webview"
    require(not os.path.lexists(profile), "existing browser profile")
    from native_check import environment
    env = environment()
    require(not any(k in env for k in (
        "AF_SMOKE_MEMORY", "AF_DIRECTORY_OUTPUT", "AF_COST_OUTPUT", "ASTRAL_MIB", "ASTRAL_DAYS",
    )), "conflicting test configuration")
    env.update(AF_HOSTED_RESTART="1", WEBVIEW2_USER_DATA_FOLDER=str(profile))
    first, ref = launch("first", db, env)
    second, observed = launch("second", db, env)
    require(first[0] != second[0] and first[1] < second[1] and ref == observed,
            "process identity or point mismatch")
    print("Hosted cold restart matched the rendered Dashboard point and checked both closed files")


if __name__ == "__main__":
    run()
