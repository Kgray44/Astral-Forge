"""Synthetic process fixtures. No sampling of the test host."""

from types import SimpleNamespace
import unittest

if __package__:
    from . import cost_windows as cost
else:
    import cost_windows as cost


class Fixture:
    def __init__(self, index=0, mode="spatial"):
        self.now = 100_000_000 + 40_000_000 * index
        self.arm = f"arm-{index}"
        self.mode = mode
        self.step = 250_000
        self.running = True
        self.pid = 42
        self.birth = 1.0
        self.members = []
        self.ok = True
        self.kept = []

    def sleep(self, seconds):
        assert seconds == 0.25
        self.now += self.step

    def state(self):
        return self.arm, self.mode, *cost.STATES[self.mode]

    def children(self, recursive):
        assert recursive
        return self.members

    def is_running(self):
        return self.running

    def create_time(self):
        return self.birth

    def cpu_times(self):
        return SimpleNamespace(user=self.now / 2_000_000, system=1)

    def num_handles(self):
        return 8

    def memory_info(self):
        return SimpleNamespace(rss=65536)

    def io_counters(self):
        return SimpleNamespace(write_bytes=self.now // 1000)

    def capture(self, **overrides):
        opts = dict(
            verify=lambda: self.ok,
            state=self.state,
            clock=lambda: self.now,
            sleep=self.sleep,
            retain=self.kept.append,
        )
        return cost.observe(self.arm, self.mode, self, 4, **(opts | overrides))


def entry(index):
    obs = Fixture(index).capture()
    begin = obs["ready_us"]
    return dict(
        complete=True,
        admitted=True,
        isolated=True,
        cleanup_verified=True,
        session="boot-lease",
        receipt_sha256=f"{index + 1:064x}",
        window_us=[
            begin - 1,
            begin + 10_000_000,
            begin + 30_000_000,
            begin + 31_000_000,
        ],
        mode="standard",
        environment="fixture",
        workload="idle",
        duration_us=20_000_000,
        logical_cpus=4,
        ui=obs["mode"],
        config="matched",
        observation=obs,
    )


def trials():
    return [
        dict(id=str(i), busy_us=[], baseline=entry(a), candidate=entry(b))
        for i, (a, b) in enumerate([(0, 1), (3, 2), (4, 5)])
    ]


class ObservationTests(unittest.TestCase):
    def test_states_and_normalization(self):
        for mode in cost.STATES:
            p = Fixture(mode=mode)
            obs = p.capture()
            self.assertEqual(len(p.kept), 121)
            self.assertEqual(len(obs["points"]), 81)
            self.assertEqual(
                cost.summarize(obs),
                dict(cpu_percent=12.5, rss_bytes=65536, handles=8, write_bytes=20000),
            )

    def test_descendants(self):
        p = Fixture()
        child = Fixture()
        child.pid = 47
        p.members = [child]

        def advance(seconds):
            p.sleep(seconds)
            child.sleep(seconds)

        self.assertEqual(
            cost.summarize(p.capture(sleep=advance)),
            dict(cpu_percent=25, rss_bytes=131072, handles=16, write_bytes=40000),
        )

    def test_each_check_including_last(self):
        for end in (0, 39, 41, 87, 121):
            p = Fixture(mode="minimized")
            with self.assertRaises(InterruptedError):
                p.capture(
                    state=lambda: (
                        p.state()
                        if len(p.kept) < end
                        else (p.arm, p.mode, "iconic", False, False)
                    )
                )
            self.assertEqual(len(p.kept), end)

    def test_refuse_stale_or_ambiguous_ack(self):
        for invalid in [
            ("earlier", "tray", "destroyed", True, False),
            ("arm-0", "tray", "destroyed", True, True),
            ("arm-0", "tray", "destroyed", 1, False),
            None,
        ]:
            with self.assertRaises(InterruptedError):
                Fixture(mode="tray").capture(state=lambda: invalid)
        for stale in (False, None, 1):
            with self.assertRaises(InterruptedError):
                Fixture().capture(verify=lambda: stale)

    def test_process_changes_and_delays(self):
        for change in [
            dict(birth=2),
            dict(pid=5),
            dict(running=False),
            dict(members=[Fixture()]),
            dict(step=500001),
            dict(step=0),
            dict(io_counters=lambda: SimpleNamespace(write_bytes=0)),
        ]:
            p = Fixture()

            def change_tree(seconds):
                if len(p.kept) == 60:
                    p.__dict__.update(change)
                p.sleep(seconds)

            with self.assertRaises(ValueError):
                p.capture(sleep=change_tree)
            self.assertEqual(len(p.kept), 60)

    def test_access_denied(self):
        def denied():
            raise PermissionError()

        p = Fixture()
        p.num_handles = denied
        with self.assertRaises(PermissionError):
            p.capture()

    def test_matched_order_and_nulls(self):
        rows = trials()
        self.assertEqual(cost.compare(rows)["cpu_percent"]["pairs"], 3)
        self.assertIsNone(cost.compare(rows)["energy_j"]["mean_delta"])
        self.assertNotIn("cpu_percent", rows[0]["baseline"])

    def test_exclusions(self):
        for fault in (
            "gap",
            "partial",
            "warmup",
            "state",
            "overlap",
            "receipt",
            "busy",
            "short",
            "order",
            "total",
            "cleanup",
            "clock",
            "reset",
            "count",
        ):
            rows = trials()
            r = rows[0]["candidate"]
            obs = r["observation"]
            if fault == "gap":
                del obs["points"][1:4]
            if fault == "partial":
                r["complete"] = False
            if fault == "warmup":
                del obs["warmup"][3:6]
            if fault == "state":
                obs["mode"] = "tray"
            if fault == "overlap":
                r["window_us"][0] = 130_000_000
            if fault == "receipt":
                obs["arm"] = "arm-0"
            if fault == "busy":
                rows[-1]["busy_us"] = [[110_000_000, 111_000_000]]
            if fault == "short":
                obs["points"].pop()
            if fault == "order":
                rows[1]["candidate"], rows[1]["baseline"] = (
                    rows[1]["baseline"],
                    rows[1]["candidate"],
                )
            if fault == "total":
                r["cpu_percent"] = 0
            if fault == "cleanup":
                r["cleanup_verified"] = False
            if fault == "clock":
                r["window_us"][1] -= 1
            if fault == "reset":
                obs["points"][-1][-1] = 0
            if fault == "count":
                obs["logical_cpus"] = True
            with self.subTest(fault=fault), self.assertRaises(ValueError):
                cost.compare(rows)
