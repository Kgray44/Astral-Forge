import unittest

from thermal_freshness import CPU, GPU, PROVIDER, SECOND, Publisher
from thermal_replay import binding, review


def packet(n, age, *, generation=1, quality="Good", value=72, gap=False):
    mono = (100 + 2 * n) * SECOND
    return dict(
        provider=PROVIDER, sequence=n, generation=generation, gap=gap or n == 1,
        stamp=dict(mono_us=mono, utc_us=mono + 50 * SECOND, boot="b", run="r"),
        samples=[dict(id=CPU, age_us=age, quality=quality,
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
        device = dict(local_id=group, anchor={"Boot": {"boot": "b"}},
                      label="dGPU [#0]: NVIDIA GeForce RTX 5070 Laptop")
        metric = dict(id=GPU, source=PROVIDER, device=group, name="GPU Temperature",
                      kind="Gauge", taxonomy="vendor.temperature", state="Available",
                      description="HWiNFO SM2 type 1, current, observed",
                      unit="°C", original_unit="°C",
                      cadence=dict(default_us=2 * SECOND, stale_us=10 * SECOND))
        catalog = dict(provider=PROVIDER, devices=[device], metrics=[metric])
        self.assertIsNone(binding(catalog, GPU, "b"))
        metric["taxonomy"] = "gpu.temperature.core.report"
        self.assertEqual(binding(catalog, GPU, "b").expiry_us, 5 * SECOND)
        with self.assertRaises(ValueError):
            binding(catalog, GPU, "another-boot")
        metric["original_unit"] = "°F"
        with self.assertRaises(ValueError):
            binding(catalog, GPU, "b")
