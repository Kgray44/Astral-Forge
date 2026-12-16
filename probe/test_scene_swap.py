import unittest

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
