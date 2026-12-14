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
