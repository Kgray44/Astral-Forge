"""Pure accounting checks. Do not launch an observer or time hardware here."""

import unittest
from unittest.mock import Mock, patch

import native_check as native
import hosted_cost


class Suspension(unittest.TestCase):
    def setUp(self):
        self.gui = self.enterContext(patch.object(hosted_cost, "win32gui"))
        self.pid = self.enterContext(patch.object(hosted_cost, "win32process"))
        self.clock = self.enterContext(patch.object(hosted_cost, "time"))
        self.process = Mock(pid=7)
        self.process.poll.return_value = None
        self.pid.GetWindowThreadProcessId.return_value = (1, 7)
        self.gui.IsWindow.return_value = True
        self.gui.IsIconic.side_effect = [False, True, True]
        self.clock.perf_counter.side_effect = [0, 0.05, 0.10]
        self.request = "AF test 3 minimized"
        self.ack = "AF test 3 suspended"

    def test_waits_for_new_ack_on_owned_window(self):
        self.gui.GetWindowText.side_effect = [self.request, self.request, self.ack]
        self.assertEqual(hosted_cost.suspend(self.process, 8, 3), (self.ack, 0.10))
        self.gui.ShowWindow.assert_called_once_with(8, hosted_cost.win32con.SW_MINIMIZE)
        self.clock.sleep.assert_called_once_with(0.05)

    def test_rejects_existing_ack_before_minimize(self):
        self.gui.GetWindowText.return_value = self.ack
        with self.assertRaises(InterruptedError):
            hosted_cost.suspend(self.process, 8, 3)
        self.gui.ShowWindow.assert_not_called()

    def test_rejects_other_arm_and_early_render(self):
        for wrong in ("AF test 6 suspended", "AF test 3 restoring"):
            with self.subTest(title=wrong):
                self.gui.IsIconic.side_effect = [False, True]
                self.gui.GetWindowText.side_effect = [self.request, wrong]
                self.clock.perf_counter.side_effect = [0, 0.05]
                with self.assertRaises(InterruptedError):
                    hosted_cost.suspend(self.process, 8, 3)

    def test_timeout_even_if_late_ack_arrives(self):
        self.clock.perf_counter.side_effect = [0, 6]
        self.gui.GetWindowText.side_effect = [self.request, self.ack]
        with self.assertRaises(InterruptedError):
            hosted_cost.suspend(self.process, 8, 3)

    def test_rejects_restore_or_different_process_during_window(self):
        self.gui.GetWindowText.return_value = self.ack
        with self.assertRaises(InterruptedError):
            hosted_cost.window_title(self.process, 8, minimized=True)
        self.pid.GetWindowThreadProcessId.return_value = (1, 9)
        with self.assertRaises(InterruptedError):
            hosted_cost.window_title(self.process, 8, minimized=True)


class Cost(unittest.TestCase):
    def test_short_work_uses_high_resolution_timer(self):
        with (
            patch.object(
                native.time,
                "perf_counter",
                side_effect=[0, 0, 0.001, 0.1, 0.102, 0.2, 0.203, 0.3, 1],
            ),
            patch.object(native.time, "sleep"),
            patch.object(native.psutil, "cpu_count", return_value=4),
        ):
            row = native.observe_cost("baseline", 1, lambda: None)
        self.assertAlmostEqual(row["compile_ms"], 2)
        self.assertAlmostEqual(row["units_per_active_second"], 500)
        self.assertEqual(row["units_per_second"], 3)

    def test_unresolved_timer_cannot_qualify(self):
        with patch.object(native.time, "perf_counter", return_value=0):
            with self.assertRaisesRegex(InterruptedError, "timer resolution"):
                native.observe_cost("baseline", 1, lambda: None)

    def test_cpu_normalized_to_logical_processors(self):
        self.assertEqual(native.tree_cpu({}, {}, 6, 4), 0)
        before = {(1, 90): 1, (2, 90): 4}
        after = {(1, 90): 2, (2, 90): 6}
        self.assertEqual(native.tree_cpu(before, after, 6, 4), 12.5)

    def test_no_cpu_estimate_across_churn_or_reset(self):
        before = {(1, 90): 3}
        for after in ({}, {(1, 91): 4}, {(1, 90): 2}, {(1, 90): 4, (2, 99): 0}):
            self.assertIsNone(native.tree_cpu(before, after, 6, 4))

    def test_hosted_only_and_bounded(self):
        with patch.dict(hosted_cost.os.environ, {"ASTRAL_RUNNER_KIND": "self-hosted"}):
            self.assertRaises(RuntimeError, hosted_cost.run)
        for seconds in [0, 11]:
            self.assertRaises(
                ValueError, native.observe_cost, "baseline", seconds, None
            )
        self.assertRaises(
            ValueError, native.observe_cost, "minimized", 6, None, page=object()
        )
