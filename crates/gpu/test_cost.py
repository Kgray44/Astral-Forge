import contextlib
import json
import subprocess
import sys
import unittest
from io import StringIO
from probe import Worker
from unittest.mock import patch

from cost import POWER, main, eligible, result, states, window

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
        with (patch("cost.Worker") as worker, patch("cost.admission"),
              patch("cost.timed", return_value=frame) as timed,
              patch("cost.time.monotonic", side_effect=range(100)),
              patch("builtins.print")):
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
        with (patch("cost.Worker") as worker, patch("cost.admission"),
              patch("cost.timed", return_value=data),
              patch("cost.time.monotonic", side_effect=range(100)),
              patch("cost.time.perf_counter_ns", side_effect=[0, 1, 2_000_000_000]),
              patch("builtins.print")):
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
