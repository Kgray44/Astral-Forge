"""Disk-backed Core on a disposable Windows worker. No laptop admission or power claim."""

import ctypes
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import statistics
import sys
import time

from hosted_restart import capacity

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from qualification.cost_windows import clock_us, observe, require, summarize

ORDER = ("idle", "collector", "collector", "idle", "idle", "collector")


def system_ticks():
    # Windows kernel time includes idle. Keep integer FILETIME counts until subtraction.
    idle, kernel, user = (ctypes.c_ulonglong() for _ in range(3))
    if not ctypes.windll.kernel32.GetSystemTimes(
        ctypes.byref(idle), ctypes.byref(kernel), ctypes.byref(user)
    ):
        raise ctypes.WinError()
    return idle.value, kernel.value, user.value


def cycle_count(handle):
    value = ctypes.c_ulonglong()
    if not ctypes.windll.kernel32.QueryProcessCycleTime(
        ctypes.c_void_p(int(handle)), ctypes.byref(value)
    ):
        raise ctypes.WinError()
    return value.value


def cycle_delta(readings):
    require(len(readings) >= 41 and all(type(c) is int and 0 <= c < 2**64 for c in readings)
            and all(a <= b for a, b in zip(readings, readings[1:])), "bad process cycles")
    require(readings[-1] > readings[0], "no process cycles resolved")
    return readings[-1] - readings[0]


def system_busy(start, end):
    idle, kernel, user = (b - a for a, b in zip(start, end, strict=True))
    total = kernel + user
    require(0 <= idle <= kernel and user >= 0 and total > 0, "invalid system counters")
    return 100 * (total - idle) / total


def idle_window(check, clock, sleep=time.sleep):
    ready = begin = previous = None
    for _ in range(160):
        check()
        now = clock()
        if ready is None:
            ready = now
        else:
            require(0 < now - previous <= 500_000, "idle sampling gap")
        previous = now
        if now - ready >= 10_000_000:
            if begin is None:
                begin = now
            if now - begin >= 20_000_000:
                check()
                require(0 <= clock() - now <= 500_000, "late idle check")
                return begin, now
        sleep(0.25)
    raise InterruptedError("idle timeout")


def read_close(data, pid, ready):
    match = re.fullmatch(
        rb"ready (\d+) (\d+)\r?\nclosed (\d+) (\d+) (\d+) (\d+)\r?\n", data
    )
    require(match is not None, "missing closed receipt")
    a, b, c, d, saved, size = map(int, match.groups())
    require((a, b) == (c, d) == (pid, ready) and saved >= 16 and 0 < size <= 128 << 20,
            "unmatched storage receipt")
    return dict(saved=saved, database_bytes=size)


def checked_pair_deltas(rows):
    require(tuple(row["mode"] for row in rows) == ORDER, "incomplete or reordered pairs")
    pairs = [(rows[1], rows[0]), (rows[2], rows[3]), (rows[5], rows[4])]
    for key in ("cpu_percent", "rss_bytes", "handles", "write_bytes", "system_busy_percent", "process_cycles"):
        values = [active[key] - idle[key] for active, idle in pairs]
        yield key, dict(deltas=values, mean=statistics.mean(values), sd=statistics.stdev(values))


def is_companion(name):
    image = (name or "").casefold()
    return image.startswith(("astral-", "sentinel-", "hardware-", "gpu-")) or image in {
        "hosted_collector.exe", "echo-report.exe", "xrt-report.exe", "lab.exe", "fault_leaf.exe",
    }


def check_processes(expected):
    import win32ts

    observed = {pid for _, pid, name, _ in win32ts.WTSEnumerateProcesses(None, 1, 0)
                if is_companion(name)}
    require(observed == expected, "unexpected collector or desktop")


def measure(arm, cpus, deadline, process=None):
    times = {}
    cycles = {}

    def clock():
        count = cycle_count(handle) if process is not None else 0
        ticks = system_ticks()
        now = clock_us()
        times[now] = ticks
        cycles[now] = count
        return now

    def verify():
        require(time.monotonic() < deadline, "arm deadline")
        check_processes(set() if process is None else {process.pid})
        return True

    if process is None:
        start, end = idle_window(verify, clock)
        result = dict(cpu_percent=0, rss_bytes=0, handles=0, write_bytes=0, process_cycles=0)
    else:
        import win32api
        import win32gui
        import win32process
        from hosted_tray import members

        def state():
            require(process.poll() is None and members(process) == (1, 1),
                    "collector exited or had a child")

            def window(hwnd, _):
                if win32process.GetWindowThreadProcessId(hwnd)[1] == process.pid:
                    require(not win32gui.IsWindowVisible(hwnd), "collector UI")

            win32gui.EnumWindows(window, None)
            return arm, "collector", "none", None, False

        handle = win32api.OpenProcess(0x1000, False, process.pid)  # query limited information
        try:
            obs = observe(arm, "collector", process, cpus, verify, state, clock=clock)
        finally:
            handle.Close()
        result = summarize(obs)
        result["process_cycles"] = cycle_delta([cycles[p[0]] for p in obs["points"]])
        start, end = obs["points"][0][0], obs["points"][-1][0]
    require(20_000_000 <= end - start < 20_500_000, "duration")
    return dict(result, wall_us=end - start, system_busy_percent=system_busy(times[start], times[end]))


def collector(arm, cpus, exe, work):
    from native_check import close_job, enrolled_process, environment
    from hosted_tray import members

    env = environment()
    env.update(TEMP=str(work), TMP=str(work))
    tick = ctypes.windll.kernel32.GetTickCount64
    tick.restype = ctypes.c_ulonglong
    check_processes(set())
    log = work / "report"
    start = time.monotonic()
    with log.open("xb") as out:
        p = enrolled_process([exe, "collector-window"], env, stdout=out)
        try:
            while True:
                require(time.monotonic() - start < 13 and p.poll() is None, "not ready")
                data = log.read_bytes()
                if data.endswith(b"\n"):
                    break
                time.sleep(0.05)
            pid, ready = map(int, re.fullmatch(rb"ready (\d+) (\d+)\r?\n", data).groups())
            require(pid == p.pid and 0 <= tick() - ready < 500, "stale handshake")
            result = measure(arm, cpus, start + 46, p)
            require(30_000 <= tick() - ready <= 32_000, "outside covered window")
            require(p.wait(timeout=17) == 0 and members(p) == (0, 1), "collector failure")
        finally:
            try:
                if p.poll() is None:
                    p.kill()
                p.wait(timeout=6)
            finally:
                close_job(p)
                p.stderr.close()
    check_processes(set())
    require(list(work.iterdir()) == [log], "collector scratch still present")
    return dict(result, **read_close(log.read_bytes(), pid, ready))


def run():
    # capacity() enforces Windows, github-hosted and both reserve checks.
    if not capacity():
        print("::notice::HELD before collector comparison, no result")
        return
    from native_check import psutil, qualification_lease

    cpus = psutil.cpu_count()
    require(1 <= cpus <= 64, "GetSystemTimes requires a single processor group")
    folder = Path(os.environ["RUNNER_TEMP"]) / "af-collector-window"
    require(folder.drive.upper() in {"C:", "D:"}, "unexpected temp volume")
    folder.mkdir()
    build = Path("native/target/debug/sentinel-check.exe")
    exe = folder / build.name
    digest = hashlib.sha256(build.read_bytes()).hexdigest()
    shutil.copyfile(build, exe)
    rows = []
    for index in range(0, len(ORDER), 2):
        start = time.monotonic()
        with qualification_lease():
            for i in (index, index + 1):
                require(capacity() and cpus == psutil.cpu_count(), "capacity or CPU count")
                require(hashlib.sha256(exe.read_bytes()).hexdigest() == digest, "image drift")
                arm, mode = str(i + 1), ORDER[i]
                print("Begin hosted window", arm, mode, flush=True)
                if mode == "idle":
                    result = measure(arm, cpus, time.monotonic() + 36)
                else:
                    work = folder / arm
                    work.mkdir()
                    result = collector(arm, cpus, exe, work)
                require(capacity(), "lost postflight capacity")
                rows.append(dict(mode=mode, **result))
        require(time.monotonic() - start < 115, "pair deadline")
    deltas = dict(checked_pair_deltas(rows))
    print("Hosted Standard Core, disk Echo, no optional workers", cpus, digest)
    print("Zero collector CPU time means no counter advance resolved. Cycles are separate.")
    for row in rows:
        print("Hosted disk window", json.dumps(row, allow_nan=False))
    print("Hosted collector minus absent", json.dumps(deltas, allow_nan=False))


if __name__ == "__main__":
    run()
