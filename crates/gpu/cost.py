"""One explicitly admitted, read-only T3 window. No implicit activation or retry."""
import argparse
from collections import Counter
import hashlib
import uuid
import ctypes
import importlib.util
import json
import math
import subprocess
import sys
import time
from pathlib import Path

from probe import BRIDGE, EXE, ROOT, SOURCES, Governor, Worker

STAGES = ("nvml-load", "nvml-init", "nvml-count", "nvml-handle")

SENSOR_CONFLICTS = ("hwinfo", "hardware-", "hwmonitor", "mythcool", "msiafterburner",
                    "librehardware", "openhardware", "presentmon", "rzpresentmon",
                    "nvidia-smi", "gpu-z", "xrt-smi", "rtss", "framemon")
BUSY = SENSOR_CONFLICTS + (
    "cargo", "rustc", "cl.exe", "link.exe", "msbuild", "ninja", "cmake", "esbuild",
    "occt", "sentinel-check", "astral", "gpu-", "prime95", "furmark",
    "wpr.exe", "xperf", "3dmark", "cinebench", "perfmon",
)
POWER = "SPDRP_DEVICE_POWER_DATA.PD_MostRecentPowerState"


# A missing or interrupted closing record is always excluded. Raw records
# remain local and contain no client names, IDs or per-client series.
TRIAL = uuid.uuid4().hex


def record(event, **fields):
    print(json.dumps(dict(trial=TRIAL, event=event, utc_ns=time.time_ns(),
                          monotonic_ns=time.perf_counter_ns(), **fields)), flush=True)


def identity(first_light_root=None, t8_root=None):
    paths = [EXE, BRIDGE, ROOT / "Cargo.lock", ROOT / "cost.py", ROOT / "probe.py"]
    if first_light_root:
        paths.extend(first_light_root / "probe" / f for f in ["lab.py", "sensors.py"])
    if t8_root:
        paths.append(t8_root / "probe" / "machine_lease.py")
    hashes = {}
    for path in paths:
        digest = hashlib.sha256()
        with path.open("rb") as stream:
            for chunk in iter(lambda: stream.read(65536), b""):
                digest.update(chunk)
        hashes[path.name] = digest.hexdigest()
    return hashes


def t8_module(root):
    # No search-path fallback or copied implementation. Use a reviewed T8 checkout.
    path = root.resolve(strict=True) / "probe" / "machine_lease.py"
    spec = importlib.util.spec_from_file_location("machine_lease", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    if (module.NAME != r"Global\AstralForge.Qualification.v1"
            or getattr(module, "LOW_LEVEL_NAME", None) != r"Global\AstralForge.LowLevel.v1"
            or not callable(getattr(module, "low_level_lease", None))):
        raise RuntimeError("incompatible T8 slot")
    return module


def machine_lease(root):
    return t8_module(root).qualification_lease()


# This child is always awaited before entering the next provider. Its NVML
# handles are private to the short-lived process. It never runs lab.run().
SAFETY_FIELDS = ("ac", "age", "zone", "limit", "throttle", "temp", "ceiling", "power", "apuW", "gpu", "reasons", "busy", "free")
FIRST_LIGHT = r"""
import json, pathlib, sys, time
root = pathlib.Path.cwd()
sys.path.insert(0, str(root / "probe"))
import lab
if lab.stop.exists() or time.perf_counter_ns() - int(sys.argv[1]) >= 2_000_000_000:
    raise RuntimeError("expired admission")
if not lab.psutil.sensors_battery().power_plugged:
    raise RuntimeError("AC required")
conflicts = tuple(json.loads(sys.argv[2]))
def contended():
    return any((p.info["name"] or "").lower().startswith(conflicts)
               for p in lab.psutil.process_iter(["name"]))
if contended():
    raise RuntimeError("sensor contention")
if time.perf_counter_ns() - int(sys.argv[1]) >= 2_000_000_000:
    raise RuntimeError("stale state")
if (lab.win32api.GetTickCount()-lab.win32api.GetLastInputInfo()) % 2**32 < 5000:
    raise RuntimeError("user return")
sensor = lab.Sentinel()
time.sleep(.55)
if contended():
    raise RuntimeError("sensor contention")
if time.perf_counter_ns() - int(sys.argv[1]) >= 2_000_000_000:
    raise RuntimeError("stale state")
d = sensor.sample()
reason = lab.watch(d, False)
if contended():
    raise RuntimeError("sensor contention")
fields = json.loads(sys.argv[3])
print(json.dumps(dict(reason=reason, values={k:d.get(k) for k in fields}),allow_nan=False))
"""


def reject_shared_producer():
    api = ctypes.WinDLL("kernel32", use_last_error=True)
    mapping = api.OpenFileMappingW
    mapping.argtypes = ctypes.c_uint32, ctypes.c_int, ctypes.c_wchar_p
    mapping.restype = ctypes.c_void_p
    handle = mapping(4, False, r"Global\HWiNFO_SENS_SM2")
    if handle:
        api.CloseHandle(ctypes.c_void_p(handle))
        raise RuntimeError("HWiNFO shared map present")
    if ctypes.get_last_error() != 2:  # Only ERROR_FILE_NOT_FOUND permits continuing.
        raise RuntimeError("cannot exclude HWiNFO ownership")


def first_light(root, t8_root, when, last_power):
    # Reserve T2's low-level slot inside the existing outer qualification lease.
    with t8_module(t8_root).low_level_lease():
        reject_shared_producer()
        run = subprocess.run([sys.executable, "-I", "-B", "-c", FIRST_LIGHT, str(last_power),
                              json.dumps(SENSOR_CONFLICTS), json.dumps(SAFETY_FIELDS)],
                             cwd=root, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                             stderr=subprocess.DEVNULL, timeout=4, check=False)
        reject_shared_producer()
    if run.returncode or len(run.stdout) > 4096:
        raise RuntimeError("First Light check failed")
    receipt = json.loads(run.stdout)
    if receipt["reason"] is not None:
        record("first-light", phase=when, **receipt)
        raise RuntimeError("First Light held " + receipt["reason"])
    values = receipt["values"]
    if (values.get("ac") is not True
            or any(type(values.get(k)) not in (int, float) or not math.isfinite(values[k])
                   for k in SAFETY_FIELDS if k != "ac")
            or not 0 <= values["age"] <= 0.6):
        raise RuntimeError("incomplete First Light evidence")
    record("first-light", phase=when, **receipt)


def active_only(source, target, before):
    displays = [value for key, value in before.items() if key.startswith("pci.")]
    return (source in SOURCES and target is None and bool(displays)
            and all(value == "D0" for value in displays)
            and any(key.startswith("pci.4318.") for key in before))


def admission(owned, deadline):
    import psutil
    if time.monotonic() >= deadline:
        raise TimeoutError("window expired")
    battery = psutil.sensors_battery()
    last = (ctypes.c_uint32 * 2)(8, 0)
    if not battery or not battery.power_plugged or not ctypes.windll.user32.GetLastInputInfo(last):
        raise RuntimeError("idle AC operation required")
    quiet = (ctypes.windll.kernel32.GetTickCount() - last[1]) % 2**32 >= 5000
    if not quiet:
        raise RuntimeError("user active")
    free = [psutil.disk_usage(d).free for d in ("C:\\", "D:\\")]
    if free[0] <= 30 * 2**30 + 64 * 2**20 or free[1] <= 30 * 2**30:
        raise RuntimeError("insufficient reserve")
    clear = not any(p.pid not in owned and (p.info["name"] or "").lower().startswith(BUSY)
                    for p in psutil.process_iter(["name"]))
    if not clear:
        raise RuntimeError("possible competing activity")
    reject_shared_producer()
    return bool(battery.power_plugged), quiet, clear, free


def states(catalog, batch):
    devices = {d["local_id"] for d in catalog["devices"]}
    metrics = [m for m in catalog["metrics"] if m["original_id"] == POWER]
    rows = {m["id"]: m["device"] for m in metrics}
    if (not devices or len(devices) != len(catalog["devices"]) or len(rows) != len(metrics)
            or len(rows) != len(devices) or set(rows.values()) != devices):
        raise RuntimeError("ambiguous power inventory")
    values = {}
    for sample in batch["samples"]:
        if sample["id"] not in rows:
            continue
        device = rows[sample["id"]]
        age = sample.get("age_us")
        value = sample.get("value")
        if (device in values or sample["quality"] != "Good" or type(age) is not int or age != 0
                or not isinstance(value, dict) or set(value) != {"Enumeration"}
                or value["Enumeration"] not in ("D0", "D1", "D2", "D3")):
            raise RuntimeError("invalid or stale power observation")
        values[device] = value["Enumeration"]
    if set(values) != devices:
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


def window(source, target, safety=None, stop=None, *, storage=False, low_level=False):
    deadline = time.monotonic() + 40
    if stop is not None and stop.exists():
        raise InterruptedError("manual stop")
    admission(set(), deadline)
    with Governor() as governor:
        return governed(governor, deadline, source, target, safety, stop, storage, low_level)


def governed(governor, deadline, source, target, safety, stop, storage, low_level):
    last_power = None
    owned = {governor.child.pid}

    def check(op="check"):
        if stop is not None and stop.exists():
            raise InterruptedError("manual stop")
        ac, quiet, clear, free = admission(owned, deadline)
        governor.authorize(op, (ac, quiet, clear, low_level, storage, free))
        if op != "check":
            record("t0", operation=op, free=free)

    def fresh():
        check()
        if last_power is None or time.perf_counter_ns() - last_power >= 2_000_000_000:
            raise RuntimeError("stale power evidence")

    def wait():
        until = time.monotonic() + 1
        while time.monotonic() < until:
            check()
            time.sleep(min(.2, max(0, until - time.monotonic())))

    check("pnp")
    with Worker("pnp") as ref:
        owned.add(ref.child.pid)
        check()
        timed(ref, "discover")
        history = []

        def observe():
            check()
            nonlocal last_power
            if last_power is not None:
                remaining = (last_power + 1_000_000_000 - time.perf_counter_ns()) / 1e9
                if remaining > 0:
                    time.sleep(remaining)
                    check()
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

        def watch(when):
            fresh()
            if not active_only(source, target, before) or any(v != before for v in history):
                raise RuntimeError("First Light requires continuous D0 display observations")
            check("nvml")
            safety(when, last_power)
            check("release")
            if observe() != before:
                raise RuntimeError("power changed across First Light check")

        if safety:
            watch("preflight")
        if source == "pnp":
            observe()
        elif source in STAGES:
            check("nvml")
            fresh()
            start = time.perf_counter_ns()
            run = subprocess.run([EXE, "--qualification-nvml", source], timeout=3,
                                 stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                                 stderr=subprocess.DEVNULL, check=False)
            check("release")
            record("boundary", source=source, rc=run.returncode, start_ns=start,
                   process_us=(time.perf_counter_ns()-start)//1000)
            observe()
            if run.returncode != 0:
                raise RuntimeError("incomplete NVML boundary")
        else:
            check(source)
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
            check("release")
        if safety:
            watch("postflight")
        for _ in range(4):
            wait()
            if observe() != before and safety:
                raise RuntimeError("power changed during cooldown")
        outcome = result(before, history[3:])
    owned.remove(ref.child.pid)
    check("done")
    return outcome


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", choices=SOURCES + STAGES)
    parser.add_argument("--admitted", required=True, action="store_true",
                        help="separate authorization and quiet window confirmed")
    parser.add_argument("--sleeping-target", help="specific PCI key, separately approved wake-risk trial only")
    parser.add_argument("--t8-root", type=Path, default=ROOT.parents[1])
    parser.add_argument("--first-light-root", type=Path,
                        help="trusted First Light checkout with existing Python dependencies, D0 diagnostics only")
    args = parser.parse_args()
    if args.first_light_root and (args.sleeping_target is not None or args.source in STAGES):
        parser.error("First Light checks initialize NVML and cannot qualify wake behavior")
    if args.sleeping_target is not None and not args.sleeping_target.strip():
        parser.error("empty target")
    record("requested", source=args.source, sleeping_target=args.sleeping_target)
    try:
        with machine_lease(args.t8_root):
            build = identity(args.first_light_root, args.t8_root)
            record("locked", source=args.source, sha256=build)
            safety = None
            if args.first_light_root:
                def safety(when, last_power):
                    first_light(args.first_light_root, args.t8_root, when, last_power)
            stop = args.first_light_root / "captures" / "STOP" if args.first_light_root else None
            outcome = window(args.source, args.sleeping_target, safety, stop,
                             storage=args.admitted, low_level=args.admitted and (safety is not None or args.source in
                             ("nvml", "nvapi", "adl", "igcl", *STAGES)))
            if build != identity(args.first_light_root, args.t8_root):
                raise RuntimeError("build changed during trial")
    except (Exception, KeyboardInterrupt) as error:
        record("end", source=args.source, incomplete=True, error=type(error).__name__,
               reason=str(error)[:240] if isinstance(error, (RuntimeError, TimeoutError)) else None)
        raise SystemExit(1) from error
    record("end", source=args.source, incomplete=False, outcome=outcome)


if __name__ == "__main__":
    main()
