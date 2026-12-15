"""Standalone controller lifecycle. No OS probes, real locks, sensors or workers."""

from contextlib import chdir, contextmanager
import importlib.util
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch


def load_probe(name):
    path = Path(__file__).resolve().parents[1] / "probe" / (name + ".py")
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class FirstLight(unittest.TestCase):
    def setUp(self):
        tmp = self.enterContext(tempfile.TemporaryDirectory())
        self.enterContext(chdir(tmp))
        # Clearing/restoring the entire process environment on Windows removes
        # inherited empty Git config entries. Only the mocked lab needs this path.
        self.enterContext(
            patch.object(os, "environ", dict(os.environ, LOCALAPPDATA=tmp))
        )
        self.enterContext(patch("site.addsitedir"))
        self.enterContext(patch("time.time_ns", return_value=12345))
        self.leases = load_probe("machine_lease")
        self.held = []
        self.enterContext(patch.object(self.leases, "_acquire", self.acquire))
        fake = {
            name: Mock()
            for name in (
                "pynvml",
                "psutil",
                "win32api",
                "win32evtlog",
                "win32pdh",
                "win32ts",
            )
        }
        self.enterContext(patch.dict(sys.modules, fake, machine_lease=self.leases))
        sys.modules["sensor_owners"] = load_probe("sensor_owners")
        self.sensors = sys.modules["sensors"] = load_probe("sensors")
        self.lab = load_probe("lab")
        self.assertIs(self.lab.Sentinel, self.sensors.Sentinel)
        self.reserve = self.enterContext(patch.object(self.lab.subprocess, "run"))
        self.enterContext(patch.object(self.lab.time, "sleep"))
        self.worker = self.enterContext(patch.object(self.lab.mp, "Process"))
        self.inventory = fake["win32ts"].WTSEnumerateProcesses
        self.inventory.return_value = []
        self.nv = fake["pynvml"]
        self.pdh = fake["win32pdh"]
        self.pdh.EnumObjectItems.return_value = ([], [])
        self.enterContext(patch.object(self.lab.Sentinel, "totals", return_value=None))
        self.nv.nvmlShutdown.side_effect = self.check_locks
        self.pdh.CloseQuery.side_effect = self.check_locks

    def check_locks(self, *args):
        self.assertEqual(self.held, [self.leases.NAME, self.leases.LOW_LEVEL_NAME])

    @contextmanager
    def acquire(self, name):
        if name in self.held:
            raise BlockingIOError
        self.held.append(name)
        try:
            yield
        finally:
            self.assertEqual(self.held.pop(), name)

    def tearDown(self):
        self.assertFalse(self.held)
        self.worker.assert_not_called()

    def test_busy_outer_owner_precedes_storage_and_activation(self):
        with self.leases.qualification_lease(), self.assertRaises(BlockingIOError):
            self.lab.run(["idle"])
        self.reserve.assert_not_called()
        self.nv.nvmlInit.assert_not_called()
        self.assertFalse(Path("captures").exists())

    def test_same_clock_separate_interrupted_files(self):
        for _ in range(2):
            with self.leases.low_level_lease(), self.assertRaises(BlockingIOError):
                self.lab.run(["idle"])
            with self.assertRaises(InterruptedError), self.lab.recording("cost"):
                raise InterruptedError("fixture")
        self.nv.nvmlInit.assert_not_called()
        for kind in ("lab", "cost"):
            files = list(Path("captures").glob(kind + "-*.jsonl"))
            self.assertEqual(len(files), 2)
            for file in files:
                self.assertIs(json.loads(file.read_bytes())["complete"], False)

    def test_external_engine_and_mid_session_conflict(self):
        engine = [(1, 2, "HWiNFO64.EXE", None)]
        self.inventory.side_effect = [engine, [], engine]
        with self.assertRaises(InterruptedError):
            self.lab.run(["idle"])
        self.nv.nvmlInit.assert_not_called()
        with self.assertRaises(InterruptedError):
            self.lab.run(["idle"])
        self.pdh.CollectQueryData.assert_called_once()
        self.pdh.CloseQuery.assert_called_once()
        self.nv.nvmlShutdown.assert_called_once()

    def test_all_conflicting_engines_refused_before_sensor_open(self):
        for name in (
            "HWiNFO.exe",
            "HWiNFO32.exe",
            "HWiNFO64.exe",
            "Hardware-WATCH.exe",
            "HWMonitor.exe",
            "HWMonitor64.exe",
            "MythCool.exe",
        ):
            self.inventory.return_value = [(1, 2, name, None)]
            with self.subTest(name=name), self.assertRaises(InterruptedError):
                with self.leases.qualification_lease(), self.sensors.reference_sensor():
                    self.fail("external owner")
        self.nv.nvmlInit.assert_not_called()
        self.pdh.OpenQuery.assert_not_called()

    def test_partial_initialization_releases_sensor_before_leases(self):
        self.pdh.CollectQueryData.side_effect = OSError
        with self.assertRaises(OSError):
            self.lab.run(["idle"])
        self.pdh.CloseQuery.assert_called_once()
        self.nv.nvmlShutdown.assert_called_once()
