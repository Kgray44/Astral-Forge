"""Replay a synthetic comparison while the pinned T10 controller is closing.

Exercise the actual writer and offline reader together. No desktop, sensor, OS
inventory, workload, private recordings or machine-wide lease is used.
"""

from contextlib import chdir, contextmanager, redirect_stdout
import importlib.util
import io
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch


ROOT = Path(__file__).resolve().parents[1]


def load_pinned(name):
    revision = json.loads((ROOT / "qualification/stack/revisions.json").read_bytes())[
        "fusion"
    ]
    source = f"{revision}:probe/{name}.py"

    def read(kind):
        return subprocess.check_output(
            ["git", "--no-replace-objects", "cat-file", kind, source], cwd=ROOT
        )

    if not 0 < int(read("-s")) <= 128 * 1024:
        raise ValueError("unexpected controller input")
    path = Path.cwd() / (name + ".py")
    path.write_bytes(read("blob"))
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class Publication(unittest.TestCase):
    def setUp(self):
        folder = self.enterContext(tempfile.TemporaryDirectory())
        self.enterContext(chdir(folder))
        self.enterContext(redirect_stdout(io.StringIO()))
        self.enterContext(
            patch.object(sys, "argv", ["native_check.py", "compare", "."])
        )
        self.reader = load_pinned("native_pairs")
        dependencies = {
            key: Mock()
            for key in (
                "lab",
                "observe",
                "machine_lease",
                "win32con",
                "win32gui",
                "win32process",
                "win32ts",
            )
        }
        self.enterContext(
            patch.dict(
                sys.modules,
                dependencies,
                native_pairs=self.reader,
                sensor_owners=load_pinned("sensor_owners"),
            )
        )
        self.controller = load_pinned("native_check")

    def test_complete_only_after_clean_release(self):
        for edge in (
            "cancel",
            "sensor",
            "overlap",
            "inner",
            "outer",
            "rename",
            "clean",
        ):
            with self.subTest(edge=edge):
                self.attempt(edge)

    def attempt(self, edge):
        native = self.controller
        held = []
        attempt = None

        def check(complete=False):
            result = self.reader.replay(attempt)
            # There is an unambiguous numerical match even on a failed run.
            self.assertEqual(result["pairs"], 1)
            self.assertEqual(result["metrics"]["busy"]["count"], 1)
            self.assertIs(result["comparison_completed"], complete)

        def exercise(args, prefix, monitor):
            nonlocal attempt
            attempt = prefix
            self.assertEqual(held, ["outer", "inner"])
            frames = [
                dict(
                    version=1,
                    run=1,
                    seq=i,
                    mono=i * 1000,
                    utc=i * 1000,
                    gap=i == 1,
                    metrics={"busy": dict(unit="%", value=5, quality="Measured")},
                )
                for i in (1, 2)
            ]
            (prefix / "native.jsonl").write_text("\n".join(map(json.dumps, frames)))
            (prefix / "reference.jsonl").write_text('{"t":2,"busy":5}')
            check()
            if edge == "cancel":
                raise KeyboardInterrupt

        @contextmanager
        def lease(name):
            held.append(name)
            try:
                yield
                sensor.close.assert_called_once()
                check()
                self.assertEqual((attempt / "pending.txt").exists(), name == "outer")
                if edge == name:
                    raise OSError("release")
            finally:
                self.assertEqual(held.pop(), name)

        rename = Path.rename

        def publish(path, target):
            self.assertFalse(held)
            check()
            if edge == "rename":
                raise OSError("final rename")
            return rename(path, target)

        with (
            patch.object(native, "qualification_lease", lambda: lease("outer")),
            patch.object(native, "low_level_lease", lambda: lease("inner")),
            patch.object(native, "reserve_receipt"),
            patch.object(native, "ready"),
            patch.object(native, "Monitor") as monitor,
            patch.object(native, "exercise", exercise),
            patch.object(Path, "rename", publish),
        ):
            sensor = monitor.return_value.sensor
            if edge == "sensor":
                sensor.close.side_effect = OSError("close")
            native.win32ts.WTSEnumerateProcesses.return_value = (
                [(1, 2, "Hardware-Watch.exe", None)] if edge == "overlap" else []
            )
            if edge == "clean":
                native.main()
            elif edge == "cancel":
                with self.assertRaises(KeyboardInterrupt):
                    native.main()
            else:
                reason = {
                    "sensor": "close",
                    "inner": "release",
                    "outer": "release",
                    "overlap": "Sensor session in use",
                    "rename": "final rename",
                }
                with self.assertRaisesRegex(OSError, reason[edge]):
                    native.main()
            sensor.close.assert_called_once()
        self.assertFalse(held)
        self.assertEqual(
            (attempt / "pending.txt").exists(), edge in ("outer", "rename")
        )
        self.assertEqual((attempt / "interrupted.txt").exists(), edge != "clean")
        self.assertEqual((attempt / "complete.txt").exists(), edge == "clean")
        check(edge == "clean")
