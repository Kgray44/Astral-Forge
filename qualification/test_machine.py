"""Real Windows process tests in a private name. No physical slot or live provider."""

from pathlib import Path
import importlib.util
import os
import subprocess
import sys
import unittest
from unittest.mock import patch

MODULE = Path(__file__).resolve().parents[1] / "probe" / "machine_lease.py"
spec = importlib.util.spec_from_file_location("machine_lease", MODULE)
lease = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lease)


@unittest.skipUnless(os.name == "nt", "Windows named object")
class MachineAdmission(unittest.TestCase):
    def test_stability_guard(self):
        subprocess.run(
            [
                "powershell.exe", "-NoProfile", "-NonInteractive", "-File",
                str(Path(__file__).with_name("test_stability.ps1")),
            ],
            creationflags=subprocess.CREATE_NO_WINDOW,
            timeout=15,
            check=True,
        )

    def test_sensor_exclusion_keeps_outer_owner(self):
        # Use private names for both resources, including the child contender.
        self.assertEqual(lease.LOW_LEVEL_NAME, r"Global\AstralForge.LowLevel.v1")
        outer = lease.NAME + ".Test.Python." + str(os.getpid())
        sensor = outer + ".Sensor"
        with (
            patch.object(lease, "NAME", outer),
            patch.object(lease, "LOW_LEVEL_NAME", sensor),
        ):
            with lease.qualification_lease():
                with lease._acquire(sensor):
                    with self.assertRaises(BlockingIOError), lease.low_level_lease():
                        self.fail("sensor already owned")
                with lease.low_level_lease():
                    self.assertEqual(self.child(sensor), 17)
                    self.assertEqual(self.child(outer), 17)
                self.assertEqual(self.child(sensor), 18)
                self.assertEqual(self.child(outer), 17)
        self.assertEqual(self.child(outer), 18)

    @staticmethod
    def child(name):
        result = subprocess.run(
            [sys.executable, "-B", str(Path(__file__).resolve()), name],
            creationflags=subprocess.CREATE_NO_WINDOW,
            timeout=10,
            check=False,
        )
        return result.returncode

    def test_independent_controllers(self):
        name = lease.NAME + ".Test.Python." + str(os.getpid())

        with lease._acquire(name):
            with self.assertRaises(BlockingIOError), lease._acquire(name):
                self.fail("recursive admission")
            self.assertEqual(self.child(name), 17)
        self.assertEqual(self.child(name), 18)
        with self.assertRaisesRegex(RuntimeError, "provider"), lease._acquire(name):
            raise RuntimeError("provider")
        with lease._acquire(name):
            self.assertEqual(self.child(name), 17)


if __name__ == "__main__":
    if len(sys.argv) != 2 or not sys.argv[1].startswith(lease.NAME + ".Test.Python."):
        raise SystemExit(2)
    try:
        with lease._acquire(sys.argv[1]):
            os._exit(18)  # Exercise automatic kernel cleanup of this test child only.
    except BlockingIOError:
        raise SystemExit(17)
