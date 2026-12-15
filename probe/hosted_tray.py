"""Hosted Windows only. Compare tray sampling with Pause in the same closed UI."""

import json
import os
from pathlib import Path
import re
import statistics
import sys
import time
import win32job

from machine_lease import qualification_lease
from native_check import (
    enrolled_process, environment, finish, psutil, tray, win32con, win32gui,
    win32process,
)

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from qualification.cost_windows import clock_us, require, snapshot, summarize


def checkpoint(process, mode):
    """Read a fresh Standard snapshot via the hosted title, outside measurement."""
    tray(process, "Open observatory")
    until = time.monotonic() + 12
    while time.monotonic() < until:
        require(process.poll() is None, "desktop closed")
        hits = []

        def visit(hwnd, _):
            if win32process.GetWindowThreadProcessId(hwnd)[1] == process.pid:
                title = win32gui.GetWindowText(hwnd)
                require(not title.startswith("AF test failed"), "snapshot refused")
                match = re.fullmatch(r"AF test tick ([01]) (\d+) (\d+) (\d+) (\d+)", title)
                if match:
                    hits.append((hwnd, tuple(map(int, match.groups()))))

        win32gui.EnumWindows(visit, None)
        if hits:
            (hwnd, (paused, *counters)), = hits
            require(paused == (mode == "paused"), "wrong sampling state")
            kind = win32gui.GetClassName(hwnd)
            require(bool(kind), "missing WebView class")
            win32gui.PostMessage(hwnd, win32con.WM_CLOSE, 0, 0)
            while time.monotonic() < until:
                if not has_window(process, kind) and not has_webview(process):
                    return kind, counters
                time.sleep(0.1)
            break
        time.sleep(0.05)
    raise InterruptedError("missing checkpoint or WebView teardown")


def has_window(process, kind):
    matching = []

    def check(hwnd, _):
        if (win32process.GetWindowThreadProcessId(hwnd)[1] == process.pid
                and win32gui.GetClassName(hwnd) == kind):
            matching.append(hwnd)

    win32gui.EnumWindows(check, None)
    return bool(matching)


def members(process):
    info = win32job.QueryInformationJobObject(
        process.controller_job, win32job.JobObjectBasicAccountingInformation
    )
    return info["ActiveProcesses"], info["TotalProcesses"]


def has_webview(process):
    return any(p.name().lower() == "msedgewebview2.exe"
               for p in process.children(recursive=True))


def measure(process, mode, kind, deadline):
    # This is a disposable-host comparison. Pause is attested at endpoints
    # only. Do not construct an AERO admission or paired-session receipt.
    rows, warm = [], []
    begin = previous = None
    membership = members(process)

    def check(count):
        require(time.monotonic() < deadline and process.poll() is None, "lost desktop")
        require(not has_window(process, kind) and not has_webview(process), "UI returned")
        require(members(process) == membership and count == membership[0],
                "job membership changed")

    for _ in range(160):
        check(membership[0])
        tree = snapshot(process)
        check(len(tree))
        now = clock_us()
        if previous is None:
            ready = now
        else:
            require(tree.keys() == previous.keys(), "membership changed")
            for key, (cpu, _, _, writes) in tree.items():
                require(cpu >= previous[key][0] and writes >= previous[key][3],
                        "counter reset")
        previous = tree
        if now - ready < 10_000_000:
            warm.append(now)
        else:
            if begin is None:
                begin = tree
            rows.append([
                now, sum(v[0] - begin[k][0] for k, v in tree.items()),
                sum(v[1] for v in tree.values()), sum(v[2] for v in tree.values()),
                sum(v[3] - begin[k][3] for k, v in tree.items()),
            ])
            if now - rows[0][0] >= 20_000_000:
                return summarize(dict(mode=mode, logical_cpus=psutil.cpu_count(),
                                      warmup=warm, ready_us=ready, points=rows))
        time.sleep(0.25)
    raise InterruptedError("measurement timeout")


def compare(process):
    deadline = time.monotonic() + 340
    rows = []
    current = "tray"
    last = None
    # Let initial discovery and the first Echo flush finish outside all arms.
    time.sleep(8)
    for mode in ("tray", "paused", "paused", "tray", "tray", "paused"):
        if current != mode:
            tray(process, "Pause Sentinel" if mode == "paused" else "Resume Sentinel")
            time.sleep(3)
        kind, before = checkpoint(process, mode)
        if last:
            if mode == current == "paused":
                require(before == last, "pause changed between arms")
            elif current == "paused":
                require(before[0] > last[0] and before[2] > last[2]
                        and before[3] >= last[3], "stale resume")
            else:
                require(before[0] == last[0] and all(x >= y for x, y in zip(before, last)),
                        "epoch changed or counter reset")
        stats = measure(process, mode, kind, deadline)
        _, after = checkpoint(process, mode)
        if mode == "paused":
            require(after == before, "counters advanced while paused")
        else:
            require(after[0] == before[0] and after[1] - before[1] >= 10
                    and after[2] - before[2] >= 20_000 and after[3] > before[3],
                    "insufficient progress")
        rows.append(dict(mode=mode, **stats))
        current, last = mode, after
    require(time.monotonic() < deadline, "comparison timeout")
    return rows


def run():
    require(os.environ.get("GITHUB_ACTIONS") == "true" and
            os.environ.get("ASTRAL_RUNNER_KIND") == "github-hosted",
            "requires a disposable GitHub-hosted runner")
    prefix = Path(os.environ["RUNNER_TEMP"]) / "af-tray-pairs"
    prefix.mkdir()
    env = environment()
    env.update(AF_SMOKE_MEMORY="1", AF_COST_OUTPUT="1",
               WEBVIEW2_USER_DATA_FOLDER=str(prefix / "webview"))
    exe = Path("native/target/debug/astral-forge.exe")
    with qualification_lease():
        process = enrolled_process([exe, "--background"], env)
        try:
            rows = compare(process)
            require(process.poll() is None, "premature exit")
        finally:
            finish(process)
        require(process.returncode == 0, "unclean exit")
    # Publish only aggregate resource charges after a clean exit.
    for index, row in enumerate(rows):
        print("Tray comparison", index + 1, json.dumps(row, allow_nan=False))
    for key in ("cpu_percent", "rss_bytes", "handles", "write_bytes"):
        differences = [
            (a[key] - b[key]) * (1 if a["mode"] == "tray" else -1)
            for a, b in zip(rows[::2], rows[1::2])
        ]
        print("Collecting minus paused", key, "mean", statistics.mean(differences),
              "SD", statistics.stdev(differences))


if __name__ == "__main__":
    run()
