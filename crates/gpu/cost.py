"""AC-only low-rate observer comparison. No generated workloads or tuning."""
import ctypes
import json
import statistics
import time
from contextlib import ExitStack

import psutil
from probe import Worker

BUSY = {"cargo", "rustc", "cl", "link", "msbuild", "ninja", "cmake", "dotnet-build",
        "occt", "hwinfo64", "sentinel-check", "astral-forge", "msiafterburner",
        "nvidia-smi", "prime95", "furmark", "esbuild"}
MODES = ["off", "pnp", "dxcore", "nvml"]


def allowed():
    battery = psutil.sensors_battery()
    last = (ctypes.c_uint32 * 2)(8, 0)
    if not battery or not battery.power_plugged or not ctypes.windll.user32.GetLastInputInfo(last):
        return False
    if (ctypes.windll.kernel32.GetTickCount() - last[1]) % 2**32 < 5000:
        return False
    if any(psutil.disk_usage(d).free < 31*2**30 for d in ("C:\\", "D:\\")):
        return False
    return not any((p.info["name"] or "").lower().removesuffix(".exe") in BUSY
                   for p in psutil.process_iter(["name"]))


def scalar(batch, suffix):
    items = [s for s in batch["samples"] if s["id"].endswith("/"+suffix)]
    if len(items) != 1 or items[0]["quality"] != "Good":
        raise RuntimeError("single healthy NVIDIA reference required")
    return float(next(iter(items[0]["value"].values())))


def reference(w):
    b = w.sample()
    if scalar(b, "nvmlDeviceGetTemperature[0]") >= 69 or scalar(b, "nvmlDeviceGetUtilizationRates.gpu") > 30:
        raise RuntimeError("reference out of range")
    return time.perf_counter(), scalar(b, "nvmlDeviceGetTotalEnergyConsumption") / 1000


def states(w):
    return [s["value"]["Enumeration"] if s["quality"] == "Good" else s["quality"]
            for s in w.sample()["samples"] if "MostRecentPowerState" in s["id"]]


def observe(mode, workers):
    target = workers.get(mode, workers["pnp"])
    process = psutil.Process(target.child.pid)
    before = states(workers["pnp"])
    start, joules = reference(workers["nvml"])
    t = process.cpu_times()
    handles = process.num_handles()
    writes = process.io_counters().write_bytes
    delays = []
    for i in range(3):
        if not allowed():
            return None
        now = time.perf_counter()
        if mode != "off":
            target.sample()
            delays.append((time.perf_counter()-now)*1000)
        while time.perf_counter() < start+i+1:
            time.sleep(min(.25, max(0, start+i+1-time.perf_counter())))
            if not allowed():
                return None
    end = process.cpu_times()
    rss = process.memory_info().rss / 2**20
    stop, total = reference(workers["nvml"])
    after = states(workers["pnp"])
    if not allowed() or total < joules or stop-start > 4:
        return None
    return dict(mode=mode, cpu_pct=100*(end.user+end.system-t.user-t.system)/3/psutil.cpu_count(),
                rss_mib=rss, ms=statistics.mean(delays) if delays else None,
                board_w=(total-joules)/(stop-start), before=before, after=after,
                handle_delta=process.num_handles()-handles,
                io_bytes=process.io_counters().write_bytes-writes)


def main():
    deadline = time.perf_counter() + 190

    def admission():
        while time.perf_counter() < deadline:
            if allowed():
                return
            time.sleep(1)
        raise SystemExit("incomplete: activity, power or space")
    with ExitStack() as stack:
        workers = {}
        for mode in MODES[1:]:
            admission()
            w = stack.enter_context(Worker(mode))
            w.discover()
            workers[mode] = w
        for i in range(3):
            for mode in (MODES if i % 2 == 0 else reversed(MODES)):
                result = None
                while not result:
                    admission()
                    result = observe(mode, workers)
                print(json.dumps(result), flush=True)


if __name__ == "__main__":
    main()
