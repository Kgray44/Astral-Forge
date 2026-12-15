"""Closed synthetic data only. No dispatch, sensor or process access."""

from copy import deepcopy
import json
import unittest

if __package__:
    from . import cost_sessions as sessions
    from .test_cost_windows import entry
else:
    import cost_sessions as sessions
    from test_cost_windows import entry


def study(baseline="idle", candidate="collector"):
    def digest(n):
        return f"{n:064x}"

    def spec(mode, n):
        return dict(mode=mode, package=None if mode == "idle" else digest(n))

    setup = dict(
        boot=digest(50),
        environment=digest(51),
        observer=digest(52),
        plan=digest(53),
        workload="quiet-idle",
        logical_cpus=4,
        clock="boot-qpc-us",
        mode="standard",
        baseline=spec(baseline, 54),
        candidate=spec(candidate, 55),
    )
    pairs = []
    for idx, order in enumerate(((0, 1), (3, 2), (4, 5))):
        pair = dict(
            setup=deepcopy(setup),
            session=f"lease-{idx}",
            busy_us=[],
            approval_sha256=digest(10 + idx),
            supervisor_sha256=digest(20 + idx),
            **dict.fromkeys(sessions.GATES, True),
        )
        for role, i in zip(("baseline", "candidate"), order):
            r = entry(i)
            del r["ui"]
            obs = r["observation"]
            obs["mode"] = mode = setup[role]["mode"]
            r.update(
                environment=setup["environment"],
                config=setup["plan"],
                workload=setup["workload"],
            )
            r.update(role=role, session=pair["session"], package=setup[role]["package"])
            if mode == "idle":
                obs["points"] = [[p[0]] for p in obs["points"]]
            window, suspended, paused = sessions.STATES.get(mode, ("none", None, False))
            ticks = obs["warmup"] + [p[0] for p in obs["points"]]
            obs["ack"] = dict(
                arm=obs["arm"],
                mode=mode,
                sha256=digest(30 + i),
                window=window,
                suspended=suspended,
                paused=paused,
                continuous=True,
                tree="absent" if mode == "idle" else "stable",
                checks_us=[t - 1 for t in ticks] + [ticks[-1] + 1],
            )
            pair[role] = r
        begin = min(pair[k]["window_us"][0] for k in ("baseline", "candidate"))
        pair["lease_us"] = [begin - 2, begin - 1, begin + 72_000_000]
        pairs.append(pair)
    return {"version": 2, "synthetic": True, "pairs": pairs}


class SessionTests(unittest.TestCase):
    def test_absent_app_vs_collector(self):
        s = study()
        before = deepcopy(s)
        report = sessions.compare_sessions(s)
        self.assertEqual(s, before)
        self.assertIs(report["synthetic"], True)
        self.assertEqual(report["charges"]["cpu_percent"]["deltas"], [12.5] * 3)
        self.assertEqual(report["charges"]["rss_bytes"]["mean_delta"], 65536)
        self.assertEqual(report["charges"]["handles"]["sd"], 0)
        self.assertNotIn("energy_j", report["charges"])

    def test_like_for_like(self):
        for mode in sessions.STATES:
            s = study(mode, mode)
            s["pairs"][1]["candidate"]["observation"]["points"][-1][2] += 6
            result = sessions.compare_sessions(s)["charges"]["rss_bytes"]
            self.assertEqual(result["deltas"], [0, 6, 0])
            self.assertAlmostEqual(result["sd"], 12**0.5)
        for modes in [("idle", "idle"), ("spatial", "flat"), ("idle", "tray")]:
            with self.assertRaises(ValueError):
                sessions.compare_sessions(study(*modes))

    def test_session_boundaries(self):
        for flag in sessions.GATES:
            s = study()
            s["pairs"][2][flag] = 1
            with self.assertRaises(ValueError):
                sessions.compare_sessions(s)
        for key in ("session", "approval_sha256", "supervisor_sha256"):
            s = study()
            a, b, _ = s["pairs"]
            b[key] = a[key]
            if key == "session":
                b["baseline"][key] = b["candidate"][key] = b[key]
            with self.assertRaises(ValueError):
                sessions.compare_sessions(s)
        for key in ("boot", "environment", "plan", "observer"):
            s = study()
            s["pairs"][1]["setup"][key] = "f" * 64
            with self.assertRaises(ValueError):
                sessions.compare_sessions(s)

    def test_invalid_proof(self):
        for change in (
            lambda a, b, c: b["candidate"].update(cpu_percent=1),
            lambda a, b, c: b["candidate"].update(logical_cpus=True),
            lambda a, b, c: c["candidate"].update(config="different"),
            lambda a, b, c: c["candidate"].update(complete=1),
            lambda a, b, c: c["candidate"].update(mode="engineering"),
            lambda a, b, c: c["candidate"].update(session="other"),
            lambda a, b, c: b["lease_us"].__setitem__(0, a["lease_us"][-1] - 1),
            lambda a, b, c: c["lease_us"].__setitem__(
                2, c["lease_us"][0] + 170_000_001
            ),
            lambda a, b, c: c["busy_us"].append(a["lease_us"][:2]),
            lambda a, b, c: a["baseline"]["observation"]["points"][0].append(0),
            lambda a, b, c: a["baseline"]["observation"]["ack"].update(tree="stable"),
            lambda a, b, c: b["candidate"].update(cleanup_verified=False),
            lambda a, b, c: c["candidate"].update(package="c" * 64),
            lambda a, b, c: a["candidate"].update(role="baseline"),
            lambda a, b, c: a["candidate"]["observation"]["ack"].update(arm="stale"),
            lambda a, b, c: b["baseline"]["observation"]["ack"].update(paused=True),
            lambda a, b, c: c["candidate"]["observation"]["ack"]["checks_us"].pop(),
            lambda a, b, c: c["candidate"]["observation"]["ack"][
                "checks_us"
            ].__setitem__(-1, 5),
            lambda a, b, c: a["baseline"]["observation"]["ack"][
                "checks_us"
            ].__setitem__(60, 1),
        ):
            s = study()
            change(*s["pairs"])
            with self.assertRaises(ValueError):
                sessions.compare_sessions(s)

    def test_evidence_class(self):
        s = study()
        s["synthetic"] = 0
        with self.assertRaises(ValueError):
            sessions.compare_sessions(s)

    def test_bad_order_and_duplicates(self):
        s = study("collector", "collector")
        p = s["pairs"][1]
        a, b = p["baseline"], p["candidate"]
        for key in ("window_us", "observation"):
            a[key], b[key] = b[key], a[key]
        with self.assertRaises(ValueError):
            sessions.compare_sessions(s)
        with self.assertRaises(ValueError):
            json.loads('{"v":2,"v":1}', object_pairs_hook=sessions.unique_fields)
