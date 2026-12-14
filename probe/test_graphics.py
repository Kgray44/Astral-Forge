"""Supervisor failure paths, no ETW or workload in CI."""

from io import BytesIO
from contextlib import contextmanager, nullcontext
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import Mock, patch

import graphics as g
import graphics_smoke as smoke


class Supervisor(unittest.TestCase):
    def test_pair_is_provisional_until_cleanup_and_publication(self):
        runs = ["a" * 32, "b" * 32]
        for failure in ("sensor", "overlap", "release", "second-write", None):
            with self.subTest(failure=failure), tempfile.TemporaryDirectory() as tmp:
                base = Path(tmp)
                folders = [base / run for run in runs]

                def provisional():
                    for folder in folders:
                        self.assertFalse((folder / "complete.json").exists())

                @contextmanager
                def lease():
                    yield
                    provisional()
                    if failure == "release":
                        raise OSError("simulated release failure")

                @contextmanager
                def sensor():
                    yield object()
                    provisional()
                    if failure == "sensor":
                        raise RuntimeError("sensor cleanup")

                def trial(*args):
                    run = runs[len(g._owner.pending)]
                    folder = base / run
                    folder.mkdir()
                    g.write(folder / "start.json", {"complete": False, "run": run})
                    g._owner.pending[run] = dict(run=run, complete=True)
                    provisional()
                    return {}

                def final():
                    provisional()
                    if failure == "overlap":
                        raise InterruptedError("External sensor owner")

                write = g.write

                def publish(path, data):
                    if (
                        failure == "second-write"
                        and path == folders[1] / "complete.json"
                    ):
                        raise OSError("publication failed")
                    write(path, data)

                with (
                    patch.object(g.sys, "platform", "win32"),
                    patch.object(g, "CAPTURES", base),
                    patch.object(g, "qualification_lease", lease),
                    patch.object(g, "first_light_sensor", sensor),
                    patch.object(g, "check_trace_conflicts"),
                    patch.object(g, "write", publish),
                    patch.object(g, "reserve"),
                    patch.object(smoke, "check_idle"),
                    patch.object(smoke, "final_check", final),
                    patch.object(smoke.time, "sleep"),
                    patch.object(
                        smoke, "functional_budget", return_value=nullcontext()
                    ),
                    patch.object(smoke, "_trial", trial),
                    patch("builtins.print") as output,
                ):
                    args = Mock(wait=0, repeat=2)
                    if failure:
                        with self.assertRaises((OSError, RuntimeError)):
                            smoke.smoke(args)
                        output.assert_not_called()
                        for folder in folders:
                            receipt = json.loads(
                                (folder / "excluded.json").read_bytes()
                            )
                            self.assertEqual(receipt["runs"], runs)
                            self.assertEqual(
                                receipt["stage"],
                                {
                                    "sensor": "cleanup",
                                    "overlap": "final-check",
                                    "release": "lease-release",
                                    "second-write": "publication",
                                }[failure],
                            )
                            self.assertEqual(receipt["overlap"], failure == "overlap")
                            self.assertTrue((folder / "start.json").exists())
                            self.assertFalse((folder / "sequence.json").exists())
                            with self.assertRaises((ValueError, FileNotFoundError)):
                                g.completed(folder.name)
                        if failure != "second-write":
                            provisional()
                    else:
                        smoke.smoke(args)
                        self.assertEqual(output.call_count, 2)
                        for run in runs:
                            self.assertEqual(g.completed(run)[1]["sequenceRuns"], runs)
                        (folders[1] / "complete.json").write_bytes(b"{}")
                        with self.assertRaisesRegex(ValueError, "broken sequence"):
                            g.completed(runs[0])

    def test_low_level_lease_covers_sensor_lifetime(self):
        order = []

        @contextmanager
        def exclusive():
            order.append("enter")
            try:
                yield
            finally:
                order.append("leave")

        sensors = Mock()
        sensor = Mock(gpu=None)
        sensor.close.side_effect = lambda: order.append("close")
        sensors.Sentinel.side_effect = lambda: order.append("start") or sensor
        with (
            patch.object(g, "_owner", Mock(active=True)),
            patch.object(g, "check_sensor_owners"),
            patch.dict(g.sys.modules, {"sensors": sensors}),
            patch("machine_lease.low_level_lease", side_effect=BlockingIOError) as lock,
        ):
            with self.assertRaises(BlockingIOError), g.first_light_sensor():
                self.fail("competing owner")
            sensors.Sentinel.assert_not_called()
            lock.side_effect = exclusive
            with self.assertRaises(InterruptedError), g.first_light_sensor():
                raise InterruptedError()
            self.assertEqual(order, ["enter", "start", "close", "leave"])
            order.clear()
            sensors.Sentinel.side_effect = lambda: (
                order.append("start") or Mock(spec=["gpu", "query"])
            )
            sensors.pdh.CloseQuery.side_effect = lambda _: order.append("pdh")
            sensors.nv.nvmlShutdown.side_effect = lambda: order.append("nvml")
            with g.first_light_sensor():
                pass
            self.assertEqual(order, ["enter", "start", "pdh", "nvml", "leave"])

    @unittest.skipUnless(
        os.getenv("AF_TEST_BUDGET") == "1", "requires built Rust worker"
    )
    def test_real_budget_pipe_and_revocation(self):
        # No ETW, qualification mutex or physical sensor access. Only substitute
        # the outer lease state and deterministic capacity snapshots.
        worker = g.WORKER if os.name == "nt" else g.WORKER.with_suffix("")
        args = Mock(seconds=2, repeat=2)
        with (
            patch.object(g, "_owner", Mock(active=True)),
            patch.object(g, "ROOT", Mock(drive="C:")),
            patch.object(g, "WORKER", worker),
            patch.object(
                g.sp,
                "CREATE_NO_WINDOW",
                getattr(g.sp, "CREATE_NO_WINDOW", 0),
                create=True,
            ),
            patch.object(
                smoke.shutil, "disk_usage", return_value=Mock(free=32 << 30)
            ) as usage,
        ):
            with smoke.functional_budget(args) as check:
                check()
                check()
            with self.assertRaises((InterruptedError, RuntimeError)):
                with smoke.functional_budget(args) as check:
                    check()
                    usage.return_value.free = 30 << 30
                    check()
                    self.fail("Storage revocation must stop the controller")

    def test_one_lease_across_repetitions_and_sensor_conflict(self):
        args = Mock(repeat=2, wait=30)
        with (
            patch.object(g, "qualification_slot", return_value=nullcontext()) as lease,
            patch.object(
                smoke, "functional_budget", return_value=nullcontext("pulse")
            ) as budget,
            patch.object(
                g, "first_light_sensor", return_value=nullcontext("sensor")
            ) as sensor,
            patch.object(g, "reserve"),
            patch.object(
                g.psutil,
                "process_iter",
                return_value=[Mock(info={"name": "HWiNFO64.exe"})],
            ) as processes,
            patch.object(smoke.time, "monotonic", return_value=100),
            patch.object(smoke.time, "sleep"),
            patch.object(smoke, "_trial", return_value={}) as trial,
            patch("builtins.print"),
        ):
            for name in (
                "HWiNFO.exe",
                "HwInfo32.exe",
                "HWiNFO64.exe",
                "HARDWARE-watch.exe",
                "HWMonitor.exe",
                "HWMonitor64.exe",
                "MythCool.exe",
            ):
                processes.return_value = [Mock(info={"name": name})]
                with (
                    self.subTest(name=name),
                    self.assertRaisesRegex(InterruptedError, "External sensor"),
                ):
                    smoke.smoke(args)
            sensor.assert_not_called()
            budget.assert_not_called()
            lease.reset_mock()
            processes.return_value = []
            smoke.smoke(args)
            lease.assert_called_once()
            sensor.assert_called_once()
            budget.assert_called_once()
            self.assertEqual([c.args[2] for c in trial.call_args_list], [130, 100])
            self.assertTrue(all(c.args[3] == "pulse" for c in trial.call_args_list))
            trial.reset_mock()
            trial.side_effect = InterruptedError("user return")
            with self.assertRaisesRegex(InterruptedError, "user return"):
                smoke.smoke(args)
            trial.assert_called_once()

    def test_export_needs_completion_and_never_replaces_existing_file(self):
        with (
            tempfile.TemporaryDirectory() as tmp,
            patch.object(g, "CAPTURES", Path(tmp)),
            patch.object(g, "reserve"),
            patch.object(g, "encode_tape", return_value=b"verified") as encode,
        ):
            run = "e" * 32
            folder = Path(tmp) / run
            folder.mkdir()
            g.write(folder / "start.json", dict(run=run, complete=False))
            with self.assertRaises(FileNotFoundError):
                g.export_tape(run)
            encode.assert_not_called()
            g.write(folder / "complete.json", dict(run=run, complete=True))
            result = g.export_tape(run)
            self.assertEqual(g.export_tape(run), result)
            self.assertEqual(result["sha256"], g.digest(folder / "explorer.json"))
            encode.return_value = b"different"
            with self.assertRaisesRegex(ValueError, "differs"):
                g.export_tape(run)
            self.assertEqual((folder / "explorer.json").read_bytes(), b"verified")

    def test_no_rows_preserve_api_proof_and_release_lease(self):
        target = Mock(pid=42, ticks="1")
        target.name = "test.exe"
        args = Mock(
            seconds=2,
            display=None,
            render_adapter=None,
            v2=True,
            workload="test",
            pid=42,
            interval_ms=None,
        )
        surface = dict(pid=42, d3d9PresentOk=1, qpcIntervals=[["10", "11"]])

        def no_rows(_target, meta, _folder, _service):
            self.assertTrue(g._owner.active)
            meta["sessionObservation"] = dict(ownObserved=True, conflict=False)
            meta["consoleExitCode"] = 0
            raise RuntimeError("Unavailable")

        with (
            tempfile.TemporaryDirectory() as tmp,
            patch.object(g.sys, "platform", "win32"),
            patch.object(g, "CAPTURES", Path(tmp)),
            patch.object(g, "qualification_lease", return_value=nullcontext()),
            patch.object(g, "check_trace_conflicts") as check,
            patch.object(g, "digest", return_value=g.SHA),
            patch.object(g, "WORKER", Path(__file__)),
            patch.object(g, "inventory", return_value={"boot": "b"}),
            patch.object(g, "reserve"),
            patch.object(g.ct, "windll", Mock(), create=True),
            patch.object(g, "Target", return_value=target),
            patch.object(g, "run_trace", side_effect=no_rows),
        ):
            with (
                self.assertRaisesRegex(RuntimeError, "Unavailable"),
                g.qualification_slot(),
            ):
                g.capture_in_slot(args, cleanup=lambda: surface)
            self.assertFalse(g._owner.active)
            target.close.assert_called_once()
            self.assertEqual(check.call_count, 2)
            folder = next(Path(tmp).iterdir())
            self.assertFalse((folder / "complete.json").exists())
            failure = json.loads((folder / "incomplete.json").read_bytes())
            self.assertTrue(failure["traceReleased"])
            self.assertEqual(failure["reason"], "Unavailable")
            self.assertEqual(
                json.loads((folder / "surface.json").read_bytes()), surface
            )

    def test_lease_before_sensor_and_capture(self):
        with self.assertRaisesRegex(RuntimeError, "SlotRequired"):
            g.capture_in_slot(Mock(seconds=2))
        with (
            patch.object(g, "qualification_slot", side_effect=BlockingIOError),
            patch.object(smoke, "_smoke_in_slot") as start,
        ):
            with self.assertRaises(BlockingIOError):
                smoke.smoke(Mock())
            start.assert_not_called()

    def test_production_overlap_and_failures(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            surface = folder / "surface.json"
            g.write(
                surface,
                dict(
                    pid=42,
                    d3d9PresentOk=3,
                    controllerStopped=True,
                    otherStatus=0,
                    qpcIntervals=[["100", "101"], ["1100", "1101"], ["2100", "2101"]],
                ),
            )
            meta = dict(
                surfaceSha256=g.digest(surface),
                pid=42,
                qpcHz=1000,
                conditions=dict(v2=True, seconds=2),
            )

            def row(t, pid="42", gap=False, display=33):
                fields = dict(
                    ProcessID=pid,
                    PresentRuntime="D3D9",
                    FrameType="Application",
                    PresentMode="Composed: Flip",
                    SwapChainAddress="0x1",
                    CPUStartQPC=str(t),
                )
                return json.dumps(
                    dict(
                        body=dict(
                            gap=gap,
                            samples=[
                                dict(id=k, quality="Good", value=dict(Enumeration=v))
                                for k, v in fields.items()
                            ]
                            + [
                                dict(
                                    id="DisplayedTime",
                                    quality="Good",
                                    value=dict(Gauge=display),
                                )
                            ],
                        )
                    )
                )

            def verify(*rows):
                (folder / "events.jsonl").write_text("\n".join(["{}", *rows]))
                return smoke.verify_production(folder, meta)

            result = verify(row(110), row(1200), row(2050))
            self.assertEqual(result["rowsInProductionWindow"], 3)
            self.assertEqual(result["positiveDisplayIntervals"], 3)
            self.assertEqual(result["overlapUs"], 1940000)
            for bad in [
                row(1200, gap=True),
                row(1200, "43"),
                row(110),
                row(9999),
                row(220),
                row(1200, display=0),
            ]:
                with self.assertRaises(ValueError):
                    verify(row(110), bad)
            surface.write_bytes(b"{}")
            with self.assertRaisesRegex(ValueError, "mismatch"):
                verify(row(110), row(2000))

    def test_session_exclusion_and_incomplete_run(self):
        with patch.object(g.sp, "check_output") as sessions:
            for name in (b"AF-abcdef", b" AstralForge.Sentinel.T5"):
                sessions.return_value = name + b"    Trace   Running\r\n"
                with self.assertRaisesRegex(RuntimeError, "Conflict"):
                    g.check_trace_conflicts()
            sessions.return_value = b"AnotherSession    Trace   Running\r\n"
            g.check_trace_conflicts()
            sessions.return_value = (
                b"AF-Owned    Trace   Running\nOtherPresentMon  Trace Running"
            )
            self.assertEqual(
                g.trace_inventory("AF-owned"),
                dict(ownObserved=True, otherPresentMon=True, conflict=False),
            )
            self.assertTrue(g.trace_inventory("AF-other")["conflict"])
            sessions.return_value += b"\nAstralForge.Sentinel.T5  Trace Running"
            self.assertTrue(g.trace_inventory("AF-owned")["conflict"])
            sessions.side_effect = OSError("Query unavailable")
            with self.assertRaises(OSError):
                g.check_trace_conflicts()
        with (
            tempfile.TemporaryDirectory() as tmp,
            patch.object(g, "CAPTURES", Path(tmp)),
            patch.object(g, "replay") as replay,
        ):
            run = "a" * 32
            folder = Path(tmp) / run
            folder.mkdir()
            g.write(folder / "start.json", dict(run=run, complete=False))
            (folder / "events.jsonl").write_bytes(b"partial")
            with self.assertRaises(FileNotFoundError):
                g.compare([run])
            replay.assert_not_called()

    def test_preflight_wait_is_bounded_and_fails_closed(self):
        with (
            tempfile.TemporaryDirectory() as tmp,
            patch.object(g, "CAPTURES", Path(tmp)),
            patch.object(smoke, "check_idle"),
            patch.object(smoke.time, "monotonic", return_value=10),
            patch.object(smoke.time, "sleep") as sleep,
        ):
            smoke.await_admission(
                Mock(side_effect=["interactive", "thermal hold", None]), 12
            )
            self.assertEqual(sleep.call_count, 2)
            with self.assertRaisesRegex(InterruptedError, "contention"):
                smoke.await_admission(lambda: "contention", 10)
            with self.assertRaisesRegex(InterruptedError, "sensor loss"):
                smoke.await_admission(
                    Mock(side_effect=InterruptedError("sensor loss")), 20
                )
            (Path(tmp) / "STOP").touch()
            with self.assertRaisesRegex(InterruptedError, "Cancelled"):
                smoke.await_admission(lambda: None, 20)
            self.assertEqual(sleep.call_count, 2)

    def test_target_and_session_flags(self):
        args = g.flags(73, "AF-example", 4, False)
        self.assertEqual(args[args.index("--process_id") + 1], "73")
        self.assertEqual(args[args.index("--timed") + 1], "4")
        self.assertIn("--terminate_after_timed", args)
        self.assertIn("--output_stdout", args)
        self.assertIn("--qpc_time", args)
        for flag in [
            "--stop_existing_session",
            "--restart_as_admin",
            "--terminate_existing_session",
            "--exclude_dropped",
        ]:
            self.assertNotIn(flag, args)
        self.assertIn("--v2_metrics", g.flags(73, "AF-example", 4, True))

    def test_diagnostics(self):
        self.assertEqual(g.fault(b"access denied"), "Denied")
        self.assertNotEqual(
            g.fault(
                b"warning: PresentMon requires elevated privilege in order to query processes"
            ),
            "Denied",
        )
        self.assertEqual(g.fault(b"events lost"), "PossibleEventLoss")
        self.assertEqual(g.fault(b"already exists"), "Conflict")
        limited = bytearray()
        g.drain(BytesIO(b"x" * 100000), limited, 120)
        self.assertEqual(len(limited), 120)

    def test_target_disappears_and_reader_reaped(self):
        pm, worker = Mock(), Mock()
        for child in (pm, worker):
            child.stdout = BytesIO()
            child.stderr = BytesIO()
            child.poll.return_value = None
        target = Mock(pid=42, ticks="1000")
        target.alive.return_value = False
        meta = dict(
            boot="1",
            run="2",
            qpcHz=1000,
            conditions=dict(seconds=2, refreshHz=None, v2=False),
        )
        with (
            tempfile.TemporaryDirectory() as tmp,
            patch.object(g, "CAPTURES", Path(tmp)),
            patch.object(g.sp, "Popen", side_effect=[pm, worker]),
            patch.object(g.sp, "CREATE_NEW_PROCESS_GROUP", 512, create=True),
            patch.object(g.signal, "CTRL_BREAK_EVENT", 1, create=True),
        ):
            with self.assertRaises(ProcessLookupError):
                g.run_trace(target, meta, Path(tmp))
        pm.send_signal.assert_called_once()
        pm.wait.assert_called_once()
        worker.kill.assert_called_once()
        worker.wait.assert_called_once()

    def test_compare_conditions_and_corruption(self):
        with (
            tempfile.TemporaryDirectory() as tmp,
            patch.object(g, "CAPTURES", Path(tmp)),
        ):
            ids = [str(i) * 32 for i in range(1, 4)]
            for i, run in enumerate(ids):
                folder = Path(tmp) / run
                folder.mkdir()
                g.write(
                    folder / "complete.json",
                    dict(
                        run=run,
                        environment={"ac": i != 2},
                        conditions={},
                        application="test",
                        consoleSha256="x",
                        readerSha256="y",
                        complete=True,
                        sha256="bad",
                    ),
                )
            with self.assertRaises(FileNotFoundError):
                g.compare(ids[:1])
            (Path(tmp) / ids[0] / "events.jsonl").write_bytes(b"damaged")
            with self.assertRaises(ValueError):
                g.compare(ids[:1])
            row = dict(
                mean_fps=60,
                p99_ms=16,
                low_1_fps=None,
                low_01_fps=None,
                pacing_cv=0,
                episodes_per_min=0,
            )
            with patch.object(
                g,
                "replay",
                side_effect=[
                    {str(i): {"presented": dict(row, mean_fps=60 + i)}}
                    for i in range(3)
                ],
            ):
                results = g.compare(ids)
            self.assertEqual(results[1]["deltaVsFirst"]["presented"]["mean_fps"], 1)
            self.assertEqual(results[2]["differences"], ["environment"])
            self.assertNotIn("deltaVsFirst", results[2])
            with self.assertRaises(ValueError):
                g.compare(["../unrelated"])

    def test_early_successful_exit_is_incomplete(self):
        pm, worker = Mock(returncode=0), Mock(returncode=0)
        for child in (pm, worker):
            child.stdout = BytesIO(b"{}")
            child.stderr = BytesIO()
            child.poll.return_value = 0
        target = Mock(pid=42, ticks="1000")
        target.alive.return_value = True
        meta = dict(
            boot="1",
            run="2",
            qpcHz=1000,
            conditions=dict(seconds=2, refreshHz=None, v2=False),
        )
        with (
            tempfile.TemporaryDirectory() as tmp,
            patch.object(g, "CAPTURES", Path(tmp)),
            patch.object(g.sp, "Popen", side_effect=[pm, worker]),
            patch.object(g.sp, "CREATE_NEW_PROCESS_GROUP", 512, create=True),
        ):
            with self.assertRaisesRegex(RuntimeError, "ShortCapture"):
                g.run_trace(target, meta, Path(tmp))

    def test_wrong_lifetime_or_run_cannot_replay(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            events = folder / "events.jsonl"
            events.write_bytes(
                b'{"version":1,"body":{"devices":[{"anchor":{"Task":{"boot":"b","id":42,"creation_ticks":"1"}}}]}}\n{"version":1,"body":{"stamp":{"run":"r"}}}\n'
            )
            for birth, run in [("2", "r"), ("1", "other")]:
                meta = dict(
                    complete=True,
                    sha256=g.digest(events),
                    boot="b",
                    pid=42,
                    creationTicks=birth,
                    run=run,
                )
                with self.assertRaisesRegex(ValueError, "Mismatched task or run"):
                    g.replay(folder, meta)

    def test_limits(self):
        with self.assertRaises(ValueError):
            g.capture(Mock(seconds=0))
        with self.assertRaises(ValueError):
            g.capture(Mock(seconds=61))
        with self.assertRaises(ValueError):
            g.compare(["a" * 32] * 17)
