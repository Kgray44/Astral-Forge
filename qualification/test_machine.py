"""Real Windows process tests in a private name. No physical slot or live provider."""

from pathlib import Path
import importlib.util
import os
import subprocess
import sys
import unittest

MODULE = Path(__file__).resolve().parents[1] / "probe" / "machine_lease.py"
spec = importlib.util.spec_from_file_location("machine_lease", MODULE)
lease = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lease)


@unittest.skipUnless(os.name == "nt", "Windows named object")
class MachineAdmission(unittest.TestCase):
    def test_independent_controllers(self):
        name = lease.NAME + ".Test.Python." + str(os.getpid())

        def child():
            result = subprocess.run(
                [sys.executable, "-B", str(Path(__file__).resolve()), name],
                creationflags=subprocess.CREATE_NO_WINDOW,
                timeout=10,
                check=False,
            )
            return result.returncode

        with lease._acquire(name):
            with self.assertRaises(BlockingIOError), lease._acquire(name):
                self.fail("recursive admission")
            self.assertEqual(child(), 17)
        self.assertEqual(child(), 18)
        with self.assertRaisesRegex(RuntimeError, "provider"), lease._acquire(name):
            raise RuntimeError("provider")
        with lease._acquire(name):
            self.assertEqual(child(), 17)


if __name__ == "__main__":
    if len(sys.argv) != 2 or not sys.argv[1].startswith(lease.NAME + ".Test.Python."):
        raise SystemExit(2)
    try:
        with lease._acquire(sys.argv[1]):
            os._exit(18)  # Exercise automatic kernel cleanup of this test child only.
    except BlockingIOError:
        raise SystemExit(17)
