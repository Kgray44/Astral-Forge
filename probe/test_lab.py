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
    collection_seconds=0.01,
    ac=True,
)


class Safety(unittest.TestCase):
    def test_direct_collection_budget_is_independent_of_publisher_age(self):
        row = dict(base, collection_seconds=0.6, age_us=2_404_000)
        self.assertIsNone(lab.admission(row))
        self.assertEqual(
            lab.admission(dict(row, collection_seconds=0.601, age_us=0)),
            "slow direct read",
        )
        del row["collection_seconds"]
        self.assertEqual(lab.admission(dict(row, age=0.001)), "sensor loss")

    def test_walkthrough_uses_device_temperature_and_preserves_interlocks(self):
        row = dict(base, nvml_device="NVIDIA GeForce RTX 5070 Laptop GPU")
        for zone in (None, 45, 89.05):
            self.assertIsNone(lab.walkthrough_admission(dict(row, zone=zone)))
        self.assertEqual(lab.admission(dict(row, zone=89.05)), "thermal hold")
        self.assertTrue(lab.walkthrough_admission(dict(row, temp=69)))
        for key, value in dict(
            nvml_device="unknown", temp=74, ceiling=76, collection_seconds=0.61, limit=99,
            throttle=1, reasons=32, power=41, apuW=44, ac=False, free=6000,
            busy=56, gpu=51,
        ).items():
            with self.subTest(key=key):
                self.assertTrue(lab.walkthrough_admission(dict(row, **{key:value}), True))
                self.assertTrue(lab.walkthrough_admission(dict(row, **{key:None}), True))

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
            collection_seconds=0.9,
            reasons=32,
            ac=False,
            busy=80,
            free=1500,
            apuW=50,
            power=42,
        ).items():
            self.assertTrue(lab.admission(dict(base, **{k: v}), True))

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
