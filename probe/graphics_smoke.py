"""Explicit, tiny D3D9 presentation test on the admitted reference laptop."""

import argparse
import ctypes as ct
import json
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
            "Astral Forge presentation check",
            w.WS_POPUP | w.WS_CAPTION,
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
        for i in range(160):
            if (
                stop.is_set()
                or time.monotonic() - start > 6
                or gui.PumpWaitingMessages()
                or not gui.IsWindow(hwnd)
            ):
                break
            check(clear(device, 0, None, 1, 0xFF122030 + (i % 32), 1.0, 0))
            check(present(device, None, None, None, None))
            time.sleep(max(0.005, start + (i + 1) / 30 - time.monotonic()))
    finally:
        if device.value:
            method(device, 2)(device)
        method(api, 2)(api)
        if hwnd and gui.IsWindow(hwnd):
            gui.DestroyWindow(hwnd)


def check_idle():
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


def smoke(args):
    import lab

    graphics.reserve(192 * 1024**2)
    check_idle()
    sensor = lab.Sentinel()
    time.sleep(1)

    def check(running):
        check_idle()
        reason = lab.watch(sensor.sample(), running)
        if reason:
            raise InterruptedError(reason)

    check(False)
    # Child waits for admission after discovery. The supervisor owns its lifetime.
    child = sp.Popen(
        [sys.executable, "-B", str(Path(__file__).resolve()), "--surface"],
        stdin=sp.PIPE,
    )

    def cleanup():
        if not child.stdin.closed:
            child.stdin.close()
        try:
            child.wait(1)
        except sp.TimeoutExpired:
            graphics.terminate(child)

    try:
        args.pid = child.pid
        args.seconds = 4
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

        result = graphics.capture(args, service, cleanup)
        print(json.dumps(result))
    finally:
        cleanup()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--start", action="store_true")
    mode.add_argument("--surface", action="store_true", help=argparse.SUPPRESS)
    parser.add_argument("--v2", action="store_true")
    opts = parser.parse_args()
    if opts.surface:
        surface()
    else:
        try:
            smoke(opts)
        except (InterruptedError, RuntimeError) as exc:
            sys.exit(str(exc))
