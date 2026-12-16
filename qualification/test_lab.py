import copy
import hashlib
import json
from pathlib import Path
import tempfile
import unittest

import audit
import consumers
import first_light
import gpu_windows
import restart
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
        session="fixture-clock",
        cpu_percent=0.2,
    )

    def window(index):
        base = 1_000_000 + 64_000_000 * index
        return dict(
            arm,
            window_us=[base, base + 1_000_000, base + 61_000_000, base + 62_000_000],
            receipt_sha256=hashlib.sha256(str(index).encode()).hexdigest(),
        )

    return [
        dict(
            id=str(i),
            busy_us=[],
            baseline=window(2 * i + i % 2),
            candidate=dict(window(2 * i + 1 - i % 2), cpu_percent=0.3 + i / 10),
        )
        for i in range(3)
    ]


class Lab(unittest.TestCase):
    def test_restart_final_cache_is_not_the_last_frame(self):
        def batch(t, ident, value, age=0):
            point = dict(id=ident, value=value, age_us=age)
            return dict(stamp=dict(mono_us=t), gap=False, samples=[point])

        metrics = [dict(id=k, cadence=dict(stale_us=10)) for k in ("a", "b", "c")]
        rows = [batch(10, "a", 3, 1), batch(11, "b", 0), batch(19, "c", None)]
        tape = dict(closed=True, catalog=dict(metrics=metrics), batches=rows)

        def check():
            return restart.counts(json.dumps(dict(version=1, body=tape)))

        # At the exact stale boundary a is already hidden. Zero remains valid.
        self.assertEqual(check(), (3, 3, 1, 3, 1))
        rows[-1]["gap"] = True
        self.assertEqual(check(), (3, 3, 1, 1, 0))
        tape["closed"] = False
        with self.assertRaisesRegex(ValueError, "incomplete tape"):
            check()

    def test_restart_full_snapshot_retains_nulls(self):
        frame = json.dumps(dict(metrics={"a": {"value": None}, "b": {"value": 0}}))
        self.assertEqual(restart.counts(frame, True), (1, 2, 1, 2, 1))
        with self.assertRaisesRegex(ValueError, "native frame count"):
            restart.counts("\n".join([frame] * 33), True)

    def test_storage_receipt_exclusions(self):
        path = audit.ROOT / "docs/evidence/echo-retention/default.jsonl"
        paced = [
            r
            for r in map(json.loads, path.read_bytes().splitlines())
            if r["mode"] == "paced"
        ]
        old, new = sorted(paced, key=lambda r: r["layout"]["journal_mode"])
        consumers.recovered(new, old)
        self.assertEqual(consumers.readers(old)[1], 12)
        self.assertEqual(consumers.readers(new)[1], 0)
        with self.assertRaisesRegex(ValueError, "concurrent"):
            consumers.readers(dict(new, reads=new["reads"][:1]))
        for patch in (
            dict(input_samples=1),
            dict(elapsed_us=59_999_999),
            dict(io=dict(new["io"], closed=[new["io"]["closed"][0], 0, 4096, 0])),
            dict(recovery=dict(new["recovery"], marker=False)),
        ):
            with self.assertRaises(ValueError):
                consumers.recovered(dict(new, **patch), old)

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
        closed = next(r for r in data["records"] if r["state"] == "closed")
        closed["merge"] = data["main"]
        with self.assertRaises(ValueError):
            consolidated(data)
        closed["merge"] = None
        del data["records"][1]["unsupported"]
        with self.assertRaises(ValueError):
            consolidated(data)

    def test_fanout_receipt(self):
        source = audit.ROOT / "docs/evidence/qualification-t8-fanout.json"
        data = json.loads(source.read_text(encoding="utf8"))
        self.assertIs(data["synthetic"], True)
        sizes = (8192, 20000, 32768, 65536, 100000)
        self.assertEqual(
            [(r["series"], r["active"]) for r in data["widths"]],
            [(n, width) for n in sizes for width in (16, 64, 256)],
        )
        for r in data["widths"]:
            width = r["active"]
            self.assertEqual((r["hz1"], r["hz2"]), (width // 2, width // 2))
            self.assertEqual(r["samples"], 3 * width)
            hot = r["history"]
            self.assertEqual(hot["batches"] + hot["lost"], r["batches"])
            self.assertLessEqual(hot["samples"], r["samples"])
            self.assertEqual(hot["last_us"] - hot["first_us"], hot["span_us"])
            self.assertLessEqual(hot["charged_bytes"], 64 << 20)
            for platform in ("windows", "linux"):
                self.assertEqual(len(r[platform]), 3)
                for timings in r[platform]:
                    self.assertEqual(len(timings), len(data["timing_order_us"]))
                    self.assertTrue(all(type(t) is int and t >= 0 for t in timings))
        losses = {}
        for r in data["pressure"]:
            ticks = r["ticks"]
            self.assertEqual([t["at_us"] for t in ticks], [0, 500000, 1000000, 1500000])
            self.assertEqual([t["requested"] for t in ticks], [64, 32, 64, 32])
            for t in ticks:
                self.assertEqual(t["read"] + t["dropped"] + t["evicted_ids"], t["requested"])
                self.assertEqual(t["evicted_batches"] > 0, t["evicted_ids"] > 0)
            hot = r["history"]
            self.assertEqual(hot["lost"] + hot["batches"], r["committed_batches"])
            self.assertLessEqual(hot["charged_bytes"], r["mib"] << 20)
            key = (r["series"], r["jobs"], r["mib"])
            self.assertNotIn(key, losses)
            losses[key] = tuple(sum(t[k] for t in ticks) for k in ("dropped", "evicted_ids"))
        self.assertEqual(
            [losses[n, 8, 12] for n in sizes],
            [(0, 0), (0, 0), (0, 32), (0, 96), (49, 85)],
        )
        self.assertEqual(losses[100000, 8, 64], (49, 0))
        self.assertEqual(losses[100000, 32, 12], (0, 138))
        self.assertEqual(losses[100000, 32, 64], (0, 0))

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
            ("session", "another lease"),
            ("receipt_sha256", "unknown"),
            ("window_us", [0, 1, 2, 3]),
            ("window_us", [0, True, 60000001, 60000002]),
            ("window_us", [0, 1, 60000001, 2]),
        ]:
            rows = pairs()
            rows[-1]["candidate"][key] = value
            with self.assertRaises(ValueError):
                paired(rows)
        with self.assertRaises(ValueError):
            paired(pairs()[:2])

    def test_overlapping_and_reused_windows(self):
        rows = pairs()
        rows[1]["candidate"]["window_us"][0] = 126_999_999
        with self.assertRaisesRegex(ValueError, "overlap"):
            paired(rows)
        rows = pairs()
        rows[0]["candidate"]["window_us"][0] = 62_999_999
        with self.assertRaisesRegex(ValueError, "overlap"):
            paired(rows)
        rows = pairs()
        rows[2]["candidate"]["receipt_sha256"] = rows[0]["baseline"]["receipt_sha256"]
        with self.assertRaisesRegex(ValueError, "reused"):
            paired(rows)

    def test_late_conflict_including_warmup_and_between_arms(self):
        rows = pairs()
        rows[-1]["busy_us"] = [[0, 1_000_000], [127_000_000, 129_000_000]]
        self.assertEqual(paired(rows)["cpu_percent"]["pairs"], 3)
        for interval in [[1_000_000, 1_000_001], [63_000_000, 64_000_000]]:
            rows[-1]["busy_us"] = [interval]
            with self.assertRaisesRegex(ValueError, "overlapping activity"):
                paired(rows)
        del rows[-1]["busy_us"]
        with self.assertRaisesRegex(ValueError, "inventory"):
            paired(rows)

    def test_bad_first_light_digest(self):
        with tempfile.TemporaryDirectory() as folder:
            raw = b'{"complete":true}'
            self.assertNotEqual(
                hashlib.sha256(raw).hexdigest(), first_light.HASHES[first_light.LAB]
            )
            Path(folder, first_light.LAB).write_bytes(raw)
            with self.assertRaises(ValueError):
                first_light.verify(Path(folder))

    def test_gpu_preflight_is_not_a_completed_window(self):
        rows = [
            {
                "trial": "one",
                "monotonic_ns": 1,
                "event": "requested",
                "source": "pnp",
                "sleeping_target": None,
            },
            {"trial": "one", "monotonic_ns": 2, "event": "locked", "source": "pnp"},
        ]
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder, "partial.jsonl")
            path.write_text("\n".join(map(json.dumps, rows)), encoding="utf8")
            self.assertIs(gpu_windows.review([path])[0]["excluded"], True)
            with self.assertRaises(ValueError):
                gpu_windows.review([path, path])
            rows.append(
                {"trial": "one", "monotonic_ns": 3, "event": "end", "incomplete": True}
            )
            path.write_text("\n".join(map(json.dumps, rows)), encoding="utf8")
            self.assertIs(gpu_windows.review([path])[0]["excluded"], True)
            rows[-1]["incomplete"] = False
            path.write_text("\n".join(map(json.dumps, rows)), encoding="utf8")
            with self.assertRaises((KeyError, ValueError)):
                gpu_windows.review([path])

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
