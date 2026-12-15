import unittest

from thermal_freshness import CPU, GPU, PROVIDER, SECOND, CpuContinuity, Publisher
from thermal_replay import binding, review


def packet(n, age, *, generation=1, quality="Good", value=72, gap=False):
    mono = (100 + 2 * n) * SECOND
    return dict(
        provider=PROVIDER, provider_version="0.1.0/SM2.1",
        sequence=n, generation=generation, gap=gap or n == 1,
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

    def test_invalid_packet_revokes_prior_status(self):
        self.send(1)
        with self.assertRaises(ValueError):
            self.send(2, value=float("inf"))
        self.assertEqual(self.clock.inspect(105 * SECOND), "hold")
