"""Synthetic evidence for the offline battery comparison. No hardware access."""

from copy import deepcopy
import unittest

if __package__:
    from . import discharge as d
else:
    import discharge as d


def seal(arm):
    arm["receipt"] = d.fingerprint(arm["tape"])
    arm["alignment"] = d.fingerprint([arm["receipt"], arm["meter_receipt"],
                                      arm["publisher_receipt"], arm["points"]])


def study():
    plan = dict(scope="single-pack-discharge", synthetic=True, boot="boot-a", version="0.1.0/poclass.1",
                pack="a" * 64, environment="b" * 64, meter="c" * 64, protocol="d" * 64,
                baseline=None, candidate="e" * 64, low_pct=40, high_pct=85,
                maximum_us=100_000_000, duration_us=60_000_000,
                max_step_us=31_000_000, clock_us=10000,
                pack_error_mwh=1, meter_error_uj=1000000, full_mwh=60000)
    pack = plan["pack"]
    device = dict(label="Windows battery", local_id=pack, kind="Battery", state="Available",
                  anchor={"Boot": dict(boot=plan["boot"],
                                       key=d.SOURCE + "/" + d.sha256(pack.encode()).hexdigest())})
    metrics = [
        dict(name=k, description="Windows battery class", cadence=d.CADENCE.copy(),
             id=pack + ":" + k, original_id=k, device=pack, kind="Gauge",
             source=d.SOURCE, unit=v, original_unit=v, state="Available",
             taxonomy="battery.windows", semantics="battery.windows/" + k,
             verification="Observed", **{"class": "DriverReport"})
        for k, v in (d.FIELDS | d.OPTIONAL).items()
    ]
    pairs = []
    for i in range(3):
        pair = []
        for role in (("candidate", "baseline") if i % 2 else ("baseline", "candidate")):
            n = 2 * i + len(pair)
            begin = 200_000_000 * (1 + n)
            step = (120 + 5 * i) if role == "candidate" else 100
            common = dict(provider=d.SOURCE, provider_version=plan["version"], generation=n + 1)
            cat = dict(**common, devices=[deepcopy(device)], metrics=deepcopy(metrics), modes=["Poll"],
                       dependencies={"Windows battery class": "Available"}, conflicts=[],
                       privileges={"standard-user": "Available"})
            points, batches = [], []
            for j in range(3):
                t = begin + 30_000_000 * j + 1000000
                points.append(dict(publisher_us=t-3000, meter_us=t+400,
                                   meter_uj=j * step * 3600000))
                values = dict(PowerState=2, Capacity=47000 - 300*n - step*j,
                              FullChargedCapacity=60000, Voltage=16950, Rate=-120 * step)
                samples = [dict(id=pack + ":" + k, value={"Gauge": float(v)},
                                quality="Good", interval_us=0, uncertainty=None, age_us=40)
                           for k, v in values.items()]
                stamp = dict(boot=plan["boot"], run=str(n), mono_us=t+40,
                             utc_us=1_700_000_000_000_040+t)
                batches.append(dict(**common, stamp=stamp, sequence=j+2, gap=False,
                                    samples=samples))
            tape = dict(version=1, body=dict(id="local", closed=True, catalog=cat, batches=batches))
            pair.append(dict(role=role, package=plan[role], environment=plan["environment"],
                             meter=plan["meter"], checks=dict.fromkeys(d.CLEAR, True),
                             start_us=begin, end_us=t+10000, tape=tape, points=points,
                             plan_sha256=d.fingerprint(plan), receipt=d.fingerprint(tape),
                             meter_receipt=d.fingerprint(["meter", n]),
                             publisher_receipt=d.fingerprint(["publisher", n])))
            seal(pair[-1])
        pairs.append(pair)
    return dict(version=1, plan=plan, pairs=pairs)


class DischargeTests(unittest.TestCase):
    def test_actual_energy_intervals_and_order(self):
        result = d.compare(study())
        self.assertEqual(result["direction"], "higher")
        for source in result["candidate_minus_baseline"].values():
            self.assertAlmostEqual(source["mean_delta_w"], 3)
            self.assertAlmostEqual(source["sample_sd_w"], .6)
            self.assertLess(source["bounds_w"][0], 3)
            self.assertGreater(source["bounds_w"][1], 3)

    def test_deltas_must_exceed_combined_bounds(self):
        s = study()
        s["plan"]["pack_error_mwh"] = 15
        for pair in s["pairs"]:
            for arm in pair:
                arm["plan_sha256"] = d.fingerprint(s["plan"])
        self.assertEqual(d.compare(s)["direction"], "unresolved")

    def test_bad_pack_and_clock(self):
        for key, value in [("PowerState", 0), ("PowerState", 1), ("PowerState", 3),
                           ("PowerState", 4), ("PowerState", 10), ("Capacity", 0),
                           ("Capacity", True), ("Capacity", 2**32-1), ("Voltage", 0),
                           ("Rate", -2**31), ("Rate", 1), ("Rate", 0)]:
            with self.subTest(field=key, value=value):
                s = study()
                arm = s["pairs"][0][0]
                rows = arm["tape"]["body"]["batches"][1]["samples"]
                next(row for row in rows if row["id"].endswith(":" + key))["value"]["Gauge"] = value
                seal(arm)
                with self.assertRaises(ValueError):
                    d.compare(s)

    def test_closed_proof_rejects_mutations(self):
        for path, value in [
            ("id", "  "), ("catalog.metrics.0.cadence.stale_us", 60000),
            ("catalog.metrics.0.id", "overlap"), ("catalog.modes", ["OnDemand"]),
            ("catalog.devices.0.anchor.Boot.boot", "different"),
            ("catalog.devices.0.anchor.Boot.key", "changed"),
            ("catalog.metrics.1.original_unit", "relative"),
            ("catalog.metrics.1.verification", "Recorded"),
            ("catalog.metrics.1.original_id", "DesignedCapacity"),
            ("catalog.metrics.1.source", "system"),
            ("batches.1.gap", True), ("batches.1.stamp.run", "new"),
            ("batches.1.generation", 4), ("batches.1.sequence", 2),
            ("batches.1.stamp.utc_us", 1700000900000000),
            ("batches.1.samples.0.quality", "Stale"),
            ("batches.1.samples.0.age_us", 90_000_000),
            ("batches.1.samples.0.interval_us", 5000), ("closed", False),
        ]:
            with self.subTest(path=path):
                s = study()
                arm = s["pairs"][0][0]
                obj = arm["tape"]["body"]
                *parents, leaf = path.split(".")
                for part in parents:
                    obj = obj[int(part) if part.isdigit() else part]
                obj[leaf] = value
                seal(arm)
                with self.assertRaises(ValueError):
                    d.compare(s)

    def test_controls_and_meter(self):
        for field in d.CLEAR:
            s = study()
            s["pairs"][-1][-1]["checks"][field] = False
            with self.assertRaises(ValueError):
                d.compare(s)
        for change in (
            lambda a: a["points"][1].update(meter_us=a["start_us"]),
            lambda a: a["points"][1].update(publisher_us=a["points"][0]["publisher_us"]),
            lambda a: a["points"][2].update(meter_uj=9999999999),
            lambda a: a["points"].pop(),
            lambda a: a.update(start_us=1),
            lambda a: a.update(receipt="c"*64),
            lambda a: a.update(environment="a"*64),
            lambda a: a.update(package=None),
            lambda a: a.update(meter_receipt=a["publisher_receipt"]),
            lambda a: a.update(plan_sha256="0"*64),
        ):
            s = study()
            arm = s["pairs"][0][1]
            change(arm)
            if arm["receipt"] != "c"*64:
                seal(arm)
            with self.assertRaises(ValueError):
                d.compare(s)

    def test_timing_resolution_and_exclusions(self):
        self.assertEqual(d.watts(36_000_000, 12_000_000, 1_000_000, 100)[0], 3)
        with self.assertRaises(ValueError):
            d.watts(2, 12_000_000, 1, 100)
        for change in (lambda s: s["pairs"].pop(), lambda s: s["pairs"][1].reverse(),
                       lambda s: s["pairs"][1].pop(), lambda s: s["plan"].update(low_pct=55)):
            s = study()
            change(s)
            with self.assertRaises(ValueError):
                d.compare(s)

    def test_raw_stamp_discontinuity_is_not_overridden_by_meter_error(self):
        for drift in (500000, 500001, -500001):
            s = study()
            s["plan"]["clock_us"] = 300000
            for pair in s["pairs"]:
                for arm in pair:
                    arm["plan_sha256"] = d.fingerprint(s["plan"])
            arm = s["pairs"][0][0]
            for batch in arm["tape"]["body"]["batches"][1:]:
                batch["stamp"]["utc_us"] += drift
            seal(arm)
            if drift == 500000:
                d.compare(s)
            else:
                with self.assertRaisesRegex(ValueError, "discontinuity"):
                    d.compare(s)
        s = study()
        arm = s["pairs"][0][0]
        for batch in arm["tape"]["body"]["batches"]:
            batch["sequence"] -= 1
        seal(arm)
        with self.assertRaisesRegex(ValueError, "continuity"):
            d.compare(s)

    def test_exact_boundary_in_both_directions(self):
        for reverse in (True, False):
            s = study()
            s["plan"]["clock_us"] = 75000
            for pair in s["pairs"]:
                for arm in pair:
                    arm["plan_sha256"] = d.fingerprint(s["plan"])
                    drop = 804 if (arm["role"] == "candidate") != reverse else 796
                    for i, batch in enumerate(arm["tape"]["body"]["batches"]):
                        for sample in batch["samples"]:
                            if sample["id"].endswith(":Capacity"):
                                sample["value"]["Gauge"] = 47000 - i * drop // 2
                        arm["points"][i]["meter_uj"] = i * drop * 1800000
                    seal(arm)
            report = d.compare(s)
            self.assertTrue(report["synthetic"])
            self.assertEqual(report["direction"], "unresolved")
            self.assertIn(0, report["candidate_minus_baseline"]["pack"]["bounds_w"])

    def test_duplicates_and_unknown_samples(self):
        for variant in ("duplicate", "reuse", "unknown", "sample", "alignment"):
            with self.subTest(case=variant):
                s = study()
                arm = s["pairs"][0][0]
                body = arm["tape"]["body"]
                if variant == "duplicate":
                    body["catalog"]["metrics"].append(body["catalog"]["metrics"][0])
                elif variant == "reuse":
                    body["catalog"]["metrics"][-1]["id"] = body["catalog"]["metrics"][0]["id"]
                elif variant == "unknown":
                    body["batches"][0]["samples"].append({"id": "unmapped"})
                elif variant == "sample":
                    rows = body["batches"][0]["samples"]
                    rows.append(rows[0])
                seal(arm)
                if variant == "alignment":
                    arm["points"][0]["meter_us"] += 1
                with self.assertRaises(ValueError):
                    d.compare(s)


if __name__ == "__main__":
    # Exercise the wire format with the repository SDK on both hosted systems.
    import json
    import subprocess

    fixture = study()
    d.compare(fixture)
    subprocess.run(["cargo", "run", "--quiet", "--locked", "--manifest-path",
                    "qualification/Cargo.toml", "--example", "pack_decode"],
                   input=json.dumps(fixture).encode(), check=True, timeout=90)
