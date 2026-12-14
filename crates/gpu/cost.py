"""One explicitly admitted, read-only T3 window. No implicit activation or retry."""
import argparse
from collections import Counter
import hashlib
import uuid
import ctypes
import importlib.util
import json
import subprocess
import time
from pathlib import Path

from probe import EXE, ROOT, SOURCES, Worker

STAGES = ("nvml-load", "nvml-init", "nvml-count", "nvml-handle")

BUSY = ("cargo", "rustc", "cl.exe", "link.exe", "msbuild", "ninja", "cmake", "esbuild",
        "occt", "hwinfo", "sentinel-check", "astral", "msiafterburner", "mythcool",
        "librehardware", "openhardware", "hardware-", "presentmon", "gpu-",
        "nvidia-smi", "prime95", "furmark", "xrt-smi", "wpr.exe", "xperf", "gpu-z",
        "3dmark", "cinebench", "perfmon", "rtss", "hwmonitor", "framemon")
POWER = "SPDRP_DEVICE_POWER_DATA.PD_MostRecentPowerState"


# A missing or interrupted closing record is always excluded. Raw records
# remain local and contain no client names, IDs or per-client series.
TRIAL = uuid.uuid4().hex


def record(event, **fields):
    print(json.dumps(dict(trial=TRIAL, event=event, utc_ns=time.time_ns(),
                          monotonic_ns=time.perf_counter_ns(), **fields)), flush=True)


def identity():
    paths = [EXE, ROOT / "Cargo.lock", ROOT / "cost.py", ROOT / "probe.py"]
    hashes = {}
    for path in paths:
        digest = hashlib.sha256()
        with path.open("rb") as stream:
            for chunk in iter(lambda: stream.read(65536), b""):
                digest.update(chunk)
        hashes[path.name] = digest.hexdigest()
    return hashes


def machine_lease(root):
    # No search-path fallback or copied implementation. Use a reviewed T8 checkout.
    path = root.resolve(strict=True) / "probe" / "machine_lease.py"
    spec = importlib.util.spec_from_file_location("machine_lease", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    if module.NAME != r"Global\AstralForge.Qualification.v1":
        raise RuntimeError("incompatible T8 slot")
    return module.qualification_lease()


def admission(owned, deadline):
    import psutil
    if time.monotonic() >= deadline:
        raise TimeoutError("window expired")
    battery = psutil.sensors_battery()
    last = (ctypes.c_uint32 * 2)(8, 0)
    if not battery or not battery.power_plugged or not ctypes.windll.user32.GetLastInputInfo(last):
        raise RuntimeError("idle AC operation required")
    if (ctypes.windll.kernel32.GetTickCount() - last[1]) % 2**32 < 5000:
        raise RuntimeError("user active")
    if any(psutil.disk_usage(d).free <= 30 * 2**30 + extra
           for d, extra in (("C:\\", 64 * 2**20), ("D:\\", 0))):
        raise RuntimeError("insufficient reserve")
    for p in psutil.process_iter(["name"]):
        if p.pid not in owned and (p.info["name"] or "").lower().startswith(BUSY):
            raise RuntimeError("possible competing activity")


def states(catalog, batch):
    rows = {m["id"]: m["device"] for m in catalog["metrics"] if m["original_id"] == POWER}
    values = {rows[s["id"]]: s["value"]["Enumeration"] for s in batch["samples"]
              if s["id"] in rows and s["quality"] == "Good"}
    devices = {d["local_id"] for d in catalog["devices"]}
    if (not devices or set(values) != devices or len(rows) != len(devices)
            or not set(values.values()) <= {"D0", "D1", "D2", "D3"}):
        raise RuntimeError("incomplete power inventory")
    return values


def eligible(source, history, target=None):
    if len(history) < 3 or any(frame != history[-1] for frame in history[-3:]):
        return False
    before = history[-1]
    if source == "pnp":
        return target is None
    if source in STAGES:
        if sum(k.startswith("pci.4318.") for k in before) != 1:
            return False
        source = "nvml"
    prefix = {"nvml": "pci.4318.", "nvapi": "pci.4318.", "adl": "pci.4098.",
              "igcl": "pci.32902."}.get(source, "pci.")
    if not any(k.startswith(prefix) for k in before):
        return False
    if target and (not target.startswith(prefix) or before.get(target) != "D3"):
        return False
    return all(k == target or v == "D0" for k, v in before.items()
               if k.startswith("pci.") or source in {"clients", "dxcore"})


def result(before, after):
    if not after or any(frame.keys() != before.keys() for frame in after):
        raise RuntimeError("inventory changed")
    def classify(key, start):
        changes = {frame[key] for frame in after}
        if start == "D3" and "D0" in changes:
            return "wake-candidate"
        if changes != {start}:
            return "transition"
        return "already-D0" if start == "D0" else "no-transition-observed"
    return {k: classify(k, v) for k, v in before.items()}


def timed(worker, operation):
    import psutil
    process = psutil.Process(worker.child.pid)
    cpu = process.cpu_times()
    handles = process.num_handles()
    start = time.perf_counter_ns()
    try:
        answer = getattr(worker, operation)()
    except BaseException as fault:
        record("interrupted", source=worker.source, operation=operation,
               roundtrip_us=(time.perf_counter_ns()-start)//1000,
               error=type(fault).__name__)
        raise
    elapsed = (time.perf_counter_ns() - start) // 1000
    end = process.cpu_times()
    handles = process.num_handles() - handles
    rss = process.memory_info().rss
    health = worker.call("Health")["Health"]
    diag = health["diagnostics"]
    summaries = {}
    if operation == "sample":
        summaries = dict(sequence=answer["sequence"], captured_us=answer["stamp"]["utc_us"],
                         quality=Counter(s["quality"] for s in answer["samples"]))
    record("acquired", source=worker.source, operation=operation,
           generation=worker.catalog["generation"], version=worker.catalog["provider_version"],
           series=len(worker.ids), roundtrip_us=elapsed, start_ns=start,
           acquire_us=diag.get(operation + ".last_us"),
           cpu_s=end.user + end.system - cpu.user - cpu.system,
           rss_bytes=rss, handle_delta=handles, rediscover=diag.get("rediscover"),
           fault=health.get("last_fault"), **summaries)
    if health["state"] != "Available" or health.get("last_fault") is not None:
        raise RuntimeError("unhealthy worker")
    if diag.get("rediscover") != 0 and worker.source == "pnp":
        raise RuntimeError("PnP inventory changed")
    return answer


def window(source, target):
    last_power = None
    owned = set()
    deadline = time.monotonic() + 40

    def check():
        admission(owned, deadline)

    def fresh():
        check()
        if last_power is None or time.perf_counter_ns() - last_power >= 2_000_000_000:
            raise RuntimeError("stale power evidence")

    def wait():
        until = time.monotonic() + 1
        while time.monotonic() < until:
            check()
            time.sleep(min(.2, max(0, until - time.monotonic())))

    check()
    with Worker("pnp") as ref:
        owned.add(ref.child.pid)
        check()
        timed(ref, "discover")
        history = []

        def observe():
            check()
            nonlocal last_power
            last_power = time.perf_counter_ns()
            batch = timed(ref, "sample")
            data = states(ref.catalog, batch)
            history.append(data)
            record("power", utc_us=batch["stamp"]["utc_us"], states=data)
            fresh()
            return data

        for _ in range(3):
            wait()
            observe()
        if not eligible(source, history, target):
            raise RuntimeError("no eligible stable baseline")
        before = history[-1]
        if source == "pnp":
            observe()
        elif source in STAGES:
            fresh()
            start = time.perf_counter_ns()
            run = subprocess.run([EXE, "--qualification-nvml", source], timeout=3,
                                 stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                                 stderr=subprocess.DEVNULL, check=False)
            record("boundary", source=source, rc=run.returncode, start_ns=start,
                   process_us=(time.perf_counter_ns()-start)//1000)
            observe()
            if run.returncode != 0:
                raise RuntimeError("incomplete NVML boundary")
        else:
            with Worker(source) as candidate:
                owned.add(candidate.child.pid)
                fresh()
                # Discovery itself is the only intervention in a sleeping-device trial.
                timed(candidate, "discover")
                first = observe()
                if not target:
                    if first != before:
                        raise RuntimeError("transition after discovery")
                    for _ in range(3):
                        wait()
                        if observe() != before:
                            raise RuntimeError("pre-sample transition")
                        fresh()
                        timed(candidate, "sample")
                        if observe() != before:
                            raise RuntimeError("transition during sampling")
            owned.remove(candidate.child.pid)
        for _ in range(4):
            wait()
            observe()
        outcome = result(before, history[3:])
    owned.clear()
    check()
    return outcome


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", choices=SOURCES + STAGES)
    parser.add_argument("--admitted", required=True, action="store_true",
                        help="separate authorization and quiet window confirmed")
    parser.add_argument("--sleeping-target", help="specific PCI key, separately approved wake-risk trial only")
    parser.add_argument("--t8-root", type=Path, default=ROOT.parents[1])
    args = parser.parse_args()
    if args.sleeping_target is not None and not args.sleeping_target.strip():
        parser.error("empty target")
    record("requested", source=args.source, sleeping_target=args.sleeping_target)
    try:
        with machine_lease(args.t8_root):
            build = identity()
            record("locked", source=args.source, sha256=build)
            outcome = window(args.source, args.sleeping_target)
            if build != identity():
                raise RuntimeError("build changed during trial")
    except (Exception, KeyboardInterrupt) as error:
        record("end", source=args.source, incomplete=True, error=type(error).__name__,
               reason=str(error)[:240] if isinstance(error, (RuntimeError, TimeoutError)) else None)
        raise SystemExit(1) from error
    record("end", source=args.source, incomplete=False, outcome=outcome)


if __name__ == "__main__":
    main()
