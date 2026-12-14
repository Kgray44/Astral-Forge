"""Passive, local CLI cost sampler. No synthetic load. Run with python -B on Windows."""

import ctypes as ct
import json
import os
from pathlib import Path
import subprocess
import time
import sys
import psutil

EXE = Path(__file__).resolve().parents[1] / "target/release/astral-etw.exe"
K = ct.WinDLL("kernel32", use_last_error=True)
K.OpenProcess.restype = ct.c_void_p
K.CloseHandle.argtypes = [ct.c_void_p]
K.GetProcessTimes.argtypes = [ct.c_void_p] + [ct.POINTER(ct.c_ulonglong)] * 4
K.CreateMutexW.argtypes = [ct.c_void_p, ct.c_int, ct.c_wchar_p]
K.CreateMutexW.restype = ct.c_void_p
BUILD = {
    "cargo",
    "rustc",
    "link",
    "cl",
    "ninja",
    "cmake",
    "msbuild",
    "cc1",
    "benchmark",
    "presentmon",
    "sentinel-check",
    "observe",
    "esbuild",
}


def admit(ours):
    for process in psutil.process_iter(["name", "pid"]):
        if process.pid in ours:
            continue
        name = (process.info["name"] or "").lower().removesuffix(".exe")
        if name == "astral-etw" and ours:
            try:
                if process.ppid() in ours:
                    continue
            except psutil.NoSuchProcess:
                continue
        if name in BUILD or name.startswith(("astral", "presentmon", "sentinel-")):
            raise RuntimeError("Other collector, build or benchmark")
        if (
            name in {"node", "dotnet", "python", "python3"}
            and process.pid != os.getpid()
        ):
            try:
                args = " ".join(process.cmdline()).replace("\\", "/").lower()
            except psutil.NoSuchProcess:
                continue
            if any(
                t in args
                for t in (
                    "build",
                    "benchmark",
                    "overhead",
                    "probe/lab",
                    "probe/cost",
                    "webpack",
                    "/tsc",
                    "vite",
                )
            ):
                raise RuntimeError("Concurrent work")
    if (
        not psutil.sensors_battery().power_plugged
        or psutil.virtual_memory().available < 6 << 30
    ):
        raise RuntimeError("Power or RAM")
    if min(psutil.disk_usage(d).free for d in ("C:/", "D:/")) <= 30 << 30:
        raise RuntimeError("Storage reserve")


def trial(mode):
    admit(set())
    if psutil.cpu_percent(interval=0.4) > 35:
        raise RuntimeError("Busy CPU")
    args = ["--idle"] if mode == "idle" else ["capture", mode, "1200"]
    started = time.monotonic()
    proc = psutil.Popen(
        [str(EXE), *args],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        creationflags=subprocess.CREATE_NO_WINDOW,
    )
    handles = {}
    rss = count = 0
    try:
        while proc.poll() is None:
            if time.monotonic() - started >= 5:
                raise RuntimeError("Deadline")
            try:
                current = [
                    proc,
                    *(p for p in proc.children() if p.name().lower() == EXE.name),
                ]
            except psutil.NoSuchProcess:
                continue
            private = total = 0
            for p in current:
                try:
                    if p.pid not in handles:
                        h = K.OpenProcess(0x1000, 0, p.pid)
                        if not h:
                            raise RuntimeError("Process handle unavailable")
                        handles[p.pid] = h
                    private += p.memory_info().rss
                    total += p.num_handles()
                except psutil.NoSuchProcess:
                    pass
            rss, count = max(rss, private), max(count, total)
            if rss > 128 << 20:
                raise RuntimeError("RSS")
            admit({proc.pid, *handles})
            time.sleep(0.12)
        wall = time.monotonic() - started
        out, _ = proc.communicate(timeout=1)
        if proc.returncode or len(handles) != (1 if mode == "idle" else 2):
            raise RuntimeError(
                f"Incomplete {mode} trial, exit {proc.returncode}, {len(handles)} CLI processes"
            )
        admit(set())
        cpu = 0
        for handle in handles.values():
            values = [ct.c_ulonglong() for _ in range(4)]
            if not K.GetProcessTimes(handle, *(ct.byref(n) for n in values)):
                raise RuntimeError("CPU read failed")
            cpu += (values[2].value + values[3].value) / 10000
        summary = json.loads(out)["summary"] if out else None
        if summary and (any(summary["loss"].values()) or summary["limit_reached"]):
            raise RuntimeError("Partial capture")
        print(
            json.dumps(
                dict(
                    mode=mode,
                    wall_ms=round(wall * 1000, 1),
                    cpu_ms=cpu,
                    sampled_rss=rss,
                    sampled_handles=count,
                    output_bytes=len(out),
                    active_us=summary and summary["active_us"],
                    events=summary and summary["retained"],
                )
            ),
            flush=True,
        )
    finally:
        for h in handles.values():
            K.CloseHandle(h)
        if proc.poll() is None:
            proc.kill()  # only this trial's child, its own lease handles cleanup
            proc.wait(timeout=2)


if __name__ == "__main__":
    guard = Path(os.environ["LOCALAPPDATA"]) / "AeroStorageWatch/ReserveGuard.ps1"
    subprocess.run(
        [
            "powershell.exe",
            "-NoProfile",
            "-File",
            str(guard),
            "-EstimatedCBytes",
            "16777216",
            "-EstimatedDBytes",
            "0",
        ],
        check=True,
    )
    lock = K.CreateMutexW(None, False, r"Local\AstralForge.Telemetry.Qualification")
    if not lock or ct.get_last_error() == 183:
        raise RuntimeError("Measurement lease unavailable")
    try:
        all_done_by = time.monotonic() + 160
        for group in (
            ("idle", "memoryinfo", "memory"),
            ("memory", "idle", "memoryinfo"),
            ("memoryinfo", "memory", "idle"),
        ):
            for profile in group:
                until = min(all_done_by, time.monotonic() + 70)
                while True:
                    try:
                        if time.monotonic() >= all_done_by:
                            raise RuntimeError("Session cap")
                        trial(profile)
                        break
                    except RuntimeError as err:
                        if (
                            str(err)
                            not in {
                                "Busy CPU",
                                "Concurrent work",
                                "Other collector, build or benchmark",
                            }
                            or time.monotonic() >= until
                        ):
                            raise
                        print("Excluded or deferred due to contention", file=sys.stderr)
                        time.sleep(3)
    finally:
        K.CloseHandle(lock)
