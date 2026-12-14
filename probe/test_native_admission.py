"""Windows coordination checks. No global slot, live inventory or sensors."""

from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import uuid

import native_check as native
import machine_lease
import win32event


class Admission(unittest.TestCase):
    def setUp(self):
        self.slot = "Local\\AstralForge.test." + uuid.uuid4().hex
        self.enterContext(patch.object(machine_lease, "NAME", self.slot))

    def enter(self):
        with native.qualification_lease():
            pass

    def test_contention_and_release_after_interruption(self):
        with ThreadPoolExecutor(max_workers=1) as pool:
            with self.assertRaisesRegex(InterruptedError, "cancel"):
                with native.qualification_lease():
                    with self.assertRaises(BlockingIOError):
                        pool.submit(self.enter).result(timeout=3)
                    with self.assertRaises(BlockingIOError):
                        self.enter()
                    raise InterruptedError("cancel")
            pool.submit(self.enter).result(timeout=3)

    def test_existing_unowned_slot_is_reserved(self):
        handle = win32event.CreateMutex(None, False, self.slot)
        try:
            with self.assertRaises(BlockingIOError):
                self.enter()
        finally:
            handle.Close()
        self.enter()

    def test_denied_slot_records_interruption_without_opening_sensors(self):
        with (
            tempfile.TemporaryDirectory() as tmp,
            patch.object(native, "out", Path(tmp)),
            patch.object(native, "reserve_receipt"),
            patch.object(native, "ready") as preflight,
            patch.object(native, "Sentinel") as sensor,
            patch.object(machine_lease, "_acquire", side_effect=PermissionError),
            patch("sys.argv", ["native_check.py", "compare", "."]),
        ):
            with self.assertRaises(PermissionError):
                native.main()
            sensor.assert_not_called()
            preflight.assert_not_called()
            [receipt] = list(Path(tmp).glob("native-*/*.txt"))
            self.assertEqual(receipt.name, "interrupted.txt")
            self.assertEqual(receipt.read_text(), "compare PermissionError")

    def test_competing_observer_blocks_before_open(self):
        with patch.object(native, "Sentinel") as sensor:
            for name in [
                "HWiNFO64.EXE",
                "hwinfo32.exe",
                "HWiNFO.exe",
                "hardware-WATCH.exe",
            ]:
                with (
                    self.subTest(name=name),
                    patch.object(
                        native.win32ts,
                        "WTSEnumerateProcesses",
                        return_value=[(0, 0, name, None)],
                    ),
                ):
                    with self.assertRaisesRegex(InterruptedError, "Sensor session"):
                        native.Monitor()
            sensor.assert_not_called()

    def test_observer_appears_before_first_read(self):
        with (
            patch.object(native, "Sentinel") as sensor,
            patch.object(native.time, "sleep"),
            patch.object(
                native.win32ts,
                "WTSEnumerateProcesses",
                side_effect=[[], [(0, 0, "hardware-watch.exe", None)]],
            ),
        ):
            with self.assertRaisesRegex(InterruptedError, "Sensor session"):
                native.Monitor().begin()
            sensor.return_value.sample.assert_not_called()

    def test_enrollment_and_cleanup_use_a_private_job(self):
        import sys
        import win32job

        with patch.object(native, "CONTROLLER_JOB", self.slot + ".Job"):
            p = native.enrolled_process(
                [sys.executable, "-B", "-c", "import time; time.sleep(4)"],
                native.environment(),
            )
            try:
                stats = win32job.QueryInformationJobObject(
                    p.controller_job, win32job.JobObjectBasicAccountingInformation
                )
                self.assertEqual(stats["ActiveProcesses"], 1)
                with self.assertRaises(BlockingIOError):
                    native.controller_job(False)
            finally:
                if p.poll() is None:
                    p.kill()
                p.wait(timeout=5)
                with patch.object(native, "close_desktop"):
                    native.finish(p)
                p.stderr.close()
            native.controller_job(True).Close()
