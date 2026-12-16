"""Real closed events and real reader. No console, app, ETW or sensor access."""

from contextlib import contextmanager
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

import graphics as g
from graphics_pacing import Study


@unittest.skipUnless(os.environ.get("AF_PACING_CONTRACT") == "1", "hosted contract")
class Contract(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        tmp = tempfile.TemporaryDirectory()
        cls.addClassCleanup(tmp.cleanup)
        cls.raw = Path(tmp.name).resolve() / "raw"
        cls.worker = g.WORKER if os.name == "nt" else g.WORKER.with_suffix("")
        subprocess.run(
            ["cargo", "test", "--locked", "--manifest-path", "crates/graphics/Cargo.toml",
             "--test", "pacing", "--", "--ignored", "--exact", "raw_pacing_events_for_python"],
            cwd=g.ROOT, env=dict(os.environ, AF_PACING_RAW=str(cls.raw)),
            check=True, timeout=120,
        )
        if len(list(cls.raw.iterdir())) != 6 or not cls.worker.is_file():
            raise AssertionError("Missing raw streams or worker")

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.base = Path(tmp.name).resolve()
        console = self.base / "unused"
        console.write_bytes(b"placeholder")
        self.held = False
        self.entries = 0
        self.releases = 0
        self.fault = None
        self.current = []
        digest = g.digest
        write = g.write

        def checked_write(path, data):
            if path.name in ("complete.json", "sequence.json", "arm.json", "pacing.json"):
                self.assertFalse(self.held)
                self.assertEqual(self.entries, self.releases)
            if self.fault == "publication" and len(self.current) == 2 and path == self.current[-1] / "sequence.json":
                raise OSError("late publication")
            write(path, data)
            if self.fault == "final-flush" and path.name == "pacing.pending":
                raise OSError("late index flush")

        def frequency(arg):
            arg._obj.value = 1000
            return 1

        clock = Mock()
        clock.kernel32.QueryPerformanceFrequency.side_effect = frequency
        self.enterContext(patch.object(g.ct, "windll", clock, create=True))
        self.enterContext(patch.object(g.sys, "platform", "win32"))
        self.enterContext(patch.multiple(
            g, CAPTURES=self.base, CONSOLE=console, WORKER=self.worker,
            digest=lambda path, *a: g.SHA if path == console else digest(path, *a),
            write=checked_write, qualification_lease=self.lease, reserve=Mock(),
            check_trace_conflicts=Mock(), run_trace=self.closed_stream,
            inventory=self.inventory,
            Target=lambda pid: SimpleNamespace(pid=pid, ticks=str(pid), name="scene.exe", close=Mock()),
        ))
        self.study = Study()

    @contextmanager
    def lease(self):
        self.assertFalse(self.held)
        self.held = True
        self.entries += 1
        try:
            yield
            self.provisional()
            if self.fault == "release":
                raise OSError("release")
        finally:
            self.held = False
            self.releases += 1

    def provisional(self):
        for folder in self.current:
            for name in ("complete.json", "sequence.json", "arm.json"):
                self.assertFalse((folder / name).exists())

    def inventory(self):
        env = dict(boot="fixture", displays=[dict(hz=165)])
        if self.fault != "missing-ac":
            env["ac"] = self.fault != "battery"
        return env

    def closed_stream(self, target, meta, folder, service):
        self.assertTrue(self.held)
        self.current.append(folder)
        self.provisional()
        path = folder / "events.jsonl"
        shutil.copyfile(self.raw / meta["run"], path)
        meta.update(consoleExitCode=0, sessionObservation=dict(
            ownObserved=self.fault != "ownership", conflict=False,
        ))
        if self.fault != "missing-competitor-check":
            meta["sessionObservation"]["otherPresentMon"] = self.fault == "competing-console"
        # No live stats. Compute the control summary using the built worker.
        return g.replay(folder, dict(meta, complete=True, sha256=g.digest(path)))

    def final_check(self):
        self.assertTrue(self.held)
        self.provisional()
        return dict(cleanupVerified=self.fault != "cleanup", busyQpc=[])

    def pair(self, index):
        self.current = []
        with self.study.pair(f"{10 + index:032x}", final_check=self.final_check) as arm:
            for j, phase in enumerate(((0, 1), (1, 0), (0, 1))[index]):
                k = index * 2 + j
                pid = 100 + k
                args = SimpleNamespace(pid=pid, seconds=22, v2=True, interval_ms=1000,
                                       display=0, render_adapter=None, workload="orbit")
                with patch.object(g.uuid, "uuid4", return_value=SimpleNamespace(hex=f"{pid:032x}")):
                    g.capture_in_slot(args)
                if self.fault == "cancel":
                    raise InterruptedError("Cancelled")
                pre = 1000 + k * 40000
                start = pre + 12000
                source = {"callback": "requestAnimationFrame", "relabel": "renderer-submission"}
                arm(
                    phase=phase, pid=pid, creation_ticks=str(pid), chain="0xA",
                    package_sha256=f"{phase + 1:064x}", setup_sha256="c" * 64,
                    window_qpc=[pre, pre + 1000, start, start + 20000, start + 22000],
                    scene_qpc=list(range(start - 500, start + 20501, 50)),
                    scene_source=source.get(self.fault, "synthetic-submission"),
                    admitted=True, isolated=True, foreground=True, cleanup_verified=True,
                    presenting_owner_verified=self.fault != "owner",
                )
        self.assertEqual(len(self.current), 2)
        self.assertFalse((self.study.root / "pacing.json").exists())
        for folder in self.current:
            manifest = folder / "complete.json"
            self.assertEqual(json.loads(manifest.read_bytes())["sequenceRuns"], [folder.name])
            self.assertEqual(json.loads((folder / "sequence.json").read_bytes()),
                             {folder.name: g.digest(manifest)})

    def read(self, marker):
        return subprocess.run([self.worker, "pacing", marker], capture_output=True, timeout=30)

    def test_closed_python_to_rust(self):
        for i in range(3):
            self.pair(i)
        self.assertEqual((self.entries, self.releases), (3, 3))
        marker = self.study.finish(late_busy_qpc=[])
        result = self.read(marker)
        self.assertEqual(result.returncode, 0, result.stderr)
        report = json.loads(result.stdout)
        self.assertIs(report["synthetic"], True)
        self.assertEqual([p["order"] for p in report["pairs"]], ["AB", "BA", "AB"])
        self.assertEqual(report["phase1MinusPhase0"]["displayP95Ms"]["pairs"], [-10] * 3)
        for pair in report["pairs"]:
            self.assertEqual(pair["phase0"]["rows"], 400)
            self.assertEqual(pair["phase1"]["rows"], 500)
        original = marker.read_bytes()
        marker.write_text(json.dumps(dict(json.loads(original), synthetic=False)), encoding="utf8")
        failed = self.read(marker)
        self.assertNotEqual(failed.returncode, 0)
        self.assertFalse(failed.stdout)
        marker.write_bytes(original)
        g.write(self.current[-1] / "excluded.json", {})
        failed = self.read(marker)
        self.assertNotEqual(failed.returncode, 0)
        self.assertFalse(failed.stdout)

    def test_final_storage_failure_keeps_valid_bytes_provisional(self):
        for i in range(3):
            self.pair(i)
        self.fault = "final-flush"
        with self.assertRaises(OSError):
            self.study.finish(late_busy_qpc=[])
        staged = self.study.root / "pacing.pending"
        self.assertIs(json.loads(staged.read_bytes())["synthetic"], True)
        self.assertFalse((self.study.root / "pacing.json").exists())
        failed = self.read(staged)
        self.assertNotEqual(failed.returncode, 0)
        self.assertFalse(failed.stdout)

    def test_late_overlap_invalidates_first_pair(self):
        for i in range(3):
            self.pair(i)
        with self.assertRaises(ValueError):
            self.study.finish(late_busy_qpc=[[2000, 3000]])
        self.assertFalse((self.study.root / "pacing.json").exists())
        with self.assertRaises(ValueError):
            self.study.finish(late_busy_qpc=[])

    def test_failures_never_publish_a_study(self):
        for self.fault in ("cancel", "release", "cleanup", "ownership", "owner",
                           "callback", "relabel", "publication", "battery", "missing-ac",
                           "competing-console", "missing-competitor-check"):
            with self.subTest(fault=self.fault):
                self.study = Study()
                with self.assertRaises((ValueError, OSError)):
                    self.pair(0)
                self.assertFalse(self.held)
                self.assertTrue(self.current)
                for folder in self.current:
                    self.assertTrue((folder / "excluded.json").exists())
                self.assertFalse((self.study.root / "pacing.json").exists())
                with self.assertRaises(ValueError):
                    self.pair(0)
