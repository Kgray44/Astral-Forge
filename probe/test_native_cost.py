"""Pure accounting checks. Do not launch an observer or time hardware here."""

import unittest
from unittest.mock import patch

import native_check as native
import hosted_cost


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
