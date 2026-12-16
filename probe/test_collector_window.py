import unittest
from hosted_restart import ALLOWANCE, ECHO, MIB, margin
from hosted_collector_window import (
    ORDER, checked_pair_deltas, cycle_delta, idle_window, is_companion, read_close, system_busy,
)


class CollectorWindow(unittest.TestCase):
    def test_staging_and_trial_capacity(self):
        floor = ECHO + ALLOWANCE
        self.assertEqual(margin(floor), 0)
        self.assertEqual(margin(floor + 1), 1)
        self.assertLess(margin(floor + 1, True), 0)
        self.assertEqual(margin(floor + 8192 * MIB, True), 0)
        self.assertEqual(margin(floor + 8192 * MIB + 1, True), 1)

    def test_companions(self):
        for name in ("Gpu-pnp.exe", "hardware-storage.exe", "SENTINEL-REFERENCE.EXE",
                     "sentinel-check.exe", "astral-gpu.exe", "hosted_collector.exe"):
            self.assertTrue(is_companion(name))
        for name in ("cargo.exe", "shell.exe", None):
            self.assertFalse(is_companion(name))

    def test_clock_and_idle_census(self):
        seen = []
        times = iter(range(0, 31_000_000, 250_000))
        result = idle_window(lambda: seen.append(1), lambda: next(times), lambda _: None)
        self.assertEqual((result, len(seen)), ((10_000_000, 30_000_000), 122))
        for step in (500001, 0, -100):
            ticks = iter((0, step))
            with self.assertRaises(ValueError):
                idle_window(lambda: None, lambda: next(ticks), lambda _: None)

    def test_cycles_remain_integer_counts_even_when_cpu_time_is_unresolved(self):
        start = 2 ** 53
        self.assertEqual(cycle_delta([start] * 40 + [start + 1]), 1)
        for readings in ([3] * 41, [3] * 40 + [2, 4], [5, 7], [3] * 40 + [True]):
            with self.assertRaises(ValueError):
                cycle_delta(readings)

    def test_cpu_kernel_includes_idle(self):
        self.assertEqual(system_busy((1, 1, 1), (8, 9, 3)), 30)
        for end in ((1, 1, 1), (1, 0, 9), (3, 2, 4), (0, 1, 2)):
            with self.assertRaises(ValueError):
                system_busy((1, 1, 1), end)

    def test_complete_matching_reports_only(self):
        packet = b"ready 23 1000\nclosed 23 1000 38 524288\n"
        self.assertEqual(read_close(packet, 23, 1000)["saved"], 38)
        for bad in (packet[:14], packet + packet, packet.replace(b"38 ", b"0 "),
                    packet.replace(b"closed 23", b"closed 24"), packet.replace(b"524288", b"0"),
                    packet.replace(b"1000 38", b"1001 38"), packet.replace(b"ready 23", b"ready 7")):
            with self.assertRaises(ValueError):
                read_close(bad, 23, 1000)

    def test_order_and_sign(self):
        rows = [dict(mode=m, cpu_percent=i, rss_bytes=i, handles=i,
                     write_bytes=i, system_busy_percent=i, process_cycles=i) for i, m in enumerate(ORDER)]
        cpu = dict(checked_pair_deltas(rows))["cpu_percent"]
        self.assertEqual(cpu["deltas"], [1, -1, 1])
        self.assertAlmostEqual(cpu["mean"], 1 / 3)
        self.assertAlmostEqual(cpu["sd"], (4 / 3) ** 0.5)
        for bad in (rows[:-1], rows[::-1]):
            with self.assertRaises(ValueError):
                dict(checked_pair_deltas(bad))
