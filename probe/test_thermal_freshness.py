import hashlib
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from thermal_freshness import CPU, GPU, PROVIDER, SECOND, CpuContinuity, Publisher
from thermal_replay import binding, replay, review


def packet(n, age, *, generation=1, quality="Good", value=72, gap=False):
    mono = (100 + 2 * n) * SECOND
    return dict(
        provider=PROVIDER, provider_version="0.1.0/SM2.1",
        sequence=n, generation=generation, gap=gap or n == 1,
        stamp=dict(mono_us=mono, utc_us=mono + 50 * SECOND, boot="b", run="r"),
        samples=[dict(id=CPU, age_us=age, interval_us=0, quality=quality,
                      value=None if value is None else {"Gauge": value})],
    )


class ThermalFreshness(unittest.TestCase):
    def setUp(self):
        self.feed = Publisher(CPU, 2 * SECOND, 10 * SECOND)

    def test_elapsed_transport_and_silence_count_at_exact_boundary(self):
        first = packet(1, 2_404_311)
        self.assertEqual(self.feed.update(first), 72)
        deadline = first["stamp"]["mono_us"] + 5 * SECOND - 2_404_311
        self.assertEqual(self.feed.read(deadline - 1), 72)
        self.assertIsNone(self.feed.read(deadline))
        self.assertIsNone(self.feed.read(deadline - 1))
        self.assertIsNone(self.feed.update(packet(2, 4_404_311)))

    def test_frozen_tick_silence_and_unchanged_temperature(self):
        self.assertEqual(self.feed.update(packet(1, SECOND)), 72)
        self.assertEqual(self.feed.update(packet(2, 3 * SECOND)), 72)
        self.assertIsNone(self.feed.update(packet(3, 5 * SECOND)))
        self.assertEqual(self.feed.update(packet(4, SECOND)), 72)
        self.assertEqual(self.feed.update(packet(5, SECOND)), 72)

    def test_silence_between_two_current_samples_remains_visible(self):
        result = review([packet(1, 1_100_000), packet(3, SECOND, gap=True)])
        self.assertEqual(result["silent_expiries"], 1)
        self.assertEqual(result["cpu_current"], 2)

    def test_gone_is_immediate_and_replay_cannot_bridge_loss(self):
        self.feed.update(packet(1, SECOND))
        loss = packet(2, SECOND, quality="Gone", value=None, gap=True)
        self.assertIsNone(self.feed.update(loss))
        self.assertIsNone(self.feed.read(loss["stamp"]["mono_us"]))
        self.assertIsNone(self.feed.update(packet(3, 5 * SECOND)))
        recovered = packet(3, SECOND, generation=2, gap=True)
        with self.assertRaises(ValueError):
            self.feed.update(recovered)
        result = review([packet(1, SECOND), loss, None, recovered])
        self.assertEqual(result["cpu_current"], 2)
        self.assertEqual(result["generations"], 2)
        self.assertEqual(result["cleared"], 1)
        self.assertEqual(result["gaps"], 3)
        recovered["gap"] = False
        with self.assertRaises(ValueError):
            review([packet(1, SECOND), loss, recovered])

    def test_clocks_identity_and_bad_input_clear_previous(self):
        for field, value in (("boot", "new"), ("run", "other"),
                             ("mono_us", 5), ("utc_us", 20)):
            with self.subTest(field=field):
                feed = Publisher(CPU, 2 * SECOND, 10 * SECOND)
                feed.update(packet(1, SECOND))
                row = packet(2, SECOND)
                row["stamp"][field] = value
                with self.assertRaises(ValueError):
                    feed.update(row)
                self.assertIsNone(feed.read(104 * SECOND))
        for age in (-1, True, 999 * SECOND, float("nan")):
            with self.assertRaises(ValueError):
                Publisher(CPU, SECOND, 10 * SECOND).update(packet(1, age))

    def test_period_and_provider_expiry_both_bound_display(self):
        self.assertEqual(Publisher(CPU, SECOND, 10 * SECOND).expiry_us, 3 * SECOND)
        self.assertEqual(Publisher(CPU, 6 * SECOND, 10 * SECOND).expiry_us, 10 * SECOND)
        self.assertIsNone(self.feed.update(packet(1, 5 * SECOND)))
        with self.assertRaises(ValueError):
            Publisher("zone", 2 * SECOND, 10 * SECOND)

    def test_mobile_gpu_label_alone_cannot_promote_an_older_catalog(self):
        group = GPU.split(":")[0]
        key = PROVIDER + "/" + hashlib.sha256(group.encode("ascii")).hexdigest()
        device = dict(local_id=group, kind="Sensor", state="Available",
                      anchor={"Boot": {"boot": "b", "key": key}},
                      label="dGPU [#0]: NVIDIA GeForce RTX 5070 Laptop")
        metric = dict(id=GPU, original_id=GPU.split(":")[1], source=PROVIDER, device=group, name="GPU Temperature",
                      kind="Gauge", taxonomy="vendor.temperature", state="Available",
                      semantics="gpu.temperature.core.report/01000000.current", verification="Observed",
                      description="HWiNFO SM2 type 1, current, observed",
                      unit="°C", original_unit="°C",
                      cadence=dict(default_us=2 * SECOND, stale_us=10 * SECOND,
                                   min_us=SECOND, max_us=60 * SECOND))
        catalog = dict(provider=PROVIDER, provider_version='0.1.0/SM2.1',
                       devices=[device], metrics=[metric], dependencies={"HWiNFO_SENS_SM2": "Available"})
        self.assertIsNone(binding(catalog, GPU, "b"))
        metric["taxonomy"] = "gpu.temperature.core.report"
        self.assertEqual(binding(catalog, GPU, "b").expiry_us, 5 * SECOND)
        with self.assertRaises(ValueError):
            binding(catalog, GPU, "another-boot")
        for obj, field, wrong in (
            (catalog, "provider_version", "other"),
            (device["anchor"]["Boot"], "key", "other"),
            (catalog["dependencies"], "HWiNFO_SENS_SM2", "Denied"),
            (metric, "semantics", "other"),
            (metric, "verification", "Unsupported"),
            (metric, "original_id", "01000000.maximum"),
            (metric["cadence"], "default_us", 8 * SECOND),
            (device, "kind", "Gpu"),
        ):
            with self.subTest(field=field):
                original = obj[field]
                obj[field] = wrong
                with self.assertRaises(ValueError):
                    binding(catalog, GPU, "b")
                obj[field] = original
        metric["original_unit"] = "°F"
        with self.assertRaises(ValueError):
            binding(catalog, GPU, "b")

    def test_malformed_packets_clear_last_reading(self):
        for key, val in (("gap", 0), ("provider_version", "other"),
                         ("sequence", True), ("generation", False)):
            feed = Publisher(CPU, 2 * SECOND, 10 * SECOND)
            self.assertEqual(feed.update(packet(1, SECOND)), 72)
            b = packet(2, SECOND)
            b[key] = val
            with self.assertRaises(ValueError):
                feed.update(b)
            self.assertIsNone(feed.read(104 * SECOND))
        b = packet(1, SECOND)
        b["samples"][0]["interval_us"] = 1
        with self.assertRaises(ValueError):
            self.feed.update(b)
        b = packet(1, SECOND)
        b["samples"][0]["value"]["Counter"] = 2
        with self.assertRaises(ValueError):
            self.feed.update(b)

    def test_file_review_rejects_incomplete_watch_and_open_tapes(self):
        with TemporaryDirectory() as root:
            tape = Path(root) / "test.json"
            tape.write_text(json.dumps({"version": 1, "body": {"closed": False}}))
            with self.assertRaises(ValueError):
                replay(tape)
            log = tape.with_suffix(".jsonl")
            row = dict(time_ns=1, state="Good", reply={"Ok": {"Batch": packet(1, SECOND)}},
                       health={"Ok": {"Health": dict(state="Available",
                               diagnostics={"polling_period_raw": 2000})}})
            end = {"time_ns": 2, "exit": 0, "stop": {"Ok": "Stopped"}}
            log.write_text(json.dumps(row) + "\n" + json.dumps(end))
            self.assertEqual(replay(log)["scope"], "timing only")
            bad_health = dict(row["health"]["Ok"]["Health"], last_fault="Timeout")
            for invalid in (dict(row, health={"Ok": {"Health": bad_health}}),
                            dict(row, state="Gone"), dict(row, sample=row["reply"]),
                            dict(row, health={"Ok": {"Health": dict(state="Stale",
                                diagnostics={"polling_period_raw": 2000})}})):
                log.write_text(json.dumps(invalid) + "\n" + json.dumps(end))
                with self.assertRaises(ValueError):
                    replay(log)
            for bad_end in (dict(end, time_ns=1), dict(end, exit=False), dict(end, time_ns="3")):
                log.write_text(json.dumps(row) + "\n" + json.dumps(bad_end))
                with self.assertRaises(ValueError):
                    replay(log)
            log.write_text(json.dumps(row))
            with self.assertRaises(ValueError):
                replay(log)
            end["exit"] = 1
            log.write_text(json.dumps(row) + "\n" + json.dumps(end))
            with self.assertRaises(ValueError):
                replay(log)


    def test_selected_catalog_fields_and_file_bounds(self):
        devices, metrics = [], []
        b = packet(1, SECOND)
        b["samples"].append(dict(b["samples"][0], id=GPU))
        for key, label, name, taxonomy in (
            (CPU, "CPU [#0]: AMD Ryzen AI 7 350: Enhanced", "CPU (Tctl/Tdie)",
             "cpu.temperature.tctl_tdie.report"),
            (GPU, "dGPU [#0]: NVIDIA GeForce RTX 5070 Laptop", "GPU Temperature",
             "gpu.temperature.core.report"),
        ):
            group, original = key.split(":")
            anchor = PROVIDER + "/" + hashlib.sha256(group.encode()).hexdigest()
            devices.append(dict(local_id=group, label=label, state="Available", kind="Sensor",
                                anchor={"Boot": {"boot": "b", "key": anchor}}))
            metrics.append(dict(id=key, source=PROVIDER, original_id=original, device=group,
                                name=name, taxonomy=taxonomy, semantics=taxonomy + "/" + original,
                                kind="Gauge", state="Available", verification="Recorded",
                                unit="°C", original_unit="°C",
                                description="HWiNFO SM2 type 1, current, observed",
                                cadence=dict(min_us=SECOND, default_us=2 * SECOND,
                                             max_us=60 * SECOND, stale_us=10 * SECOND)))
        catalog = dict(generation=1, provider=PROVIDER, provider_version=b["provider_version"],
                       metrics=metrics, devices=devices, dependencies={"HWiNFO_SENS_SM2": "Available"})
        body = dict(id="local", catalog=catalog, closed=True, batches=[b])
        with TemporaryDirectory() as root:
            p = Path(root) / "test.json"

            def read(v, record):
                p.write_text(json.dumps({"version": v, "body": record}))
                return replay(p)

            valid = read(1, body)
            self.assertEqual((valid["scope"], valid["cpu_current"], valid["gpu_current"]),
                             ("catalog", 1, 1))
            for v, bad in ((True, body), (1, dict(body, id=" ")), (1, dict(body, id="a"*513)),
                           (1, dict(body, id="a\x00b")), (1, dict(body, id="a\x7fb")),
                           (1, dict(body, closed=False)), (1, dict(body, batches=[])),
                           (1, dict(body, batches=[{}]*4097))):
                with self.assertRaises(ValueError):
                    read(v, bad)
            with p.open("wb") as out:
                out.truncate((8 << 20) + 1)
            with self.assertRaisesRegex(ValueError, "Oversize"):
                replay(p)


class TimingVeto(unittest.TestCase):
    def setUp(self):
        self.feed = Publisher(CPU, 2 * SECOND, 10 * SECOND)
        self.clock = CpuContinuity()

    def send(self, i, age=SECOND, delay=0, **kw):
        b = packet(i, age, **kw)
        return self.clock.update(self.feed, b, b["stamp"]["mono_us"] + delay)

    def test_distinct_ticks_then_independent_silence(self):
        for i in range(1, 5):
            self.assertEqual(self.send(i), "warming")
        self.assertEqual(self.send(5), "tracking")
        self.assertEqual(self.send(6, 3 * SECOND), "tracking")
        deadline = self.feed.tick + 5 * SECOND
        self.assertEqual(self.clock.inspect(deadline - 1), "tracking")
        self.assertEqual(self.clock.inspect(deadline), "hold")
        self.assertEqual(self.send(7, 5 * SECOND), "hold")
        self.assertEqual(self.send(8), "warming")

    def test_delivery_cost_and_direct_read_of_old_data(self):
        self.assertEqual(self.send(1, 2 * SECOND, SECOND - 1), "warming")
        self.assertEqual(self.send(2, 2 * SECOND, SECOND), "hold")
        self.assertEqual(self.send(3, 3 * SECOND), "hold")
        self.assertEqual(self.feed.value, 72)
        self.assertEqual(self.send(4), "warming")
        self.assertEqual(self.clock.advances, 0)

    def test_gap_duplicate_and_loss_cannot_advance(self):
        self.send(1)
        self.send(2, 3 * SECOND)
        self.assertEqual(self.clock.advances, 0)
        self.send(3)
        self.assertEqual(self.clock.advances, 0)
        self.send(4)
        self.assertEqual(self.clock.advances, 1)
        self.send(5, gap=True)
        self.assertEqual(self.clock.advances, 0)
        self.assertEqual(self.send(6, quality="Gone", value=None), "hold")
        self.feed = Publisher(CPU, 2 * SECOND, 10 * SECOND)
        self.assertEqual(self.send(7, 5 * SECOND, generation=2, gap=True), "hold")
        self.assertEqual(self.send(8, generation=2), "warming")

    def test_three_second_poll_step_is_fresh_but_restarts_continuity(self):
        self.send(1, 2 * SECOND)
        self.send(2, 2 * SECOND)
        self.assertEqual(self.clock.advances, 1)
        self.assertEqual(self.send(3, SECOND), "warming")
        self.assertEqual(self.clock.advances, 0)
        self.assertEqual(self.feed.value, 72)

    def test_reject_rollback_and_replayed_poll_on_rebind(self):
        self.send(1, 0)
        self.feed = Publisher(CPU, 2 * SECOND, 10 * SECOND)
        self.assertEqual(self.send(2, 2 * SECOND, gap=True, generation=2), "hold")
        self.assertEqual(self.send(3, generation=2), "warming")
        with self.assertRaises(ValueError):
            self.clock.inspect(1)
        self.assertEqual(self.clock.inspect(107 * SECOND), "hold")

    def test_fractional_tick_cannot_recover_on_reprojection(self):
        first = packet(1, SECOND)
        first["stamp"]["utc_us"] += 1
        self.assertEqual(self.clock.update(self.feed, first, 102 * SECOND), "hold")
        self.assertEqual(self.send(2, 3 * SECOND), "hold")
        self.assertEqual(self.send(3), "warming")

    def test_invalid_packet_revokes_prior_status(self):
        self.send(1)
        with self.assertRaises(ValueError):
            self.send(2, value=float("inf"))
        self.assertEqual(self.clock.inspect(105 * SECOND), "hold")
