import unittest
from unittest.mock import patch

from cost import POWER, eligible, result, states, window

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
