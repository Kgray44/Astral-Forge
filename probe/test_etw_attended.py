import unittest

from etw_attended import CaptureWindow


class AdmissionTest(unittest.TestCase):
    def test_activation_only_and_strict_restart(self):
        guard = CaptureWindow()
        self.assertFalse(guard.running(0))
        guard.advance("check", 1, 0)
        self.assertFalse(guard.running(0.5))
        guard.advance("active", 1, 1)
        self.assertTrue(guard.running(1.1))
        guard.advance("end", 1, 1.2)
        self.assertFalse(guard.running(1.2))
        guard.advance("check", 2, 2)
        self.assertFalse(guard.running(2))
        guard.advance("active", 2, 2.5)
        self.assertFalse(guard.running(4.5))
        self.assertFalse(guard.waitable("contention"))
        self.assertFalse(guard.running(3))

    def test_bad_sequence_clears_active(self):
        for action, idx in (("active", 1), ("end", 2), ("check", 2), ("unknown", 1)):
            guard = CaptureWindow()
            guard.advance("check", 1, 1)
            guard.advance("active", 1, 2)
            with self.assertRaises(InterruptedError):
                guard.advance(action, idx, 2.2)
            self.assertFalse(guard.running(2.3))
        with self.assertRaises(InterruptedError):
            CaptureWindow().advance("active", 1, 0)

    def test_cancel_before_activation(self):
        guard = CaptureWindow()
        guard.advance("end", 1, 0)
        self.assertFalse(guard.running(0))
        with self.assertRaises(InterruptedError):
            guard.advance("active", 1, 1)

    def test_actual_first_light_policy_with_fixtures(self):
        # Only use the pure admission function. No sensor, trace or user input.
        import lab
        from unittest.mock import patch

        data = dict(temp=56, zone=80.05, power=15, apuW=18, ceiling=90,
                    limit=100, throttle=0, reasons=0, gpu=10, busy=36.224,
                    free=11086, age=0.01, collection_seconds=0.01, ac=True)
        guard = CaptureWindow()
        with patch.object(lab, "watch", return_value="contention") as watch:
            guard.advance("check", 1, 1)
            self.assertEqual(guard.observe(lab, data, 1), "contention")
            guard.advance("active", 1, 2)
            self.assertIsNone(guard.observe(lab, data, 2.1))
            self.assertEqual(guard.observe(lab, dict(data, busy=56), 2.2), "contention")
            self.assertEqual(guard.observe(lab, dict(data, zone=88), 2.3), "thermal hold")
            self.assertEqual(guard.observe(lab, dict(data, age=0.8), 2.4), "sensor loss")
            slow = dict(data, age=0.8, collection_seconds=0.8)
            self.assertEqual(guard.observe(lab, slow, 2.41), "slow direct read")
            missing = data.copy()
            del missing["collection_seconds"]
            self.assertEqual(guard.observe(lab, missing, 2.42), "sensor loss")
            self.assertEqual(guard.observe(lab, dict(data, ac=False), 2.5), "power transition")
            guard.advance("end", 1, 2.6)
            self.assertEqual(guard.observe(lab, data, 2.6), "contention")
            watch.side_effect = InterruptedError("manual stop")
            with self.assertRaises(InterruptedError):
                guard.observe(lab, data, 2.7)

    def test_waiting_never_extends_to_post_approval_or_capture(self):
        guard = CaptureWindow()
        for reason in ("contention", "power hold", "thermal hold"):
            self.assertTrue(guard.waitable(reason))
        for hard in ("power transition", "hardware limit", "sensor loss", "manual stop"):
            self.assertFalse(guard.waitable(hard))
        guard.advance("check", 1, 0)
        self.assertFalse(guard.waitable("contention"))
        guard.advance("active", 1, 1)
        self.assertFalse(guard.waitable("contention"))
        guard.advance("end", 1, 2)
        self.assertTrue(guard.waitable("contention"))
