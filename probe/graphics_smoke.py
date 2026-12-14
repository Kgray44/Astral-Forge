"""Explicit, tiny D3D9 presentation test on the admitted reference laptop."""

import argparse
from contextlib import contextmanager
import ctypes as ct
import json
import os
import queue
import shutil
from pathlib import Path
import subprocess as sp
import sys
import threading
import time

import graphics


def surface():
    """Owned worker. One small window, no activation, no input or hooks."""
    import win32gui as gui
    import win32con as w

    P = ct.c_void_p
    U = ct.c_uint32

    class Params(ct.Structure):
        _fields_ = [
            (n, U)
            for n in (
                "width",
                "height",
                "format",
                "count",
                "samples",
                "quality",
                "swap",
            )
        ] + [
            ("window", P),
            ("windowed", U),
            ("depth", U),
            ("depth_format", U),
            ("flags", U),
            ("refresh", U),
            ("interval", U),
        ]

    def method(obj, index, *args):
        # IDirect3D9 / IDirect3DDevice9 COM vtable slots from d3d9.h.
        address = ct.cast(obj, ct.POINTER(ct.POINTER(P))).contents[index]
        return ct.WINFUNCTYPE(ct.c_long, P, *args)(address)

    def check(hr):
        if hr < 0:
            raise RuntimeError("D3D9 failed")

    counter = ct.windll.kernel32.QueryPerformanceCounter

    def qpc():
        ticks = ct.c_longlong()
        if not counter(ct.byref(ticks)):
            raise RuntimeError("QPC unavailable")
        return str(ticks.value)

    if sys.stdin.buffer.read(1) != b"G":
        return
    stop = threading.Event()

    def monitor():
        sys.stdin.buffer.read(1)
        stop.set()

    threading.Thread(target=monitor, daemon=True).start()
    d3d = ct.WinDLL("d3d9", winmode=0x800)
    d3d.Direct3DCreate9.restype = P
    api = d3d.Direct3DCreate9(32)
    if not api:
        raise RuntimeError("D3D9 unavailable")
    device = P()
    hwnd = None
    try:
        hwnd = gui.CreateWindowEx(
            w.WS_EX_NOACTIVATE | w.WS_EX_TOOLWINDOW,
            "STATIC",
            "Astral Forge - Close to stop",
            w.WS_POPUP | w.WS_CAPTION | w.WS_SYSMENU,
            24,
            24,
            320,
            96,
            0,
            0,
            0,
            None,
        )
        params = Params(
            width=300, height=60, count=1, swap=1, window=hwnd, windowed=1, interval=1
        )
        check(
            method(api, 16, U, U, P, U, P, P)(
                api, 0, 1, hwnd, 32, ct.byref(params), ct.byref(device)
            )
        )
        clear = method(device, 43, U, P, U, U, ct.c_float, U)
        present = method(device, 17, P, P, P, P)
        gui.ShowWindow(hwnd, w.SW_SHOWNOACTIVATE)
        start = time.monotonic()
        calls = []
        other_status = 0
        for i in range(160):
            if (
                stop.is_set()
                or time.monotonic() - start > 6
                or gui.PumpWaitingMessages()
                or not gui.IsWindow(hwnd)
            ):
                break
            check(clear(device, 0, None, 1, 0xFF122030 + (i % 32), 1.0, 0))
            before = qpc()
            status = present(device, None, None, None, None)
            after = qpc()
            check(status)
            if status == 0:
                calls.append([before, after])
            else:
                other_status += 1
            time.sleep(max(0.005, start + (i + 1) / 30 - time.monotonic()))
        # D3D_OK is an API result. It cannot verify display or scanout.
        print(
            json.dumps(
                dict(
                    pid=os.getpid(),
                    controllerStopped=stop.is_set() and bool(gui.IsWindow(hwnd)),
                    d3d9PresentOk=len(calls),
                    qpcIntervals=calls,
                    otherStatus=other_status,
                    loopMs=round((time.monotonic() - start) * 1000, 2),
                )
            ),
            flush=True,
        )
    finally:
        if device.value:
            method(device, 2)(device)
        method(api, 2)(api)
        if hwnd and gui.IsWindow(hwnd):
            gui.DestroyWindow(hwnd)


def check_idle():
    graphics.check_sensor_owners()
    busy = {
        "rustc.exe",
        "cargo.exe",
        "msbuild.exe",
        "cl.exe",
        "link.exe",
        "ninja.exe",
        "cmake.exe",
        "cinebench.exe",
        "3dmark.exe",
    }
    if any(
        (p.info["name"] or "").lower() in busy
        for p in graphics.psutil.process_iter(["name"])
    ):
        raise InterruptedError("Other build or benchmark")


def await_admission(read, deadline):
    """Only wait on reversible preflight holds. Running checks never wait."""
    while True:
        if (graphics.CAPTURES / "STOP").exists():
            raise InterruptedError("Cancelled")
        check_idle()
        reason = read()
        if not reason:
            return
        remaining = deadline - time.monotonic()
        if (
            reason not in ("interactive", "thermal hold", "contention", "power hold")
            or remaining <= 0
        ):
            raise InterruptedError(reason)
        time.sleep(min(1.0, remaining))


def verify_production(folder, meta):
    """Require a sustained overlap on the same QPC clock, never optical proof."""
    path = folder / "surface.json"
    if graphics.digest(path, 16384) != meta["surfaceSha256"]:
        raise ValueError("Surface report mismatch")
    report = json.loads(path.read_bytes())
    calls = [(int(a), int(b)) for a, b in report["qpcIntervals"]]
    if (
        report["pid"] != meta["pid"]
        or report.get("controllerStopped") is not True
        or report["otherStatus"] != 0
        or not 2 <= len(calls) <= 160
        or report["d3d9PresentOk"] != len(calls)
        or any(a <= 0 or a > b for a, b in calls)
        or any(a <= b for (_, b), (a, _) in zip(calls, calls[1:]))
    ):
        raise ValueError("No valid D3D9 production")
    clock = "CPUStartQPC" if meta["conditions"]["v2"] else "TimeInQPC"
    display = "DisplayedTime" if meta["conditions"]["v2"] else "MsBetweenDisplayChange"
    displayed_intervals = 0
    modes = set()
    chain = None
    times = []
    with (folder / "events.jsonl").open("rb") as stream:
        stream.readline(65536)  # Catalog and task lifetime validated by replay.
        while line := stream.readline(65536):
            batch = json.loads(line)["body"]
            row = {
                s["id"]: s["value"]["Enumeration"]
                for s in batch["samples"]
                if s["quality"] == "Good" and "Enumeration" in s["value"]
            }
            chain = chain or row.get("SwapChainAddress")
            if (
                batch["gap"]
                or not chain
                or row.get("SwapChainAddress") != chain
                or row.get("ProcessID") != str(meta["pid"])
                or row.get("FrameType") != "Application"
                or row.get("PresentRuntime") != "D3D9"
                or not row.get("PresentMode")
                or not row.get(clock)
                or len(times) >= len(calls)
            ):
                raise ValueError("Unexpected surface stream")
            times.append(int(row[clock]))
            if any(
                s["id"] == display
                and s["quality"] == "Good"
                and s["value"]["Gauge"] > 0
                for s in batch["samples"]
            ):
                displayed_intervals += 1
            modes.add(row["PresentMode"])
    inside = [t for t in times if calls[0][0] <= t <= calls[-1][1]]
    if (
        displayed_intervals < 2
        or len(inside) < 2
        or any(a >= b for a, b in zip(times, times[1:]))
        or (inside[-1] - inside[0]) * 2 < meta["qpcHz"] * meta["conditions"]["seconds"]
    ):
        raise ValueError("Insufficient production overlap")
    return dict(
        d3d9PresentOk=len(calls),
        rows=len(times),
        clock=clock,
        rowsInProductionWindow=len(inside),
        positiveDisplayIntervals=displayed_intervals,
        modes=sorted(modes),
        overlapUs=(inside[-1] - inside[0]) * 1_000_000 // meta["qpcHz"],
    )


def final_check():
    check_idle()
    if (graphics.CAPTURES / "STOP").exists() or (
        graphics.ROOT / "captures" / "STOP"
    ).exists():
        raise InterruptedError("Cancelled")


def smoke(args):
    with graphics.qualification_slot(expected=args.repeat, final_check=final_check):
        results = _smoke_in_slot(args)
    for result in results:
        print(json.dumps(result))


@contextmanager
def functional_budget(args):
    """One T0 reservation across the sequence, owned only by this controller."""
    if not getattr(graphics._owner, "active", False):
        raise RuntimeError("SlotRequired")
    drive = {"C:": 0, "D:": 1}.get(graphics.ROOT.drive.upper())
    if drive is None:
        raise RuntimeError("Unknown recording volume")
    proc = sp.Popen(
        [
            str(graphics.WORKER),
            "functional-budget",
            str(args.seconds),
            str(args.repeat),
            str(drive),
        ],
        stdin=sp.PIPE,
        stdout=sp.PIPE,
        creationflags=sp.CREATE_NO_WINDOW,
    )
    replies = queue.Queue(maxsize=2)

    def receive():
        with proc.stdout:
            while True:
                data = proc.stdout.readline(16)
                if not data or replies.full():
                    return
                replies.put_nowait(data)

    reader = threading.Thread(target=receive, daemon=True)

    def refresh():
        if proc.poll() is not None:
            raise InterruptedError("T0 unavailable")
        free = [shutil.disk_usage(v + ":/").free for v in "CD"]
        try:
            proc.stdin.write((json.dumps(free) + "\n").encode("ascii"))
            proc.stdin.flush()
            if replies.get(timeout=0.25) != b"ok\n" or proc.poll() is not None:
                raise InterruptedError("T0 denied")
        except (BrokenPipeError, queue.Empty) as exc:
            raise InterruptedError("T0 unavailable") from exc

    try:
        reader.start()
        yield refresh
    finally:
        try:
            proc.stdin.close()
            proc.wait(1)
        finally:
            graphics.terminate(proc)
            if reader.ident is not None:
                reader.join(1)
        if proc.returncode or reader.is_alive():
            raise RuntimeError("T0 controller failed")


def _smoke_in_slot(args):
    graphics.reserve(192 * 1024**2)
    check_idle()
    results = []
    with functional_budget(args) as refresh, graphics.first_light_sensor() as sensor:
        time.sleep(1)
        for trial in range(args.repeat):
            # Never retry a failed trial or wait out an interruption between runs.
            deadline = time.monotonic() + (args.wait if trial == 0 else 0)
            results.append(_trial(args, sensor, deadline, refresh))
    return results


def _trial(args, sensor, deadline, refresh):
    import lab

    pulses = 0
    last_reason = object()

    def read(running):
        nonlocal last_reason
        sample = sensor.sample()
        reason = lab.watch(sample, running)
        if reason != last_reason:
            print(
                json.dumps(
                    dict(
                        guard=reason or "eligible",
                        ac=sample.get("ac"),
                        unidentifiedZoneC=sample.get("zone"),
                        gpuC=sample.get("temp"),
                        ageSeconds=sample.get("age"),
                    )
                ),
                file=sys.stderr,
                flush=True,
            )
            last_reason = reason
        return reason

    def preflight():
        await_admission(lambda: read(False), deadline)

    def admit():
        nonlocal pulses
        preflight()
        refresh()
        pulses += 1

    def check(running):
        nonlocal pulses
        check_idle()
        reason = read(running)
        if reason:
            raise InterruptedError(reason)
        refresh()
        pulses += 1

    preflight()
    # Child waits for admission after discovery. The supervisor owns its lifetime.
    child = sp.Popen(
        [sys.executable, "-B", str(Path(__file__).resolve()), "--surface"],
        stdin=sp.PIPE,
        stdout=sp.PIPE,
    )

    def cleanup():
        if child.stdout.closed:
            return
        try:
            data, _ = child.communicate(timeout=1)
        except sp.TimeoutExpired:
            graphics.terminate(child)
            child.communicate(timeout=1)
            return
        if child.returncode == 0 and data and len(data) <= 16384:
            report = json.loads(data)
            print("D3D9 successful calls", report["d3d9PresentOk"], file=sys.stderr)
            return report

    def verify(folder, meta):
        check(True)
        if (graphics.CAPTURES / "STOP").exists():
            raise InterruptedError("Cancelled")
        if "surfaceSha256" not in meta:
            raise RuntimeError("Missing surface report")
        return dict(verify_production(folder, meta), governorChecks=pulses)

    try:
        args.pid = child.pid
        args.workload = "Astral Forge D3D9 300x60 capped at 30 Hz"
        args.display = None
        args.render_adapter = None
        started = None
        next_check = 0

        def service():
            nonlocal next_check, started
            now = time.monotonic()
            if now >= next_check:
                check(started is not None)
                next_check = now + 0.4
            if started is None:
                started = now
                child.stdin.write(b"G")
                child.stdin.flush()
            if now - started > 6 or child.poll() is not None:
                raise InterruptedError("Surface deadline or exit")

        return graphics.capture_in_slot(
            args, service, cleanup, before_start=admit, verify=verify
        )
    finally:
        cleanup()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--start", action="store_true")
    mode.add_argument("--surface", action="store_true", help=argparse.SUPPRESS)
    parser.add_argument("--v2", action="store_true")
    parser.add_argument(
        "--repeat",
        type=int,
        choices=(1, 2),
        default=1,
        help="Functional recordings under one shared controller lease. Stop at the first interruption.",
    )
    parser.add_argument(
        "--seconds",
        type=int,
        choices=(2, 3, 4),
        default=4,
        help="Trace duration. Use two seconds for a functional check only.",
    )
    parser.add_argument(
        "--wait",
        type=int,
        choices=range(91),
        metavar="0..90",
        default=0,
        help="Seconds to wait for preflight eligibility before launching the trace",
    )
    opts = parser.parse_args()
    if opts.surface:
        surface()
    else:
        try:
            smoke(opts)
        except BlockingIOError:
            sys.exit("Qualification slot occupied")
        except (InterruptedError, RuntimeError, ValueError) as exc:
            sys.exit(str(exc))
