import unittest
from native_pairs import summarize


def frame(seq, t, quality="Measured", value=0):
    return dict(
        seq=seq,
        version=1,
        run=1,
        utc=t,
        mono=t,
        gap=seq == 1,
        metrics={"busy": dict(quality=quality, value=value, unit="%")},
    )


class Alignment(unittest.TestCase):
    def test_elapsed_and_validity(self):
        batches = [
            frame(1, 0),
            frame(2, 1000),
            frame(3, 2000, "Stale", 5),
            frame(4, 3000),
        ]
        report = summarize(
            batches,
            [
                dict(t=0, busy=5),
                dict(t=1.01, busy=3),
                dict(t=2, busy=9),
                dict(t=3, busy=None),
            ],
        )
        self.assertEqual(report["pairs"], 3)
        self.assertEqual(report["max_offset_ms"], 10)
        self.assertEqual(report["metrics"]["busy"]["count"], 1)
        self.assertEqual(report["metrics"]["busy"]["median_abs"], 3)
        self.assertIsNone(report["metrics"]["zone"]["median_abs"])

    def test_gaps_ambiguity_and_strict_cutoff(self):
        for batches, times in [
            ([frame(1, 0), frame(2, 1000)], [1.5]),
            ([frame(1, 0), frame(3, 1000)], [1]),
            ([frame(1, 0), dict(frame(2, 1000), gap=True)], [1]),
            ([frame(1, 0), frame(2, 1000)], [0.95, 1.05]),
            ([frame(1, 0), frame(2, 1000), frame(3, 1800)], [1.4]),
        ]:
            self.assertEqual(summarize(batches, [dict(t=t) for t in times])["pairs"], 0)

    def test_incompatible_streams(self):
        for row in [
            dict(run=9),
            dict(version=2),
            dict(mono=0),
            dict(metrics={"busy": dict(unit="MHz")}),
        ]:
            with self.assertRaises(ValueError):
                summarize([frame(1, 0), dict(frame(2, 1000), **row)], [dict(t=1)])
