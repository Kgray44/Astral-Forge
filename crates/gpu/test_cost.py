import contextlib
import json
import subprocess
import sys
import unittest
from io import StringIO
from probe import BRIDGE, Governor, Worker
from unittest.mock import patch

from cost import FIRST_LIGHT, POWER, active_only, first_light, main, eligible, result, states, window

GPU = "pci.4318.0.1.0.0"
AMD = "pci.4098.0.2.0.0"
NPU = "npu.pci.4130.0.3.0.0"
IDLE = {GPU: "D3", AMD: "D0", NPU: "D3"}
ON = {**IDLE, GPU: "D0"}


class Qualification(unittest.TestCase):
    def test_default_closed_and_explicit_target(self):
        self.assertFalse(eligible("nvml", [IDLE]*3))
        self.assertFalse(eligible("adl", [IDLE]*3, GPU))
        self.assertTrue(eligible("nvml", [IDLE]*3, GPU))
        self.assertFalse(eligible("nvml", [IDLE, ON, IDLE], GPU))
        self.assertFalse(eligible("clients", [ON]*3))
        self.assertTrue(eligible("engines", [ON]*3))
        self.assertTrue(eligible("pnp", [IDLE]*3))
        self.assertFalse(eligible("igcl", [ON]*3))

    def test_candidate_is_not_causation(self):
        self.assertEqual(result(IDLE, [ON, IDLE])[GPU], "wake-candidate")
        self.assertEqual(result(ON, [ON])[GPU], "already-D0")
        self.assertEqual(result(IDLE, [IDLE])[GPU], "no-transition-observed")
        with self.assertRaises(RuntimeError):
            result(IDLE, [{GPU: "D0"}])

    def test_join_by_device_and_reject_partial(self):
        catalog = dict(metrics=[dict(id=k, device=k, original_id=POWER) for k in IDLE],
                       devices=[dict(local_id=k) for k in IDLE])
        batch = dict(samples=[dict(id=k, quality="Good", value=dict(Enumeration=v))
                              for k, v in reversed(list(IDLE.items()))])
        self.assertEqual(states(catalog, batch), IDLE)
        batch["samples"][0]["quality"] = "Denied"
        with self.assertRaises(RuntimeError):
            states(catalog, batch)

    def test_hold_before_worker(self):
        with patch("cost.Worker") as worker, patch("cost.admission", side_effect=RuntimeError):
            with self.assertRaises(RuntimeError):
                window("pnp", None)
            worker.assert_not_called()

    def test_nvml_boundary_has_only_one_possible_target(self):
        self.assertFalse(eligible("nvml-init", [IDLE]*3))
        self.assertTrue(eligible("nvml-load", [IDLE]*3, GPU))
        self.assertFalse(eligible("nvml-count", [IDLE]*3, AMD))
        more = {**ON, "pci.4318.0.9.0.0": "D0"}
        self.assertFalse(eligible("nvml-handle", [more]*3))

    def test_sleeping_window_only_discovers_once(self):
        frame = dict(samples=[dict(id=k, quality="Good", value=dict(Enumeration=v))
                              for k, v in IDLE.items()], stamp=dict(utc_us=0))
        with (patch("cost.Worker") as worker, patch("cost.admission", return_value=(True, True, True, [2**36]*2)), patch("cost.Governor"),
              patch("cost.timed", return_value=frame) as timed,
              patch("cost.time.monotonic", side_effect=range(100)), patch("cost.time.sleep"),
              patch("cost.record")):
            from unittest.mock import MagicMock
            ref, candidate = MagicMock(), MagicMock()
            ref.__enter__.return_value = ref
            candidate.__enter__.return_value = candidate
            worker.side_effect = [ref, candidate]
            ref.catalog = dict(metrics=[dict(id=k, device=k, original_id=POWER) for k in IDLE],
                               devices=[dict(local_id=k) for k in IDLE])
            window("nvml", GPU)
            self.assertEqual([c.args[1] for c in timed.call_args_list if c.args[0] is candidate],
                             ["discover"])
            candidate.__exit__.assert_called_once()
            ref.__exit__.assert_called_once()

    def test_interrupted_receipt_cannot_be_a_completed_trial(self):
        captured = StringIO()
        with (patch("sys.argv", ["cost.py", "pnp", "--admitted"]),
              patch("cost.machine_lease", return_value=contextlib.nullcontext()),
              patch("cost.identity", side_effect=[{"exe": "abc"}, {"exe": "def"}]),
              patch("cost.window", return_value={}), contextlib.redirect_stdout(captured),
              self.assertRaises(SystemExit)):
            main()
        records = [json.loads(line) for line in captured.getvalue().splitlines()]
        self.assertEqual(len({entry["trial"] for entry in records}), 1)
        self.assertEqual([r["event"] for r in records], ["requested", "locked", "end"])
        self.assertTrue(records[-1]["incomplete"])
        self.assertIn("build changed", records[-1]["reason"])

    def test_expired_power_prevents_candidate(self):
        data = dict(samples=[dict(id=k, quality="Good", value=dict(Enumeration=v))
                             for k, v in ON.items()], stamp=dict(utc_us=0))
        with (patch("cost.Worker") as worker, patch("cost.admission", return_value=(True, True, True, [2**36]*2)), patch("cost.Governor"),
              patch("cost.timed", return_value=data),
              patch("cost.time.monotonic", side_effect=range(100)), patch("cost.time.sleep"),
              patch("cost.time.perf_counter_ns", side_effect=[0, 2_000_000_000]),
              patch("cost.record")):
            ref = worker.return_value.__enter__.return_value
            ref.catalog = dict(metrics=[dict(id=k, device=k, original_id=POWER) for k in ON],
                               devices=[dict(local_id=k) for k in ON])
            with self.assertRaisesRegex(RuntimeError, "stale power"):
                window("nvml", None)
            worker.assert_called_once_with("pnp")

    def test_worker_deadline_includes_a_stalled_write(self):
        # The child deliberately never consumes stdin. The request exceeds pipe capacity.
        spawn = subprocess.Popen
        def child(_args, **kw):
            return spawn([sys.executable, "-B", "-c", "import time; time.sleep(6)"], **kw)
        with (patch("probe.subprocess.Popen", side_effect=child), patch("probe.DEADLINE", 0.2),
              self.assertRaises(TimeoutError), Worker("pnp") as worker):
            worker.call("x" * 2_000_000)
        self.assertIsNotNone(worker.child.poll())
        self.assertFalse(worker.thread.is_alive())

    def test_gap_or_catalog_mismatch_is_not_a_cost_sample(self):
        worker = Worker.__new__(Worker)
        worker.sequence = 1
        worker.ids = ["one"]
        worker.catalog = dict(generation=1, provider="graphics.pnp", provider_version="1")
        for version, seq, gap in [(2, 2, False), (1, 3, False), (1, 2, True)]:
            batch = dict(worker.catalog, sequence=seq, gap=gap, generation=version)
            with patch.object(worker, "call", return_value={"Batch": batch}):
                with self.assertRaisesRegex(RuntimeError, "discontinuous"):
                    worker.sample()

    def test_first_light_requires_stable_active_nvidia_and_no_wake_arm(self):
        compile(FIRST_LIGHT, "first-light-child", "exec")
        for source in ["pnp", "nvml", "engines", "dxgi"]:
            self.assertFalse(active_only(source, GPU, IDLE))
            self.assertFalse(active_only(source, None, IDLE))
            self.assertFalse(active_only(source, None, {AMD: "D0"}))
            self.assertFalse(active_only(source, None, {GPU: "D0", AMD: "D2"}))
            self.assertTrue(active_only(source, None, ON))
        self.assertFalse(active_only("nvml-handle", None, ON))

    def test_first_light_fails_closed_and_releases_slot(self):
        with (patch("cost.t8_module") as module, patch("cost.reject_shared_producer") as reject,
              patch("cost.subprocess.run") as submit, patch("cost.record")):
            lease = module.return_value._acquire.return_value
            reject.side_effect = RuntimeError("mapping")
            with self.assertRaisesRegex(RuntimeError, "mapping"):
                first_light(None, None, "preflight", 0)
            submit.assert_not_called()
            lease.__exit__.assert_called_once()
            reject.side_effect = None
            submit.return_value.returncode = 0
            submit.return_value.stdout = b'{"reason":"thermal hold","values":{}}'
            with self.assertRaisesRegex(RuntimeError, "thermal hold"):
                first_light(None, None, "preflight", 0)
            self.assertEqual(lease.__exit__.call_count, 2)

    def test_stop_blocks_first_worker(self):
        from unittest.mock import MagicMock
        stop = MagicMock()
        stop.exists.return_value = True
        with patch("cost.Worker") as worker, self.assertRaises(InterruptedError):
            window("pnp", None, None, stop)
        worker.assert_not_called()

    def test_active_diagnostic_brackets_candidate_and_never_uses_sleeping_display(self):
        from unittest.mock import MagicMock
        for display, preflight_error in [(ON, False), (ON, True), (IDLE, False)]:
            with self.subTest(display=display, held=preflight_error):
                events = []
                frame = dict(samples=[dict(id=k, quality="Good", value=dict(Enumeration=v))
                                      for k, v in display.items()], stamp=dict(utc_us=0))
                ref, candidate = MagicMock(), MagicMock()
                ref.__enter__.return_value = ref
                candidate.__enter__.return_value = candidate
                candidate.__exit__.side_effect = lambda *_: events.append("closed")
                ref.catalog = dict(metrics=[dict(id=k, device=k, original_id=POWER) for k in display],
                                   devices=[dict(local_id=k) for k in display])

                def timed(worker, operation):
                    if worker is candidate:
                        events.append(operation)
                    return frame

                def safety(when, _last):
                    events.append(when)
                    if preflight_error:
                        raise RuntimeError("thermal hold")

                with (patch("cost.Worker", side_effect=[ref, candidate]), patch("cost.admission", return_value=(True, True, True, [2**36]*2)), patch("cost.Governor"),
                      patch("cost.timed", side_effect=timed),
                      patch("cost.time.monotonic", side_effect=range(100)), patch("cost.time.sleep"),
                      patch("cost.record")):
                    if display == IDLE or preflight_error:
                        with self.assertRaises(RuntimeError):
                            window("nvml", None, safety)
                        self.assertEqual(events, ["preflight"] if preflight_error else [])
                    else:
                        window("nvml", None, safety)
                        self.assertEqual(events, ["preflight", "discover", "sample", "sample",
                                                  "sample", "closed", "postflight"])

    def test_live_governor_bridge_with_synthetic_conditions_only(self):
        env = (True, True, True, True, True, [2**36, 2**36])
        self.assertTrue(BRIDGE.is_file(), "build gpu-admission first")
        with Governor() as governor:
            for op in ("pnp", "check", "nvml", "check", "release", "engines", "release", "done"):
                governor.authorize(op, env)
        self.assertFalse(governor.thread.is_alive())
        with Governor() as governor, self.assertRaisesRegex(RuntimeError, "Denied"):
            governor.authorize("pnp", (True, True, True, True, False, env[-1]))
        with Governor() as governor:
            governor.authorize("pnp", env)
            governor.authorize("nvml", env)
            with self.assertRaisesRegex(RuntimeError, "Denied"):
                governor.authorize("check", (True, True, True, False, True, env[-1]))
        self.assertIsNotNone(governor.child.poll())
        with Governor() as governor:
            governor.authorize("pnp", env)
            with self.assertRaisesRegex(RuntimeError, "Denied"):
                governor.authorize("check", (True, True, True, True, True, [2**36, 30 * 2**30]))
