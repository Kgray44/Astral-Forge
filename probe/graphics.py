"""Opt-in Windows supervisor. No service, installer, listener or game hooks."""

import argparse
from contextlib import contextmanager
import ctypes as ct
from ctypes import wintypes as wt
import hashlib
import json
import os
from pathlib import Path
import signal
import site
import subprocess as sp
import sys
import tempfile
import threading
import time
import uuid

from machine_lease import qualification_lease
from sensor_owners import SENSOR_TOOLS

ROOT = Path(__file__).resolve().parents[1]
site.addsitedir(str(ROOT / ".private/python"))
import psutil  # noqa: E402 - First Light permits an ignored local dependency directory.

CONSOLE = ROOT / ".private/PresentMon-2.6.1-x64.exe"
SHA = "809c339627136cb618b1c702a330045614d90bed42a9a4c74f0d817d8142845a"
WORKER = ROOT / "crates/graphics/target/debug/astral-graphics.exe"
CAPTURES = ROOT / "captures/graphics"
CAP = 64 * 1024 * 1024
_owner = threading.local()


@contextmanager
def qualification_slot(expected=1, final_check=None, *, _pacing=None):
    """T8 machine exclusion only. Owner start and safety checks remain separate."""
    if sys.platform != "win32":
        raise RuntimeError("Unsupported")
    root = CAPTURES if _pacing is None else _pacing.root
    pending = {}
    stage = "capture-or-cleanup"
    try:
        with qualification_lease():
            try:
                _owner.active = True
                _owner.pending = pending
                _owner.root = root
                yield
                stage = "final-check"
                if final_check:
                    final_check()
                if pending:
                    check_trace_conflicts()
                    if len(pending) != expected or not all(
                        meta["complete"] for meta in pending.values()
                    ):
                        raise RuntimeError("Incomplete sequence")
                stage = "lease-release"
            finally:
                _owner.active = False
                _owner.pending = None
                _owner.root = None
        # Do not publish success if any cleanup, including mutex release, failed.
        if pending:
            stage = "publication"
            if _pacing is not None:
                _pacing.publish(pending)
                return
            runs = list(pending)
            hashes = {}
            for run, meta in pending.items():
                path = CAPTURES / run / "complete.json"
                write(path, dict(meta, sequenceRuns=runs))
                hashes[run] = digest(path, 65536)
            # Readers require the entire sequence. An interrupted write of a
            # later member cannot make an earlier member eligible on its own.
            write(CAPTURES / runs[0] / "sequence.json", hashes)
    except (Exception, KeyboardInterrupt) as exc:
        if (
            stage == "capture-or-cleanup"
            and len(pending) == expected
            and all(meta["complete"] for meta in pending.values())
        ):
            stage = "cleanup"
        for run in pending:
            try:
                write(
                    root / run / "excluded.json",
                    dict(
                        runs=list(pending),
                        stage=stage,
                        reason=type(exc).__name__,
                        overlap=str(exc)
                        in (
                            "External sensor owner",
                            "Other build or benchmark",
                            "Conflict",
                        ),
                    ),
                )
            except OSError:
                # Preserve the original failure. Missing sequence proof also
                # rejects the recording if the volume no longer accepts writes.
                pass
        raise


def check_sensor_owners():
    # These engines have no established overlap approval on the reference host.
    if any(
        (p.info["name"] or "").casefold() in SENSOR_TOOLS
        for p in psutil.process_iter(["name"])
    ):
        raise InterruptedError("External sensor owner")


@contextmanager
def first_light_sensor():
    if not getattr(_owner, "active", False):
        raise RuntimeError("SlotRequired")
    from machine_lease import low_level_lease

    with low_level_lease():
        check_sensor_owners()
        import sensors

        sensor = sensors.Sentinel()
        try:
            yield sensor
        finally:
            if hasattr(sensor, "close"):
                sensor.close()
            else:  # First Light prior to T10's Sentinel.close()
                try:
                    sensors.pdh.CloseQuery(sensor.query)
                finally:
                    if sensor.gpu is not None:
                        sensors.nv.nvmlShutdown()
        check_sensor_owners()


def digest(file, limit=CAP):
    if file.stat().st_size > limit:
        raise ValueError("Exhausted")
    with file.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def powershell(code):
    return sp.check_output(
        [
            "powershell.exe",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "$ErrorActionPreference='Stop'; [Console]::OutputEncoding=[Text.Encoding]::UTF8; "
            + code,
        ],
        timeout=15,
        text=True,
        encoding="utf8",
        stderr=sp.DEVNULL,
    ).strip()


def reserve(estimate):
    path = Path(os.environ["LOCALAPPDATA"]) / "AeroStorageWatch/ReserveGuard.ps1"
    if path.exists():
        drive = ROOT.drive.upper()
        if drive not in ("C:", "D:"):
            raise ValueError("Unknown recording volume")
        sp.run(
            [
                "powershell.exe",
                "-NoProfile",
                "-File",
                str(path),
                "-EstimatedCBytes",
                str(estimate if drive == "C:" else 0),
                "-EstimatedDBytes",
                str(estimate if drive == "D:" else 0),
            ],
            check=True,
            timeout=15,
            stdout=sys.stderr,
        )
    if psutil.disk_usage(str(ROOT)).free <= 30 * 1024**3 + estimate:
        raise OSError("Reserve")


def inventory():
    # Keep model and driver details, never PNP instance paths, IDs, or serials.
    info = json.loads(
        powershell(r"""
    $os=Get-CimInstance Win32_OperatingSystem
    $g=@(Get-CimInstance Win32_VideoController | Select-Object Name,DriverVersion,CurrentHorizontalResolution,CurrentVerticalResolution,CurrentRefreshRate)
    [pscustomobject]@{boot=$os.LastBootUpTime.ToUniversalTime().Ticks.ToString()
      build=$os.BuildNumber; cpu=@((Get-CimInstance Win32_Processor).Name)
      video=$g; ramMiB=[int]($os.TotalVisibleMemorySize / 1024)
    } | ConvertTo-Json -Depth 4 -Compress
    """)
    )
    import win32api

    screens = []
    for index in range(32):
        try:
            adapter = win32api.EnumDisplayDevices(None, index)
        except win32api.error:
            break
        if adapter.StateFlags & 1:
            mode = win32api.EnumDisplaySettings(adapter.DeviceName, -1)
            screens.append(
                dict(
                    driver=adapter.DeviceString,
                    width=mode.PelsWidth,
                    height=mode.PelsHeight,
                    hz=mode.DisplayFrequency,
                    primary=bool(adapter.StateFlags & 4),
                )
            )
    battery = psutil.sensors_battery()
    info.update(
        displays=screens,
        ac=battery.power_plugged if battery else None,
        vrr=None,
        displaySource="EnumDisplayDevices + EnumDisplaySettings",
        hardwareSource="Windows CIM",
    )
    return info


class Target:
    """Pin the process object throughout the session, even after exit."""

    def __init__(self, pid):
        if not 0 < pid <= 0xFFFFFFFF:
            raise ValueError("Invalid PID")
        kernel = ct.WinDLL("kernel32", use_last_error=True)
        kernel.OpenProcess.restype = wt.HANDLE
        kernel.GetProcessTimes.argtypes = [wt.HANDLE] + [ct.POINTER(ct.c_ulonglong)] * 4
        kernel.CloseHandle.argtypes = [wt.HANDLE]
        kernel.WaitForSingleObject.argtypes = [wt.HANDLE, wt.DWORD]
        self.k = kernel
        self.handle = kernel.OpenProcess(0x101000, False, pid)
        if not self.handle:
            raise ct.WinError(ct.get_last_error())
        try:
            times = [ct.c_ulonglong() for _ in range(4)]
            if not kernel.GetProcessTimes(self.handle, *times):
                raise ct.WinError(ct.get_last_error())
            self.ticks = str(times[0].value)
            self.pid = pid
            self.name = psutil.Process(pid).name()
            if not self.alive():
                raise ProcessLookupError()
        except BaseException:
            self.close()
            raise

    def alive(self):
        return self.k.WaitForSingleObject(self.handle, 0) == 258

    def close(self):
        if self.handle:
            self.k.CloseHandle(self.handle)
            self.handle = None


def flags(pid, session, seconds, compat):
    cmd = [
        "--process_id",
        str(pid),
        "--session_name",
        session,
        "--timed",
        str(seconds),
        "--terminate_after_timed",
        "--terminate_on_proc_exit",
        "--output_stdout",
        "--no_console_stats",
        "--qpc_time",
        "--track_frame_type",
        "--track_hybrid_present",
        "--track_app_timing",
        "--write_display_metadata",
    ]
    return cmd + (["--v2_metrics"] if compat else ["--track_pc_latency"])


def terminate(p, console=False):
    if p is None or p.poll() is not None:
        return
    if console:
        try:
            p.send_signal(signal.CTRL_BREAK_EVENT)
            p.wait(2)
            return
        except (OSError, sp.TimeoutExpired):
            pass
    p.kill()
    p.wait(3)


def drain(pipe, buf, limit):
    with pipe:
        while chunk := pipe.read(4096):
            buf.extend(chunk[: max(0, limit - len(buf))])


def fault(stderr):
    msg = stderr.lower()
    if b"denied" in msg or b"insufficient privilege" in msg:
        return "Denied"
    if b"already exists" in msg:
        return "Conflict"
    if b"lost" in msg or b"overflow" in msg:
        return "PossibleEventLoss"
    return "Failed"


def run_trace(target, meta, folder, service=None):
    """Pump the console directly into the Rust reader via an OS pipe."""
    pm = worker = None
    err, summary = bytearray(), bytearray()
    readers = []
    session = "AF-" + meta["run"]
    cfg = meta["conditions"]
    started = time.monotonic()
    deadline = started + cfg["seconds"] + 8
    console_exit = None
    check = None
    observations = []

    def observe_session():
        # logman is read-only and must never delay the safety watchdog.
        try:
            observations.append(trace_inventory(session))
        except (OSError, sp.SubprocessError):
            observations.append(None)

    try:
        pm = sp.Popen(
            [str(CONSOLE), *flags(target.pid, session, cfg["seconds"], cfg["v2"])],
            stdin=sp.DEVNULL,
            stdout=sp.PIPE,
            stderr=sp.PIPE,
            creationflags=sp.CREATE_NEW_PROCESS_GROUP,
            cwd=folder,
        )
        worker = sp.Popen(
            [
                str(WORKER),
                "record",
                str(meta["qpcHz"]),
                str(cfg["refreshHz"] or "-"),
                str(folder / "events.jsonl"),
                meta["boot"],
                meta["run"],
                str(target.pid),
                target.ticks,
            ],
            stdin=pm.stdout,
            stdout=sp.PIPE,
            cwd=folder,
        )
        pm.stdout.close()
        for pipe, buf, limit in [
            (pm.stderr, err, 16384),
            (worker.stdout, summary, 4 * 1024 * 1024),
        ]:
            thread = threading.Thread(
                target=drain, args=(pipe, buf, limit), daemon=True
            )
            thread.start()
            readers.append(thread)
        peak = [0, 0]
        while True:
            console_done = pm.poll() is not None
            worker_done = worker.poll() is not None
            now = time.monotonic()
            if console_done and console_exit is None:
                console_exit = now
            if now >= deadline:
                raise TimeoutError("Timeout")
            if (CAPTURES / "STOP").exists():
                raise InterruptedError("Cancelled")
            if not target.alive():
                raise ProcessLookupError("Gone")
            if console_done and worker_done:
                break
            if check is None and not console_done and now - started >= 0.35:
                check = threading.Thread(target=observe_session, daemon=True)
                check.start()
            if observations and observations[0] and observations[0]["conflict"]:
                raise RuntimeError("Conflict")
            if worker_done and worker.returncode and not console_done:
                raise RuntimeError("ReaderFailed")
            for i, child in enumerate([pm, worker]):
                try:
                    peak[i] = max(peak[i], psutil.Process(child.pid).memory_info().rss)
                except psutil.NoSuchProcess:
                    pass
            if service:
                service()
            time.sleep(0.025)
        for thread in readers:
            thread.join(1)
            if thread.is_alive():
                raise TimeoutError("PipeTimeout")
        meta["sampledPeakRssBytes"] = {
            "console": peak[0] or None,
            "reader": peak[1] or None,
        }
        meta["consoleExitCode"] = pm.returncode
        meta["consoleDiagnostics"] = bool(err)
        meta["processVisibilityWarning"] = b"requires elevated privilege" in err.lower()
        if pm.returncode or fault(err) in ("Denied", "Conflict", "PossibleEventLoss"):
            raise RuntimeError(fault(err))
        if len(err) >= 16384 or len(summary) >= 4 * 1024 * 1024:
            raise RuntimeError("PipeLimit")
        meta["consoleElapsedUs"] = round((console_exit - started) * 1_000_000)
        # The console can stop on target exit. Never bless a short trace just
        # because the reader flushed successfully. Allow for timer quantization.
        if console_exit - started < cfg["seconds"] - 0.05:
            raise RuntimeError("ShortCapture")
        if worker.returncode or not summary:
            raise RuntimeError(
                "Unavailable"
                if not (folder / "events.jsonl").exists()
                else "NoValidRecording"
            )
        return json.loads(summary)
    finally:
        try:
            terminate(pm, True)
        finally:
            terminate(worker)
            for thread in readers:
                thread.join(1)
            if check is not None:
                check.join(2)
                if check.is_alive():
                    raise TimeoutError("SessionQueryTimeout")
            meta["sessionObservation"] = observations[0] if observations else None
            if observations and observations[0] and observations[0]["conflict"]:
                raise RuntimeError("Conflict")


def replay(folder, meta):
    events = folder / "events.jsonl"
    if not meta["complete"] or meta["sha256"] != digest(events):
        raise ValueError("Incomplete or corrupt recording")
    # Bind the selected manifest to the exact T0 task lifetime and run, even
    # when a valid stream has been copied alongside a different set of conditions.
    with events.open("rb") as f:
        catalog, first = (json.loads(f.readline(65536)) for _ in range(2))
    anchor = {
        "Task": {
            "boot": meta["boot"],
            "id": meta["pid"],
            "creation_ticks": meta["creationTicks"],
        }
    }
    devices = catalog["body"]["devices"]
    if (
        len(devices) != 1
        or devices[0]["anchor"] != anchor
        or first["body"]["stamp"]["run"] != meta["run"]
    ):
        raise ValueError("Mismatched task or run")
    raw = sp.check_output(
        [
            str(WORKER),
            "replay",
            str(meta["qpcHz"]),
            str(meta["conditions"]["refreshHz"] or "-"),
            str(events),
        ],
        timeout=30,
    )
    return json.loads(raw)


def write(path, data):
    with path.open("x", encoding="utf8") as f:
        json.dump(data, f, allow_nan=False, indent=2)
        f.flush()
        os.fsync(f.fileno())


def trace_inventory(session=None):
    # Discard session names. Never attach to or stop another controller.
    running = sp.check_output(
        ["logman.exe", "query", "-ets"], timeout=1.5, stderr=sp.DEVNULL
    )
    names = {row.split()[0].lower() for row in running.splitlines() if row.strip()}
    own = session.lower().encode("ascii") if session else None
    return dict(
        ownObserved=own in names if own else None,
        otherPresentMon=any(b"presentmon" in name for name in names),
        conflict=any(
            name != own and name.startswith((b"astralforge.sentinel.t5", b"af-"))
            for name in names
        ),
    )


def check_trace_conflicts():
    if trace_inventory()["conflict"]:
        raise RuntimeError("Conflict")


def capture(args):
    if not 1 <= args.seconds <= 60:
        raise ValueError("Invalid duration")
    with qualification_slot():
        return capture_in_slot(args)


def capture_in_slot(args, service=None, cleanup=None, before_start=None, verify=None):
    """Internal entry point for callers already holding the outer T8 slot."""
    if not getattr(_owner, "active", False):
        raise RuntimeError("SlotRequired")
    if not 1 <= args.seconds <= 60:
        raise ValueError("Invalid duration")
    if sys.platform != "win32":
        raise RuntimeError("Unsupported")
    check_trace_conflicts()
    if digest(CONSOLE, 980320) != SHA:
        raise ValueError("Incompatible console")
    if not WORKER.is_file():
        raise FileNotFoundError("Build worker")
    reserve(96 * 1024**2)
    env = inventory()
    refresh = None
    if args.display is not None:
        if not 0 <= args.display < len(env["displays"]):
            raise ValueError("Unknown display")
        refresh = env["displays"][args.display]["hz"]
        if refresh <= 1:
            refresh = None
    freq = ct.c_longlong()
    if not ct.windll.kernel32.QueryPerformanceFrequency(ct.byref(freq)):
        raise OSError("QPC unavailable")
    run = uuid.uuid4().hex
    folder = (getattr(_owner, "root", None) or CAPTURES) / run
    if (CAPTURES / "STOP").exists():
        raise InterruptedError("Cancelled")
    if before_start is not None:
        # Inventory can outlast a quiet window. Gate again before opening ETW
        # or writing even the start manifest, then verify ownership is still clear.
        before_start()
        check_trace_conflicts()
    target = Target(args.pid)
    try:
        folder.mkdir(parents=True, exist_ok=False)
        meta = dict(
            run=run,
            boot=env.pop("boot"),
            environment=env,
            qpcHz=freq.value,
            application=target.name,
            pid=target.pid,
            creationTicks=target.ticks,
            consoleSha256=SHA,
            readerSha256=digest(WORKER),
            startedUtcUs=time.time_ns() // 1000,
            complete=False,
            conditions=dict(
                seconds=args.seconds,
                v2=args.v2,
                uiIntervalMs=getattr(args, "interval_ms", None),
                display=args.display,
                refreshHz=refresh,
                workload=args.workload,
                renderAdapter=args.render_adapter,
                routingSource="operator selection"
                if args.display is not None or args.render_adapter
                else None,
            ),
        )
        write(folder / "start.json", meta)
        _owner.pending[run] = meta
        print("Private run", run, file=sys.stderr, flush=True)
        try:
            try:
                live = run_trace(target, meta, folder, service)
            finally:
                try:
                    if cleanup:
                        report = cleanup()
                        if report is not None:
                            write(folder / "surface.json", report)
                            meta["surfaceSha256"] = digest(
                                folder / "surface.json", 16384
                            )
                finally:
                    # A conflicting or lingering session leaves the run incomplete.
                    check_trace_conflicts()
                    meta["traceReleased"] = True
        except (Exception, KeyboardInterrupt) as exc:
            # Preserve only reason codes and scoped metadata, never console text.
            reason = type(exc).__name__
            if type(exc) in (RuntimeError, InterruptedError) and str(exc) in {
                "Unavailable",
                "Denied",
                "Conflict",
                "PossibleEventLoss",
                "Failed",
                "ReaderFailed",
                "PipeLimit",
                "ShortCapture",
                "NoValidRecording",
                "user return",
                "interactive",
                "Other build or benchmark",
                "External sensor owner",
                "T0 unavailable",
                "T0 denied",
                "Cancelled",
                "thermal hold",
                "power hold",
                "hardware event",
                "sensor loss",
            }:
                reason = str(exc)
            write(folder / "incomplete.json", dict(meta, reason=reason))
            raise
        meta.update(
            endedUtcUs=time.time_ns() // 1000, sha256=digest(folder / "events.jsonl")
        )
        try:
            if replay(folder, dict(meta, complete=True)) != live:
                raise ValueError("Replay mismatch")
            if verify:
                if not (meta.get("sessionObservation") or {}).get("ownObserved"):
                    raise ValueError("Live session not confirmed")
                meta["production"] = verify(folder, meta)
        except (Exception, KeyboardInterrupt):
            write(folder / "incomplete.json", dict(meta, reason="VerificationFailed"))
            raise
        meta["complete"] = True
        return live
    finally:
        target.close()


def completed(run):
    if len(run) != 32 or uuid.UUID(hex=run).hex != run:
        raise ValueError("Invalid run")
    folder = CAPTURES / run
    file = folder / "complete.json"
    if file.stat().st_size > 65536:
        raise ValueError("Invalid manifest")
    meta = json.loads(file.read_text(encoding="utf8"))
    if meta["run"] != run or meta["complete"] is not True:
        raise ValueError("Mismatched or incomplete run")
    if (folder / "excluded.json").exists():
        raise ValueError("Excluded recording")
    if "sequenceRuns" in meta:
        runs = meta["sequenceRuns"]
        if (
            not isinstance(runs, list)
            or not 1 <= len(runs) <= 2
            or run not in runs
            or any(
                not isinstance(r, str) or len(r) != 32 or uuid.UUID(hex=r).hex != r
                for r in runs
            )
            or len(set(runs)) != len(runs)
        ):
            raise ValueError("Invalid sequence")
        marker = CAPTURES / runs[0] / "sequence.json"
        if marker.stat().st_size > 1024:
            raise ValueError("Invalid sequence")
        hashes = json.loads(marker.read_bytes())
        for member in runs:
            base = CAPTURES / member
            if (
                (base / "excluded.json").exists()
                or not isinstance(hashes, dict)
                or hashes.get(member) != digest(base / "complete.json", 65536)
            ):
                raise ValueError("Excluded or broken sequence")
    if "surfaceSha256" in meta and meta["surfaceSha256"] != digest(
        folder / "surface.json", 16384
    ):
        raise ValueError("Corrupt surface report")
    return folder, meta


def encode_tape(folder, meta):
    if len(meta.get("sequenceRuns", [])) == 2:
        # Verify both sources, their independent reports and any saved exports
        # in the same reader as Fusion before emitting even a single tape.
        marker = CAPTURES / meta["sequenceRuns"][0] / "sequence.json"
        args = ["sequence-tape", str(marker), meta["run"]]
    else:
        replay(folder, meta)  # Historical and standalone source checks.
        args = [
            "tape",
            str(meta["qpcHz"]),
            str(meta["conditions"]["refreshHz"] or "-"),
            str(folder / "events.jsonl"),
            meta["run"],
        ]
    raw = sp.check_output([str(WORKER), *args], timeout=30)
    if (
        not 0 < len(raw) <= 8 * 1024**2
        or digest(folder / "events.jsonl") != meta["sha256"]
    ):
        raise ValueError("Invalid export or source changed")
    return raw


def export_tape(run):
    folder, meta = completed(run)
    reserve(16 * 1024**2)
    raw = encode_tape(folder, meta)
    dest = folder / "explorer.json"
    sha = hashlib.sha256(raw).hexdigest()
    if not dest.exists():
        # Publish the finished file atomically without replacing existing evidence.
        with tempfile.TemporaryDirectory(dir=folder) as staging:
            path = Path(staging) / "tape"
            with path.open("xb") as out:
                out.write(raw)
                out.flush()
                os.fsync(out.fileno())
            os.link(path, dest)
    if digest(dest, 8 * 1024**2) != sha:
        raise ValueError("Existing export differs")
    return dict(run=run, file=dest.name, sha256=sha, bytes=len(raw))


def compare(runs):
    first = None
    results = []
    if not 1 <= len(runs) <= 16:
        raise ValueError("Expected 1 to 16 runs")
    for run in runs:
        folder, meta = completed(run)
        match = {
            k: meta[k]
            for k in (
                "environment",
                "conditions",
                "application",
                "consoleSha256",
                "readerSha256",
            )
        }
        if first is None:
            first = match
        results.append(
            dict(
                run=run,
                differences=[k for k in first if match[k] != first[k]],
                conditions=match,
                chains=replay(folder, meta),
            )
        )
    for item in results[1:]:
        # Addresses are process-local. Never pair multiple chains by enumeration order.
        if (
            item["differences"]
            or len(item["chains"]) != 1
            or len(results[0]["chains"]) != 1
        ):
            continue
        base = next(iter(results[0]["chains"].values()))
        trial = next(iter(item["chains"].values()))
        item["deltaVsFirst"] = {
            kind: {
                key: trial[kind][key] - base[kind][key]
                for key in (
                    "mean_fps",
                    "p99_ms",
                    "low_1_fps",
                    "low_01_fps",
                    "pacing_cv",
                    "episodes_per_min",
                )
                if base[kind][key] is not None and trial[kind][key] is not None
            }
            for kind in ("presented", "displayed", "application")
            if base.get(kind) and trial.get(kind)
        }
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    sub.add_parser("discover")
    record = sub.add_parser("record")
    record.add_argument("pid", type=int)
    record.add_argument("--seconds", type=int, choices=range(1, 61), default=10)
    record.add_argument("--workload", required=True)
    record.add_argument("--display", type=int)
    record.add_argument("--render-adapter")
    record.add_argument("--v2", action="store_true")
    sub.add_parser("compare").add_argument("runs", nargs="+")
    sub.add_parser("export-tape").add_argument("run")
    args = parser.parse_args()
    if args.action == "discover":
        targets = []
        for proc in psutil.process_iter(["pid", "name"]):
            targets.append(proc.info)
        result = dict(
            environment=inventory(),
            targets=targets,
            console="Available"
            if CONSOLE.exists() and digest(CONSOLE, 980320) == SHA
            else "Unavailable",
        )
    elif args.action == "record":
        if any(
            len(x) > 80 or not x.isprintable()
            for x in [args.workload, args.render_adapter or "unknown"]
        ):
            raise ValueError("Invalid label")
        result = capture(args)
    elif args.action == "export-tape":
        result = export_tape(args.run)
    else:
        result = compare(args.runs)
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    try:
        main()
    except (
        OSError,
        psutil.Error,
        sp.SubprocessError,
        KeyError,
        TypeError,
        RecursionError,
        ValueError,
        RuntimeError,
        KeyboardInterrupt,
    ) as e:
        sys.exit(
            "graphics: "
            + (str(e) if type(e) in [ValueError, RuntimeError] else type(e).__name__)
        )
