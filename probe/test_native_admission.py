"""Windows coordination checks. No global slot, live inventory or sensors."""

from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import Mock, patch
import uuid

import native_check as native
import native_display
import machine_lease
import win32event


class Admission(unittest.TestCase):
    def setUp(self):
        self.slot = "Local\\AstralForge.test." + uuid.uuid4().hex
        self.enterContext(patch.object(machine_lease, "NAME", self.slot))
        self.enterContext(
            patch.object(machine_lease, "LOW_LEVEL_NAME", self.slot + ".Sensors")
        )

    def test_design_viewer_uses_separate_bounded_worker(self):
        with tempfile.TemporaryDirectory() as tmp:
            captures = Path(tmp) / "captures"
            captures.mkdir()
            source = captures / "private file.jsonl"
            source.write_text('{"version":1,"metrics":{"free":{}}}\n')
            with (
                patch.object(native_display, "out", captures),
                patch.object(native_display, "reserve_receipt"),
                patch.object(native_display, "ready"),
                patch.object(native, "check_sensor_owner"),
                patch.object(native, "Monitor") as live,
                patch.object(native, "low_level_lease") as sensor_slot,
                patch.object(native_display, "DesignMonitor") as monitor,
                patch.object(native_display, "enrolled_collector") as enroll,
                patch("sys.argv", ["native_display.py", str(source), "--film"]),
                patch("os.getcwd", return_value=tmp),
            ):
                child = enroll.return_value.__enter__.return_value
                child.wait.side_effect = [native.psutil.TimeoutExpired(0.7), 0]
                native_display.main()
                child.wait.side_effect = None
                command = enroll.call_args.args[0]
                self.assertEqual(command[-3:-1], [str(source), "1"])
                self.assertTrue(enroll.call_args.kwargs["walkthrough"])
                attempt = Path(command[-1])
                self.assertTrue(attempt.name.startswith("design-"))
                self.assertEqual((attempt / "complete.txt").read_text(), "design")
                self.assertEqual(child.wait.call_count, 2)
                child.wait.assert_called_with(timeout=0.7)
                live.assert_not_called()
                sensor_slot.assert_not_called()
                self.assertGreaterEqual(monitor.return_value.verify.call_count, 3)
                child.wait.return_value = 1
                with self.assertRaisesRegex(InterruptedError, "did not finish"):
                    native_display.main()
                self.assertEqual(len(list(captures.glob("design-*/complete.txt"))), 1)

    def test_offline_denial_never_allocates_or_publishes_a_success(self):
        @contextmanager
        def failed_release():
            yield
            raise InterruptedError("release")

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "captures"
            root.mkdir()
            with (
                patch.object(native_display, "out", root),
                patch.object(native_display, "recording"),
                patch.object(native_display, "qualification_lease") as lease,
                patch.object(native_display, "reserve_receipt") as reserve,
                patch.object(native_display, "ready"),
                patch.object(native_display, "DesignMonitor"),
                patch.object(native_display, "exercise") as worker,
                patch("sys.argv", ["native_display.py", "unused.jsonl"]),
            ):
                lease.side_effect = BlockingIOError("busy")
                with self.assertRaises(BlockingIOError):
                    native_display.main()
                self.assertEqual(list(root.iterdir()), [])
                reserve.assert_not_called()
                worker.assert_not_called()
                lease.side_effect = failed_release
                with self.assertRaisesRegex(InterruptedError, "release"):
                    native_display.main()
                worker.assert_called_once()
                self.assertEqual(len(list(root.glob("design-*"))), 1)
                self.assertFalse(list(root.glob("design-*/complete.txt")))

    def test_design_rejects_unknown_or_external_inputs(self):
        with tempfile.TemporaryDirectory() as tmp, patch("os.getcwd", return_value=tmp):
            root = Path(tmp) / "captures"
            root.mkdir()
            source = root / "test.jsonl"
            for value in [[], {"version": 2}, {"version": 1, "metrics": {}}]:
                source.write_text(json.dumps(value))
                with self.assertRaises(ValueError):
                    native_display.recording(source)
            outside = root.parent / "test.jsonl"
            outside.write_text('{"version":1,"metrics":{"free":{}}}')
            with self.assertRaisesRegex(ValueError, "private recording"):
                native_display.recording(outside)

    def test_design_monitor_uses_system_protections_without_thermal_zone(self):
        with (
            patch.object(native_display, "check_host") as host,
            patch.object(native_display, "competing", return_value=False),
            patch.object(native.psutil, "sensors_battery") as battery,
            patch.object(native.psutil, "virtual_memory") as ram,
            patch.object(native, "Sentinel") as sensors,
        ):
            monitor = native_display.DesignMonitor()
            ram.return_value.available = 8192 << 20
            battery.return_value.power_plugged = True
            monitor.verify()
            battery.return_value.power_plugged = False
            with self.assertRaisesRegex(InterruptedError, "power"):
                monitor.verify()
            battery.return_value.percent = 20
            with self.assertRaisesRegex(InterruptedError, "battery"):
                native_display.DesignMonitor().verify()
            battery.return_value.power_plugged = True
            ram.return_value.available = 6143 << 20
            with self.assertRaisesRegex(InterruptedError, "memory"):
                monitor.verify()
            host.side_effect = InterruptedError("hardware event")
            with self.assertRaisesRegex(InterruptedError, "hardware event"):
                monitor.verify()
            sensors.assert_not_called()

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

    def test_denied_slot_stops_before_reserve_paths_and_sensors(self):
        with (
            tempfile.TemporaryDirectory() as tmp,
            patch.object(native, "out", Path(tmp)),
            patch.object(native, "reserve_receipt") as reserve,
            patch.object(native, "ready") as preflight,
            patch.object(native, "Sentinel") as sensor,
            patch.object(machine_lease, "_acquire", side_effect=PermissionError),
            patch("sys.argv", ["native_check.py", "compare", "."]),
        ):
            with self.assertRaises(PermissionError):
                native.main()
            sensor.assert_not_called()
            preflight.assert_not_called()
            reserve.assert_not_called()
            self.assertEqual(list(Path(tmp).iterdir()), [])

    def test_nested_denial_and_shutdown_under_both_leases(self):
        def assert_held():
            with self.assertRaises(BlockingIOError):
                self.enter()
            with self.assertRaises(BlockingIOError):
                with native.low_level_lease():
                    self.fail("Missing low level exclusion")

        with (
            tempfile.TemporaryDirectory() as tmp,
            patch.object(native, "out", Path(tmp)),
            patch.object(native, "reserve_receipt"),
            patch.object(native, "ready"),
            patch.object(native, "check_sensor_owner"),
            patch.object(native, "Sentinel") as sensor,
            patch.object(native, "exercise", side_effect=InterruptedError("hold")),
            patch.object(native.time, "time_ns", return_value=12345),
            patch("sys.argv", ["native_check.py", "compare", "."]),
        ):
            with native.low_level_lease(), self.assertRaises(BlockingIOError):
                native.main()
            sensor.assert_not_called()
            sensor.return_value.close.side_effect = assert_held
            with self.assertRaisesRegex(InterruptedError, "hold"):
                native.main()
            sensor.return_value.close.assert_called_once()
            receipts = list(Path(tmp).glob("native-*/interrupted.txt"))
            self.assertEqual(len(receipts), 2)
            self.assertEqual(len({p.parent for p in receipts}), 2)
            self.assertIn("compare hold", {p.read_text() for p in receipts})
            self.assertFalse(list(Path(tmp).glob("native-*/complete.txt")))
            self.enter()
            with native.low_level_lease():
                pass

    def test_completion_requires_outer_release(self):
        for fail in (True, False):
            with self.subTest(fail=fail), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)

                @contextmanager
                def outer():
                    yield
                    sensor.return_value.close.assert_called_once()
                    if fail:
                        raise OSError("outer release")
                    self.assertFalse(list(root.glob("native-*/complete.txt")))

                with (
                    patch.object(native, "out", root),
                    patch.object(native, "reserve_receipt"),
                    patch.object(native, "ready"),
                    patch.object(native, "check_sensor_owner"),
                    patch.object(native, "Sentinel") as sensor,
                    patch.object(native, "exercise"),
                    patch.object(native, "qualification_lease", outer),
                    patch("sys.argv", ["native_check.py", "compare", "."]),
                ):
                    if fail:
                        with self.assertRaisesRegex(OSError, "outer release"):
                            native.main()
                    else:
                        native.main()
                (attempt,) = root.glob("native-*")
                self.assertEqual((attempt / "complete.txt").exists(), not fail)
                self.assertEqual((attempt / "interrupted.txt").exists(), fail)
                if not fail:
                    self.assertEqual(
                        (attempt / "complete.txt").read_bytes(), b"compare"
                    )

    def test_partial_initialization_and_repeat_close_release_only_owned_resources(self):
        import sensors

        with (
            patch.object(sensors, "nv") as nv,
            patch.object(sensors, "pdh") as pdh,
            patch.object(native.Sentinel, "add"),
            patch.object(native.Sentinel, "totals", side_effect=OSError),
        ):
            pdh.EnumObjectItems.return_value = ([], [])
            with self.assertRaises(OSError):
                native.Sentinel()
            pdh.CloseQuery.assert_called_once_with(pdh.OpenQuery.return_value)
            nv.nvmlShutdown.assert_called_once()
            with patch.object(native.Sentinel, "totals", return_value=None):
                s = native.Sentinel()
                s.close()
                s.close()
            self.assertEqual(nv.nvmlShutdown.call_count, 2)
            self.assertEqual(pdh.CloseQuery.call_count, 2)

    def test_competing_observer_blocks_before_open(self):
        with patch.object(native, "Sentinel") as sensor:
            for name in [
                "HWiNFO64.EXE",
                "hwinfo32.exe",
                "HWiNFO.exe",
                "hardware-WATCH.exe",
                "HWMonitor.exe",
                "HWMonitor64.exe",
                "MythCool.EXE",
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

    def test_preflight_records_only_aggregate_checks_and_requires_a_streak(self):
        with (
            tempfile.TemporaryDirectory() as tmp,
            patch.object(native, "Sentinel") as sensor,
            patch.object(native, "competing", return_value=False),
            patch.object(native.time, "sleep"),
            patch.object(
                native, "watch", side_effect=[None] * 3 + ["thermal hold"] + [None] * 4
            ),
        ):
            sensor.return_value.sample.side_effect = [
                dict(
                    zone=80 + i,
                    temp=50,
                    ceiling=88,
                    apuW=15,
                    power=10,
                    busy=4,
                    gpu=2,
                    free=8192,
                    age=0.015,
                    collection_seconds=0.015,
                    private="not recorded",
                )
                for i in range(8)
            ]
            monitor = native.Monitor()
            with patch.object(monitor.thread, "start") as start:
                monitor.begin(Path(tmp))
            start.assert_called_once()
            log = (Path(tmp) / "admission.jsonl").read_text()
            self.assertNotIn("private", log)
            self.assertNotIn("not recorded", log)
            proof = json.loads(log)
            self.assertEqual(proof["checks"], 8)
            for key in ("age", "collection_seconds"):
                self.assertEqual(proof["min_median_max"][key], [0.015] * 3)
            self.assertEqual(proof["longest_ready"], 4)
            self.assertEqual(proof["reasons"], {"ready": 7, "thermal hold": 1})
            self.assertEqual(proof["min_median_max"]["zone"], [80, 83.5, 87])
            self.assertFalse((Path(tmp) / "complete.txt").exists())

    def test_journey_identifies_gpu_before_launch_and_during_watch(self):
        with (
            patch.object(native, "Sentinel") as sensor,
            patch.object(native, "competing", return_value=False),
            patch.object(native.time, "sleep"),
            patch.object(native, "watch", side_effect=InterruptedError("deny")) as gate,
            patch.object(native.shutil, "disk_usage") as disk,
        ):
            disk.return_value.free = 64 * 1024**3
            sensor.return_value.sample.return_value = {}
            monitor = native.Monitor(walkthrough=True)
            with self.assertRaises(InterruptedError):
                monitor.begin(desktop=True)
            sensor.return_value.sample.assert_called_once_with(identify_gpu=True)
            gate.assert_called_once_with({}, False, walkthrough=True)
            sensor.return_value.sample.reset_mock()
            gate.reset_mock()
            with patch.object(monitor.done, "wait", side_effect=[False, True]):
                monitor.loop()
            sensor.return_value.sample.assert_called_once_with(identify_gpu=True)
            gate.assert_called_once_with({}, True, walkthrough=True)
            with self.assertRaises(InterruptedError):
                monitor.verify()

    def test_desktop_requires_launch_headroom_before_starting(self):
        with (
            tempfile.TemporaryDirectory() as tmp,
            patch.object(native, "Sentinel") as sensor,
            patch.object(native, "competing", return_value=False),
            patch.object(native.time, "sleep"),
            patch.object(native, "watch", return_value=None),
        ):
            sensor.return_value.sample.side_effect = [
                dict(
                    zone=71,
                    temp=53,
                    ceiling=89,
                    apuW=16,
                    power=10,
                    busy=8,
                    gpu=0,
                    age=0.015,
                    collection_seconds=0.015,
                    free=free,
                )
                for free in [6400] * 4 + [6912] * 4
            ]
            monitor = native.Monitor()
            with patch.object(monitor.thread, "start") as start:
                monitor.begin(Path(tmp), desktop=True)
            start.assert_called_once()
            proof = json.loads((Path(tmp) / "admission.jsonl").read_text())
            self.assertEqual(proof["reasons"], {"desktop memory": 4, "ready": 4})

    def test_explorer_dashboard_includes_only_the_pinned_lane_count(self):
        page = Mock()
        native.dashboard(page)
        page.get_by_role.assert_called_once_with(
            "group", name="Telemetry explorer", exact=True
        )
        call = page.get_by_role.return_value.get_by_role.call_args
        self.assertEqual(call.args, ("button",))
        match = call.kwargs["name"].fullmatch
        for text in ("Dashboard 4", "Dashboard0", "Dashboard 6"):
            self.assertIsNotNone(match(text))
        for text in ("Dashboard", "Saved Dashboard 4", "Dashboard 40", "Dashboard 7"):
            self.assertIsNone(match(text))

    def test_webview_waits_for_page_and_committed_navigation(self):
        context, page = Mock(), Mock(url="about:blank")
        browser = Mock(contexts=[context])
        context.pages = []
        context.wait_for_event.return_value = page

        def navigate(pattern, *, wait_until, timeout):
            self.assertEqual(wait_until, "commit")
            self.assertGreater(timeout, 0)
            self.assertFalse(pattern.match("http://tauri.localhost.example/"))
            page.url = "http://tauri.localhost/"

        page.wait_for_url.side_effect = navigate
        self.assertIs(native.await_observatory(browser), page)
        context.wait_for_event.assert_called_once()
        page.wait_for_selector.assert_called_once()
        context.pages = [page, Mock()]
        with self.assertRaisesRegex(RuntimeError, "Ambiguous"):
            native.await_observatory(browser)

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

    def test_owner_on_release_prevents_a_complete_receipt(self):
        with (
            tempfile.TemporaryDirectory() as tmp,
            patch.object(native, "out", Path(tmp)),
            patch.object(native, "reserve_receipt"),
            patch.object(native, "ready"),
            patch.object(native, "Sentinel") as sensor,
            patch.object(native, "exercise"),
            patch.object(
                native.win32ts,
                "WTSEnumerateProcesses",
                side_effect=[[], [(0, 0, "MythCool.exe", None)]],
            ),
            patch("sys.argv", ["native_check.py", "compare", "."]),
        ):
            with self.assertRaisesRegex(InterruptedError, "Sensor session"):
                native.main()
            sensor.return_value.close.assert_called_once()
            self.assertEqual(len(list(Path(tmp).glob("native-*/interrupted.txt"))), 1)
            self.assertFalse(list(Path(tmp).glob("native-*/complete.txt")))
            self.enter()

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

    def test_reference_reuses_only_checked_fresh_rows(self):
        with (
            patch.object(native, "Sentinel") as sensor,
            patch.object(native, "check_sensor_owner") as check,
            patch.object(native, "clock", return_value=11),
        ):
            monitor = native.Monitor()
            with self.assertRaisesRegex(InterruptedError, "Missing"):
                monitor.reference()
            row = {"t": 2, "test": 42}
            monitor.publish(10, row)
            row["test"] = 3
            self.assertEqual(monitor.reference()["test"], 42)
            with self.assertRaisesRegex(InterruptedError, "Stale"):
                monitor.reference()
            monitor.publish(8, {"t": 3})
            with self.assertRaisesRegex(InterruptedError, "Stale"):
                monitor.reference()
            monitor.publish(11, {"t": 4})
            check.side_effect = InterruptedError("conflict")
            with self.assertRaisesRegex(InterruptedError, "conflict"):
                monitor.reference()
            sensor.assert_called_once()
            sensor.return_value.sample.assert_not_called()

    def test_collector_output_enrolled_and_reaped_on_failure(self):
        import sys

        monitor = Mock()
        with (
            patch.object(native, "CONTROLLER_JOB", self.slot + ".Collector"),
            tempfile.TemporaryFile("w+b") as out,
            tempfile.TemporaryFile("w+b") as err,
        ):
            cmd = [sys.executable, "-B", "-c", "print(42)"]
            with native.enrolled_collector(cmd, monitor, stdout=out, stderr=err) as p:
                self.assertEqual(p.wait(timeout=5), 0)
                with self.assertRaises(BlockingIOError):
                    native.controller_job(False)
            self.assertFalse(err.closed)
            out.seek(0)
            self.assertEqual(out.read().strip(), b"42")
            monitor.own.side_effect = InterruptedError("stop")
            cmd = [sys.executable, "-B", "-c", "import time; time.sleep(4)"]
            with self.assertRaisesRegex(InterruptedError, "stop"):
                with native.enrolled_collector(cmd, monitor):
                    self.fail("No collection after watchdog interruption")
            self.assertIsNotNone(monitor.own.call_args.args[0].poll())
            native.controller_job(False).Close()
