import unittest
from unittest.mock import patch
import lab
from sensors import optional

base = dict(
    temp=62,
    zone=76,
    power=11,
    apuW=22,
    ceiling=89,
    limit=100,
    throttle=0,
    reasons=1024,
    gpu=10,
    busy=21,
    free=11000,
    age=0.01,
    collection_seconds=0.01,
    ac=True,
)


class Safety(unittest.TestCase):
    def test_admission(self):
        self.assertIsNone(lab.admission(base))
        self.assertTrue(lab.admission(dict(base, zone=84)))
        for field in base:
            self.assertTrue(lab.admission(dict(base, **{field: None}), True))
        for k, v in dict(
            temp=74,
            zone=88,
            limit=95,
            throttle=1,
            age=0.9,
            reasons=32,
            ac=False,
            busy=80,
            free=1500,
            apuW=50,
            power=42,
        ).items():
            self.assertTrue(lab.admission(dict(base, **{k: v}), True))

    def test_duration_is_direct_and_must_match_the_legacy_field(self):
        for value in (0, 0.6):
            row = dict(base, age=value, collection_seconds=value, age_us=4_404_394)
            self.assertIsNone(lab.admission(row))
        for value in (None, True, False, -0.001, 0.601, float("nan"), float("inf")):
            row = dict(base, age=value, collection_seconds=value)
            self.assertTrue(lab.admission(row))
        self.assertTrue(lab.admission(dict(base, collection_seconds=0)))
        row = base.copy()
        del row["collection_seconds"]
        self.assertTrue(lab.admission(row))

    def test_journey_requires_named_gpu_and_original_conditions(self):
        with (
            patch.object(lab.Path, "exists", return_value=False),
            patch.object(lab.shutil, "disk_usage") as disk,
            patch.object(lab, "evt") as events,
            patch.object(lab.win32api, "GetTickCount", return_value=10000),
            patch.object(lab.win32api, "GetLastInputInfo", return_value=0),
        ):
            disk.return_value.free = 64 * 1024**3
            events.EvtNext.return_value = []
            for running in (False, True):
                for invalid in (base, dict(base, nvml_device="other")):
                    with self.assertRaisesRegex(InterruptedError, "GPU identity"):
                        lab.watch(invalid, running, walkthrough=True)
                row = dict(base, nvml_device="NVIDIA GeForce RTX 5070 Laptop GPU")
                self.assertIsNone(lab.watch(row, running, walkthrough=True))
                with self.assertRaises(InterruptedError):
                    lab.watch(dict(row, ac=False), running, walkthrough=True)
            with self.assertRaisesRegex(InterruptedError, "thermal hold"):
                lab.watch(dict(row, zone=89), True, walkthrough=True)

    def test_cancel(self):
        with patch.object(lab.Path, "exists", return_value=True):
            self.assertRaises(InterruptedError, lab.watch, base, True)
        with patch.object(lab.shutil, "disk_usage") as disk:
            disk.return_value.free = 30 * 1024**3
            self.assertRaises(InterruptedError, lab.watch, base, True)

    def test_unavailable(self):
        for x in [None, -1, float("nan")]:
            self.assertIsNone(optional(lambda: x))
        self.assertIsNone(optional(lambda: (_ for _ in ()).throw(PermissionError())))
        self.assertEqual(optional(lambda: 0), 0)
