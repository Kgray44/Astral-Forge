"""Windows fault injection against the native monitor and a real idle child.

Synthetic inputs only. No collector, hardware, interactive app or global lease.
Times are parent observations. They cannot bound sensor delay or Windows scheduling.
"""
from pathlib import Path
import sys
import time
import unittest
from unittest.mock import Mock, patch
import uuid

import win32job

import lab
import native_check as native


class WatchdogStop(unittest.TestCase):
    def setUp(self):
        self.slot = "Local\\AstralForge.stop-drill." + uuid.uuid4().hex
        self.enterContext(patch.object(native, "CONTROLLER_JOB", self.slot))
        self.enterContext(patch.object(native, "competing", return_value=False))
        for name in ("Sentinel", "low_level_lease", "qualification_lease"):
            self.enterContext(patch.object(native, name, side_effect=AssertionError(name)))
        self.sensor = Mock(spec=["sample"])
        self.enterContext(patch.object(native, "open_reference", return_value=self.sensor))
        # Use the real lab.watch + lab.admission and real controller timing.
        # Never query machine history or inject into a live session here.
        for module in (native, lab):
            disk = self.enterContext(patch.object(module, "shutil"))
            disk.disk_usage.return_value.free = 48 << 30
        self.enterContext(patch.object(lab, "stop", Mock(spec=Path, exists=lambda: False)))
        event = self.enterContext(patch.object(lab, "evt"))
        event.EvtNext.return_value = []
        idle = self.enterContext(patch.object(lab, "win32api"))
        idle.GetTickCount.return_value = 20000
        idle.GetLastInputInfo.return_value = 0

    def test_native_stop(self):
        for label, change, reason in [
            ("slow", dict(age=0.601, collection_seconds=0.601), "slow direct read"),
            ("invalid", dict(zone=None), "sensor loss"),
            ("thermal", dict(temp=74), "thermal hold"),
            ("power", dict(ac=False), "power transition"),
            ("identity", dict(nvml_device="wrong"), "GPU identity unavailable"),
        ]:
            with self.subTest(cause=label):
                self.drill(label, change, reason)

    def drill(self, label, change, reason):
        safe = dict(zone=50, temp=50, ceiling=89, power=5, apuW=10, limit=100,
                    throttle=0, reasons=0, gpu=1, busy=10, free=9000, age=0.01,
                    collection_seconds=0.01, ac=True, nvml_device=lab.AERO_GPU)
        self.assertIsNone(lab.watch(safe, True, walkthrough=True))
        injected = []
        monitor = native.Monitor(walkthrough=True)
        self.assertIs(monitor.sensor, self.sensor)
        process = native.enrolled_process(
            [sys.executable, "-I", "-S", "-B", "-c", "import time; time.sleep(10)"],
            native.environment(), walkthrough=True,
        )

        def active():
            return win32job.QueryInformationJobObject(
                process.controller_job, win32job.JobObjectBasicAccountingInformation
            )["ActiveProcesses"]

        def sample(*, identify_gpu):
            self.assertTrue(identify_gpu)
            self.assertIsNone(process.poll())
            injected.append(time.perf_counter_ns())
            return {**safe, **change}

        try:
            self.assertEqual(active(), 1)
            monitor.own(process)
            self.sensor.sample.side_effect = sample
            started = time.perf_counter_ns()
            monitor.thread.start()
            code = process.wait(timeout=5)
            stopped = time.perf_counter_ns()
            self.assertIsInstance(code, int)
            self.assertNotEqual(code, 0)
            self.assertLess(stopped - started, 5_000_000_000)
            with self.assertRaisesRegex(InterruptedError, "^" + reason + "$"):
                monitor.end()
            self.assertEqual(len(injected), 1)
            self.assertIsNone(monitor.latest)
            self.assertFalse(monitor.thread.is_alive())
            end = time.monotonic() + 1
            while active() and time.monotonic() < end:
                time.sleep(0.01)
            self.assertEqual(active(), 0)
            self.assertLessEqual(started, injected[0])
            self.assertLessEqual(injected[0], stopped)
            print("Synthetic stop", label, "start-to-row/row-to-exit us",
                  (injected[0] - started) // 1000, (stopped - injected[0]) // 1000,
                  "job empty", flush=True)
        finally:
            monitor.done.set()
            if monitor.thread.ident is not None:
                monitor.thread.join(timeout=2)
            try:
                if process.poll() is None:
                    process.kill()
                process.wait(timeout=5)
            finally:
                native.close_job(process)
                process.stderr.close()


if __name__ == "__main__":
    unittest.main()
