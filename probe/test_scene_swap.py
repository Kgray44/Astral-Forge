import unittest

from scene_activity import STATES, activity, arrow_id, check_visits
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
        self.visits = {}
        for i, state in enumerate(STATES):
            start = 1_000_000 + 6_000_000 * i
            self.visits[state] = [
                (v * 1000, v * 1000 + 50)
                for v in range(start - 100_000, start + 4_300_000, 100_000)
            ]
            for edge, stamp in [("Start", start), ("End", start + 4_100_000)]:
                name = "forgeCycle1." + state + edge
                self.brackets[name] = (stamp * 1000 - 500, stamp * 1000 + 500)
                self.events.append(dict(ts=stamp, name=name, pid=1, tid=2,
                                        cat="blink.user_timing"))
            if state != "minimized":
                self.submit(start + 500_000)
                self.submit(start + 3_499_999)

        self.edges = len(self.events)
        for start in (1_000_000, 13_000_000):
            for i in range(1, 10):
                self.submit(start + 500_000 + 300_000 * i)

    def submit(self, ts):
        self.events.append(dict(frame(len(self.events))[0], ts=ts))

    def report(self):
        return activity(self.events[::-1], 1, 1, self.brackets, self.visits)["windows"]

    def test_silent_only_with_both_visible_controls(self):
        a = self.report()
        self.assertEqual([a[k]["submits"] for k in STATES], [11, 0, 11])
        self.assertIsNone(a["minimized"]["spacing_ms"])
        for pos in (self.edges, self.edges + 4, self.edges + 9, self.edges + 13):
            old = self.events[pos]
            self.events[pos] = dict(old, pid=5)
            with self.assertRaises(ValueError):
                self.report()
            self.events[pos] = old

    def test_minimized_activity_is_reported(self):
        for ts in (7_499_999, 7_500_000, 10_500_000):
            self.submit(ts)
        self.assertEqual(self.report()["minimized"]["submits"], 1)
        self.assertIsNone(self.report()["minimized"]["spacing_ms"])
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

    def test_edges_alone_do_not_establish_motion(self):
        del self.events[self.edges:]
        with self.assertRaises(ValueError):
            self.report()

    def test_native_gaps_include_transition_edges(self):
        visits = self.visits["visible"]
        lo, hi = 1_000_000_000 - 500, 5_100_000_000 + 500
        self.assertEqual(check_visits(visits, lo, hi), 100_000_050)
        for invalid in ([], visits[1:], visits[:-1], visits[:2] + visits[6:],
                        visits[1::-1] + visits[2:]):
            with self.assertRaises(ValueError):
                check_visits(invalid, lo, hi)

    def test_flow_arrows_are_not_submissions(self):
        arrow = dict(self.events[2], ts=8_000_000, args={}, id="0x2")
        self.events.extend(dict(arrow, ph=p) for p in ("s", "t", "f"))
        result = activity(self.events, 1, 1, self.brackets, self.visits)
        self.assertEqual(result["flow_arrows"], dict(s=1, t=1, f=1))
        self.assertEqual(result["windows"]["minimized"]["submits"], 0)
        for change in (dict(ph="X"), dict(ph="s", args={SURFACE: 4}),
                       dict(ph="t", cat="other"), dict(args={PIPE: {}})):
            self.events.append(dict(arrow, **change))
            with self.assertRaises(ValueError):
                self.report()
            self.events.pop()
        self.events.append(dict(self.events[2], ph="s", args={}))
        with self.assertRaises(ValueError):
            self.report()

    def test_flow_identity_and_unknown_steps(self):
        for value in (0, 53, "0xffffffffffffffff", "123"):
            self.assertTrue(arrow_id(dict(id=value)))
            for scope in ("local", "global"):
                self.assertTrue(arrow_id(dict(id2={scope: value})))
        for bad in (None, False, -1, 1 << 64, "", "0x", {}, "x", "-1"):
            self.assertFalse(arrow_id(dict(id=bad)))
            self.assertFalse(arrow_id(dict(id2={"local": bad})))
        for item in ({}, {"id2": {}}, {"id2": {"local": 5, "global": 5}},
                     {"id2": {"unknown": 4}}, {"id": 4, "id2": {"global": 4}}):
            self.assertFalse(arrow_id(item))
        for step in ("STEP_", SUBMIT + "_V2", 9):
            self.events.append(dict(self.events[2], args={PIPE: {"step": step}}))
            with self.assertRaises(ValueError):
                self.report()
            self.events.pop()


class TraceOwnership(unittest.TestCase):
    def test_failed_observation_still_consumes_stream(self):
        from scene_clock import trace
        from unittest.mock import Mock

        def fail():
            raise ValueError("observation")

        for lost in (False, True):
            ctx, page, session = Mock(), Mock(), Mock()
            ctx.new_cdp_session.return_value = session
            calls = []

            def send(method, *_):
                calls.append(method)
                if method == "Tracing.end":
                    session.on.call_args.args[1](dict(stream="test", dataLossOccurred=lost))
                elif method == "IO.read":
                    return {"data": '{"traceEvents":[{}]}', "eof": True}

            session.send.side_effect = send
            with self.assertRaises(BaseExceptionGroup) as result:
                trace(ctx, page, fail)
            self.assertIsInstance(result.exception.exceptions[0], ValueError)
            self.assertEqual(len(result.exception.exceptions), 2 if lost else 1)
            expected = ["Tracing.start", "Tracing.end"]
            self.assertEqual(calls, expected + ([] if lost else ["IO.read"]) + ["IO.close"])
            session.detach.assert_called_once_with()
