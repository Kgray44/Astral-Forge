"""First Light read-only, machine-specific adapters. Run from repository root."""

import site

site.addsitedir(".private/python")
import time
import math
from contextlib import closing, contextmanager
import psutil
import win32pdh as pdh
import pynvml as nv
from sensor_owners import SENSOR_TOOLS

MiB = 1024**2
AERO_GPU = "NVIDIA GeForce RTX 5070 Laptop GPU"


def optional(read):
    try:
        value = read()
        return round(value, 3) if math.isfinite(value) and value >= 0 else None
    except (nv.NVMLError, pdh.error, OSError, AttributeError, TypeError, IndexError):
        return None


class Sentinel:
    def __init__(self):
        self.gpu = None
        self.nvml_started = False
        self.query = None
        try:
            self._open()
        except BaseException:
            self.close()
            raise

    def close(self):
        query, self.query = self.query, None
        self.gpu = None
        try:
            if query is not None:
                pdh.CloseQuery(query)
        finally:
            if self.nvml_started:
                self.nvml_started = False
                nv.nvmlShutdown()

    def _open(self):
        try:
            nv.nvmlInit()
            self.nvml_started = True
            self.gpu = nv.nvmlDeviceGetHandleByIndex(0)
        except nv.NVMLError:
            pass
        self.query = pdh.OpenQuery()
        self.counters = {}
        for key, instance in [
            ("cpuW", "CPU"),
            ("apuW", "Apu"),
            ("systemW", "System"),
            ("npuW", "NPU"),
            ("igpuW", "GPU"),
        ]:
            self.add(key, "Energy Meter", instance + " Power", "Power", 0.001)
        try:
            zones = pdh.EnumObjectItems(
                None, None, "Thermal Zone Information", pdh.PERF_DETAIL_WIZARD
            )[1]
            if len(zones) == 1:
                for key, label in [
                    ("zone", "High Precision Temperature"),
                    ("limit", "% Passive Limit"),
                    ("throttle", "Throttle Reasons"),
                ]:
                    self.add(key, "Thermal Zone Information", zones[0], label)
        except pdh.error:
            pass
        self.add("mhz", "Processor Information", "_Total", "Processor Frequency")
        self.add("busy", "Processor Information", "_Total", "% Processor Time")
        pdh.CollectQueryData(self.query)
        self.prev = self.totals()

    def add(self, key, obj, instance, name, scale=1):
        try:
            path = pdh.MakeCounterPath((None, obj, instance, None, -1, name))
            self.counters[key] = pdh.AddCounter(self.query, path), scale
        except pdh.error:
            pass

    @staticmethod
    def totals():
        disk, net = (
            psutil.disk_io_counters(nowrap=False),
            psutil.net_io_counters(nowrap=False),
        )
        return time.monotonic(), [
            disk.read_bytes,
            disk.write_bytes,
            net.bytes_recv,
            net.bytes_sent,
        ]

    def sample(self, *, identify_gpu=False):
        start = time.monotonic()
        pdh.CollectQueryData(self.query)
        d = {
            k: optional(
                lambda: pdh.GetFormattedCounterValue(c, pdh.PDH_FMT_DOUBLE)[1] * s
            )
            for k, (c, s) in self.counters.items()
        }
        if d.get("zone") is not None:
            d["zone"] = round(d["zone"] / 10 - 273.15, 2)
        h = self.gpu
        if h:
            if identify_gpu:
                # Identify the same NVML handle within this direct read.
                d["nvml_device"] = nv.nvmlDeviceGetName(h)
                if d["nvml_device"] != AERO_GPU:
                    raise InterruptedError("GPU identity unavailable")
            d.update(
                gpu=optional(lambda: nv.nvmlDeviceGetUtilizationRates(h).gpu),
                temp=optional(lambda: nv.nvmlDeviceGetTemperature(h, 0)),
                power=optional(lambda: nv.nvmlDeviceGetPowerUsage(h) / 1000),
                vram=optional(lambda: nv.nvmlDeviceGetMemoryInfo(h).used / MiB),
                vtotal=optional(lambda: nv.nvmlDeviceGetMemoryInfo(h).total / MiB),
                graphics=optional(lambda: nv.nvmlDeviceGetClockInfo(h, 0)),
                reasons=optional(
                    lambda: nv.nvmlDeviceGetCurrentClocksThrottleReasons(h)
                ),
                ceiling=optional(lambda: nv.nvmlDeviceGetTemperatureThreshold(h, 3)),
            )
        mem = psutil.virtual_memory()
        bat = psutil.sensors_battery()
        d.update(
            memory=mem.percent,
            free=round(mem.available / MiB),
            total=round(mem.total / MiB),
            ac=bat.power_plugged if bat else None,
            charge=bat.percent if bat else None,
        )
        now, counts = self.totals()
        last, old = self.prev
        self.prev = now, counts
        for k, a, b in zip(("read", "write", "rx", "tx"), counts, old):
            d[k] = (
                optional(lambda: (a - b) / (now - last) / MiB)
                if 0.1 < now - last < 3
                else None
            )
        # Legacy age describes this synchronous call, not publisher freshness.
        elapsed = time.monotonic() - start
        d.update(t=time.time(), age=elapsed, collection_seconds=elapsed)
        return d


def check_sensor_owner():
    import win32ts

    if any(
        name and name.casefold() in SENSOR_TOOLS
        for _, _, name, _ in win32ts.WTSEnumerateProcesses(None, 1, 0)
    ):
        raise InterruptedError("sensor session in use")


class _StandaloneSensor(Sentinel):
    def sample(self):
        check_sensor_owner()
        return super().sample()


@contextmanager
def reference_sensor():
    """Standalone First Light scripts only. Outer owner outlives this engine."""
    from machine_lease import low_level_lease

    with low_level_lease():
        check_sensor_owner()
        with closing(_StandaloneSensor()) as sensor:
            yield sensor
        check_sensor_owner()


if __name__ == "__main__":
    from machine_lease import qualification_lease

    with qualification_lease(), reference_sensor() as sensor:
        for _ in range(4):
            time.sleep(1)
            print(sensor.sample())
