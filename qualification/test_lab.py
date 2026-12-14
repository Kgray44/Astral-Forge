import copy
import hashlib
import json
from pathlib import Path
import tempfile
import unittest

import audit
import first_light
from review import FIELDS, MODES, paired, validate


def pairs():
    arm = dict.fromkeys(FIELDS, None)
    arm.update(
        mode="passive",
        environment="fixture",
        workload="idle",
        duration_us=60000000,
        logical_cpus=16,
        ui="closed",
        config="test",
        complete=True,
        cpu_percent=0.2,
    )
    return [
        dict(
            id=str(i),
            baseline=arm.copy(),
            candidate=dict(arm, cpu_percent=0.3 + i / 10),
        )
        for i in range(3)
    ]


class Lab(unittest.TestCase):
    def test_license_inventory(self):
        self.assertGreater(audit.check(), 0)

    def test_registry_and_promotion(self):
        data = json.loads(
            Path(__file__).with_name("registry.json").read_text(encoding="utf8")
        )
        self.assertGreaterEqual(validate(data), 54)
        r = data["records"][0]
        r["state"] = "qualified"
        with self.assertRaisesRegex(ValueError, "promotion"):
            validate(data)
        r["state"] = "physical verification passed"
        r["passed"]["physical"] = "qualification/first_light.py"
        with self.assertRaisesRegex(ValueError, "physical"):
            validate(data)

    def test_reject_invented_state_or_missing_driver(self):
        data = json.loads(
            Path(__file__).with_name("registry.json").read_text(encoding="utf8")
        )
        r = data["records"][0]
        r["state"] = "physical verification passed"
        r["passed"]["physical"] = "docs/evidence/qualification-t8.md"
        data["environments"][r["environment"]]["drivers"] = {}
        with self.assertRaisesRegex(ValueError, "physical"):
            validate(data)
        data["states"].append("approved")
        r["state"] = "approved"
        with self.assertRaisesRegex(ValueError, "states"):
            validate(data)

    def test_hosted_pipeline_receipts(self):
        for platform in ("windows", "linux"):
            path = (
                audit.ROOT / "docs" / "evidence" / f"qualification-t8-{platform}.json"
            )
            data = json.loads(path.read_text(encoding="utf8"))
            self.assertIs(data["synthetic"], True)
            self.assertEqual(data["platform"], platform)
            rows = data["rows"]
            self.assertEqual(len(rows), 20)
            self.assertEqual(
                {(r["rep"], r["mode"]) for r in rows},
                {(rep, m) for rep in range(4) for m in MODES},
            )
            for r in rows:
                a, b = r["base"], r["candidate"]
                echo = b["echo"]
                self.assertEqual(a["samples"], b["samples"])
                self.assertEqual(echo["history"]["verified_batches"], a["batches"])
                self.assertEqual(echo["reopened"], platform == "linux")
                self.assertEqual(echo["queue_end"], 0)
                self.assertLessEqual(echo["queue_peak"], 16)
                self.assertLessEqual(echo["queue_peak_bytes"], 2 << 20)
                self.assertEqual(echo["dropped"], 0)
                for arm in (a, b):
                    self.assertEqual(arm["skipped"], 0)
                    self.assertEqual(arm["dropped"], 0)
            self.assertEqual(
                sum(r["candidate"]["samples"] for r in rows if r["rep"]), 28884
            )

    def test_paired_deltas(self):
        r = paired(pairs())
        self.assertAlmostEqual(r["cpu_percent"]["mean_delta"], 0.2)
        self.assertAlmostEqual(r["cpu_percent"]["sd"], 0.1)
        self.assertIsNone(r["energy_j"]["mean_delta"])
        self.assertEqual(r["energy_j"]["missing"], 3)

    def test_no_cherry_picking(self):
        for key, value in [
            ("duration_us", 1),
            ("logical_cpus", 12),
            ("complete", False),
            ("mode", "benchmark"),
            ("environment", "other"),
            ("energy_j", float("nan")),
            ("rss_bytes", -1),
            ("write_bytes", True),
        ]:
            rows = pairs()
            rows[-1]["candidate"][key] = value
            with self.assertRaises(ValueError):
                paired(rows)
        with self.assertRaises(ValueError):
            paired(pairs()[:2])

    def test_bad_first_light_digest(self):
        with tempfile.TemporaryDirectory() as folder:
            raw = b'{"complete":true}'
            self.assertNotEqual(
                hashlib.sha256(raw).hexdigest(), first_light.HASHES[first_light.LAB]
            )
            Path(folder, first_light.LAB).write_bytes(raw)
            with self.assertRaises(ValueError):
                first_light.verify(Path(folder))

    def test_truncated_or_reordered_capture(self):
        for rows in (
            [],
            [{"complete": True}],
            [
                {"sample": {"t": 1, "age": 0}},
                {"sample": {"t": 1, "age": 0}},
                {"complete": True},
            ],
        ):
            with self.assertRaises(ValueError):
                first_light.replay(copy.deepcopy(rows))
        with self.assertRaises(ValueError):
            first_light.overhead([{"mode": "collector"}])
