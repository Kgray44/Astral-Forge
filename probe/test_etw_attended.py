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

    def test_faults_only_contention(self):
        from unittest.mock import patch
        import lab

        data = dict(temp=58, zone=73.05, power=15, apuW=18, ceiling=90,
                    limit=100, throttle=0, reasons=0, gpu=10, busy=38.633,
                    free=14842, age=0.01, collection_seconds=0.01, ac=True)
        guard = CaptureWindow()
        scope = ("Faults",)

        def read(now=0, **change):
            row = dict(data, **change)
            original = row.copy()
            verdict = guard.observe(lab, row, now, profiles=scope)
            watch.assert_called_with(original, False)
            self.assertEqual(row, original)
            return verdict

        with patch.object(lab, "watch", return_value="contention") as watch:
            for selection in ((), ("Scheduling",), ("Faults", "Scheduling"),
                              ("Faults", "Faults"), "Faults", None):
                self.assertEqual(guard.observe(lab, data, 0, profiles=selection), "contention")
            self.assertIsNone(lab.admission(dict(data, busy=35)))
            self.assertEqual(lab.admission(dict(data, busy=35.001)), "contention")
            for busy in (35, 35.001, 38.633, 44.999, 45):
                self.assertIsNone(read(busy=busy))
            guard.advance("check", 1, 1)
            self.assertIsNone(read(1, busy=45))
            self.assertEqual(read(1, busy=45.001), "contention")
            self.assertFalse(guard.waitable("contention"))
            for change, reason in [
                (dict(gpu=30.001), "contention"),
                (dict(free=6143), "contention"),
                (dict(zone=83), "thermal hold"),
                (dict(temp=69), "thermal hold"),
                (dict(apuW=43), "power hold"),
                (dict(power=40), "power hold"),
                (dict(ac=False), "power transition"),
                (dict(throttle=1), "hardware limit"),
                (dict(age=0.8), "sensor loss"),
                (dict(busy=None), "sensor loss"),
                (dict(busy=False), "sensor loss"),
                (dict(busy=float("nan")), "sensor loss"),
                (dict(busy=-0.01), "sensor loss"),
                (dict(busy=101), "sensor loss"),
            ]:
                self.assertEqual(read(1, **change), reason)
            guard.advance("active", 1, 2)
            self.assertIsNone(read(2.1, busy=55))
            self.assertEqual(read(2.2, busy=55.001), "contention")
            self.assertEqual(read(4, busy=45.001), "contention")
            guard.advance("end", 1, 4.1)
            self.assertIsNone(read(4.2, busy=45))
            self.assertEqual(read(4.3, busy=45.001), "contention")
            watch.side_effect = InterruptedError("manual stop")
            with self.assertRaises(InterruptedError):
                read(4.4)
