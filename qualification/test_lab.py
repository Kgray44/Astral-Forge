import copy
import hashlib
import json
from pathlib import Path
import tempfile
import unittest

import audit
import first_light
from review import FIELDS, MODES, consolidated, paired, validate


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
        admitted=True,
        isolated=True,
        cleanup_verified=True,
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
        self.assertGreaterEqual(validate(data), 56)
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

    def test_consolidated(self):
        data = json.loads(
            Path(__file__).with_name("acceptance.json").read_text(encoding="utf8")
        )
        self.assertEqual(consolidated(data), 12)
        for key, value in [
            ("contract_verified", True),
            ("revision", "main"),
            ("merge", "000"),
            ("integrated_qualification_passed", "CI only"),
            ("owner_accepted", "merged"),
        ]:
            invalid = copy.deepcopy(data)
            invalid["records"][0][key] = value
            with self.assertRaises(ValueError):
                consolidated(invalid)
        del data["records"][1]["unsupported"]
        with self.assertRaises(ValueError):
            consolidated(data)

    def test_discovery_receipts(self):
        for platform in ("windows", "linux"):
            path = (
                audit.ROOT
                / "docs"
                / "evidence"
                / f"qualification-t8-discovery-{platform}.json"
            )
            receipt = json.loads(path.read_text(encoding="utf8"))
            self.assertIs(receipt["synthetic"], True)
            self.assertEqual(receipt["platform"], platform)
            rows = receipt["rows"]
            sizes = [8192, 20000, 32768, 65536, 100000]
            self.assertEqual(len(rows), 15)
            self.assertEqual(
                {(r["series"], r["rep"]) for r in rows},
                {(n, i) for n in sizes for i in (1, 2, 3)},
            )
            for r in rows:
                self.assertEqual(
                    [r[k] for k in ("active", "hz1", "hz2", "samples")],
                    [64, 32, 32, 192],
                )
                self.assertLessEqual(r["hot_bytes"], 64 << 20)
                self.assertEqual(r["hot_batches"] + r["late_loss"], r["batches"])
                self.assertEqual(r["catalog_ipc"]["frames"], r["providers"])
                self.assertEqual(r["page_ipc"]["frames"], 4)
                front = r["frontend"]
                directory = front["directory"]
                self.assertEqual(directory["total"], r["series"])
                self.assertEqual(directory["pages"], (r["series"] + 127) // 128)
                self.assertEqual(
                    directory["selectedSamples"], 4 if r["providers"] == 1 else 2
                )
                self.assertEqual(front["installed"], 8192)
                self.assertEqual(front["rejected_catalogs"], r["providers"] - 1)
                self.assertIs(front["complete"], r["series"] == 8192)
                self.assertEqual(front["page_apply_us"] is None, not front["complete"])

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
            ("admitted", False),
            ("isolated", False),
            ("cleanup_verified", None),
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
