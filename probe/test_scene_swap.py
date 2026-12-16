import unittest

from scene_activity import STATES, activity
from scene_swap import (
    ACK, AGGREGATE, DISPLAY, MEMBERS, PIPE, SEND, SUBMIT, SURFACE,
    correlate, identifier, spacing,
)


def frame(i):
    key = -(1 << 60) + i
    ts = 1000 + i * 100

    def event(step, offset, fields):
        return dict(pid=1 if step == SUBMIT else 2, ts=ts + offset, tid=3,
                    name="Graphics.Pipeline", cat="graphics.pipeline", ph="X",
                    args={PIPE: {"step": step, **fields}})

    return [event(SUBMIT, 0, {SURFACE: str(key)}),
            event(AGGREGATE, 10, {DISPLAY: i + 1, MEMBERS: [key, 200 + i]}),
            event(SEND, 20, {DISPLAY: str(i + 1)}),
            event(ACK, 30, {DISPLAY: i + 1})]


def join(events):
    return correlate(events, 1, 2, 900, 1500, [True, True])


class Pipeline(unittest.TestCase):
    def test_signed_adjacent(self):
        pairs, missed = join((frame(0) + frame(1))[::-1])
        self.assertEqual(pairs, [(1000, 1030), (1100, 1130)])
        self.assertFalse(missed)
        self.assertEqual(spacing([100, 200, 500]), [0.1, 0.3, 0.3])

    def test_id(self):
        for n in [True, 3.0, -1, 0, " 33", "01", 1 << 63, -(1 << 63) - 1, None]:
            with self.assertRaises(ValueError):
                identifier(n)

    def test_missing_not_substituted(self):
        pairs, gaps = join(frame(0)[:-1] + frame(1))
        self.assertEqual(pairs, [(1100, 1130)])
        self.assertEqual(gaps, {"missing_send_or_ack": 1})
        self.assertEqual(join(frame(0)[:1] + frame(1))[1], {"no_aggregation": 1})

    def test_many_aggregations(self):
        extra = frame(2)[1]
        extra["args"][PIPE][MEMBERS] = [-(1 << 60)]
        self.assertEqual(join(frame(0) + frame(1) + [extra])[1], {"multiple_aggregations": 1})

    def test_invalid(self):
        for i, changes in [(1, dict(pid=3)), (2, dict(ts=1001)), (3, dict(ph="I")),
                           (1, dict(cat="other")), (0, dict(pid=4)), (3, dict(ts=1200))]:
            events = frame(0) + frame(1)
            events[i].update(changes)
            with self.assertRaises(ValueError):
                join(events)
        for e in frame(0):
            with self.assertRaises(ValueError):
                join(frame(0) + frame(1) + [e])

    def test_collisions(self):
        for n in (0, 1):
            events = frame(0) + frame(1)
            events[1]["args"][PIPE][MEMBERS].append(-(1 << 60) + n)
            with self.assertRaises(ValueError):
                join(events)
        with self.assertRaises(ValueError):
            join(frame(0) + frame(1) + [dict(frame(0)[0], pid=3)])

    def test_field_eight(self):
        events = frame(0) + frame(1)
        first = events[1]["args"][PIPE]
        first["aggregated_frames_ids"] = first.pop(MEMBERS)
        self.assertEqual(join(events), join(frame(0) + frame(1)))
        first[MEMBERS] = first["aggregated_frames_ids"]
        with self.assertRaises(ValueError):
            join(events)


class Activity(unittest.TestCase):
    def setUp(self):
        self.events = []
        self.brackets = {}
        for i, state in enumerate(STATES):
            start = 1_000_000 + 6_000_000 * i
            for edge, stamp in [("Start", start), ("End", start + 4_100_000)]:
                name = "forgeCycle1." + state + edge
                self.brackets[name] = (stamp * 1000 - 500, stamp * 1000 + 500)
                self.events.append(dict(ts=stamp, name=name, pid=1, tid=2,
                                        cat="blink.user_timing"))
            if state != "minimized":
                self.submit(start + 500_000)
                self.submit(start + 3_499_999)

    def submit(self, ts):
        self.events.append(dict(frame(len(self.events))[0], ts=ts))

    def report(self):
        return activity(self.events[::-1], 1, 1, self.brackets)["windows"]

    def test_silent_only_with_both_visible_controls(self):
        a = self.report()
        self.assertEqual([a[k]["submits"] for k in STATES], [2, 0, 2])
        self.assertIsNone(a["minimized"]["spacing_ms"])
        for pos in (2, 3, 8, 9):
            old = self.events[pos]
            self.events[pos] = dict(old, pid=5)
            with self.assertRaises(ValueError):
                self.report()
            self.events[pos] = old

    def test_minimized_activity_is_reported(self):
        for ts in (7_499_999, 7_500_000, 10_500_000):
            self.submit(ts)
        self.assertEqual(self.report()["minimized"], dict(submits=1, spacing_ms=None))
        self.submit(7_525_000)
        self.assertEqual(self.report()["minimized"]["spacing_ms"], [25, 25, 25])

    def test_missing_marker_or_wrong_owner(self):
        original = self.events.pop(4)
        with self.assertRaises(ValueError):
            self.report()
        for change in (dict(pid=2), dict(tid=3), dict(ts=True), dict(cat="other"),
                       dict(name="forgeCycle2.minimizedStart"), dict(ts=7_200_000)):
            self.events.append(dict(original, **change))
            with self.assertRaises(ValueError):
                self.report()
            self.events.pop()
        self.events.extend([original, original])
        with self.assertRaises(ValueError):
            self.report()

    def test_stalled_or_inconsistent_clocks(self):
        k = "forgeCycle1.minimizedEnd"
        for stamp in (10_990_000, 12_600_000):
            self.events[5]["ts"] = stamp
            self.brackets[k] = (stamp * 1000, stamp * 1000 + 5)
            with self.assertRaises(ValueError):
                self.report()
        self.events[5]["ts"] = 11_100_000
        with self.assertRaises(ValueError):
            self.report()

    def test_duplicate_invalid_or_ambiguous_submission(self):
        for change in (dict(ts=1_510_000), dict(ph="I"), dict(tid=False)):
            self.events.append(dict(self.events[2], **change))
            with self.assertRaises(ValueError):
                self.report()
            self.events.pop()
        self.submit(self.events[2]["ts"])
        with self.assertRaises(ValueError):
            self.report()
