import copy
import json
import tempfile
import unittest
from pathlib import Path

from sm2_lifecycle import KEY, replay, verify


def fixture():
    rows = []
    for state in ["Unavailable"] * 59 + ["Good"] * 8 + ["Gone"] + ["Unavailable"] * 6 + ["Good"] * 4:
        i = len(rows)
        row = dict(time_ns=i, worker_pid=1, session_count=35, state=state)
        if state == "Unavailable":
            row["discover"] = {"Err": state}
        else:
            gen = 1 if i < 68 else 2
            seq = i - (58 if gen == 1 else 64)
            row.update(producer_count=1, producer_pid=10 + gen)
            if seq in (1, 10):
                row["catalog"] = [gen, 19, 1396, KEY]
            sample = dict(id=KEY, quality=state, age_us=900000,
                          value={"Gauge": 60} if state == "Good" else None)
            batch = dict(provider="hardware.hwinfo", provider_version="0.1.0/SM2.1",
                         generation=gen, sequence=seq, gap=seq in (1, 9, 10),
                         stamp=dict(boot="a", run="b", mono_us=2_000_000 * i, utc_us=2_000_000 * i),
                         samples=[sample])
            row["reply"] = {"Ok": {"Batch": batch}}
        rows.append(row)
    return rows + [dict(stop={"Ok": "Stopped"}, exit=0, time_ns=len(rows))]


class Lifecycle(unittest.TestCase):
    def test_loss_and_restart(self):
        rows = fixture()
        self.assertEqual(verify(rows)["good_within_600ms"], 0)
        for index, field, value in ((67, "value", {"Gauge": 60}),
                                    (74, "quality", "Stale"), (75, "id", "wrong")):
            broken = copy.deepcopy(rows)
            broken[index]["reply"]["Ok"]["Batch"]["samples"][0][field] = value
            with self.assertRaises(ValueError):
                verify(broken)

    def test_no_false_reconnection(self):
        for field, value in (("gap", False), ("generation", 1), ("sequence", 1)):
            rows = fixture()
            rows[74]["reply"]["Ok"]["Batch"][field] = value
            with self.assertRaises(ValueError):
                verify(rows)
        rows = fixture()
        for row in rows[74:-1]:
            row["producer_pid"] = rows[59]["producer_pid"]
        with self.assertRaises(ValueError):
            verify(rows)

    def test_reject_unpinned_or_incomplete(self):
        rows = fixture()
        with tempfile.TemporaryDirectory() as root:
            path = Path(root) / "fixture"
            path.write_text("\n".join(map(json.dumps, rows)))
            with self.assertRaises(ValueError):
                replay(path)
        with self.assertRaises(KeyError):
            verify(rows[:-1])
