import json
from datetime import datetime
from pathlib import Path
import unittest

from hosted_windows import review


def fixture():
    def row(mode):
        return "Hosted window " + json.dumps(
            dict(
                mode=mode,
                cpu=0,
                rss=0 if mode == "baseline" else 32,
                wall=6,
                compile_ms=2,
                units_per_second=3,
                units_per_active_second=500,
            )
        )

    lines = [row("baseline")] * 3 + [row("collector")] * 3
    lines += [
        "Hosted engine saved=27 dropped=0",
        "Hosted render policy ['emulated', 'spatial']",
    ]
    for n, mode in enumerate("sfmfmsmsf", 1):
        if mode == "m":
            lines += [f"Hosted suspension acknowledged {n} 0.12", row("minimized")]
        else:
            name = "spatial" if mode == "s" else "flat"
            lines += [
                row(name),
                f"Hosted callback Hz and p95 ms {name} ['64.0', '15.7']",
            ]
    lines += ["Hosted desktop saved dropped faults 85 0 0"] + [row("closed")] * 3
    return lines


class HostedWindows(unittest.TestCase):
    def test_completed_windows_job(self):
        path = (
            Path(__file__).resolve().parents[1]
            / "docs/evidence/qualification-t8-hosted-windows.txt"
        )
        raw = path.read_bytes()
        result = review(raw)
        self.assertEqual(result["ack_seconds"], {3: 0.065, 5: 0.060, 7: 0.083})
        self.assertEqual((result["collector_saved"], result["desktop_saved"]), (27, 85))
        cpu = result["mean_and_sample_sd"]["minimized"]["cpu"]
        self.assertAlmostEqual(cpu[0], 1.409664308)
        self.assertAlmostEqual(cpu[1], 0.270899115)
        lines = raw.decode().splitlines()
        for i, line in enumerate(lines):
            if "Hosted suspension acknowledged " in line:
                start, end = (
                    datetime.fromisoformat(s.split()[0]) for s in lines[i : i + 2]
                )
                window = json.loads(lines[i + 1].split("Hosted window ")[1])
                self.assertGreaterEqual(
                    (end - start).total_seconds(), 1 + window["wall"]
                )

    def test_acknowledged_windows(self):
        raw = "\r\n".join("2026-12-15T03:00:00.0000000Z " + s for s in fixture())
        result = review(raw.encode())
        self.assertEqual(result["ack_seconds"], {3: 0.12, 5: 0.12, 7: 0.12})
        self.assertEqual(result["mean_and_sample_sd"]["minimized"]["rss"], [32, 0])
        self.assertEqual(result["desktop_saved"], 85)

    def test_rotation_order_and_spread(self):
        lines = fixture()
        # Spatial, Flat, Minimized / Flat, Minimized, Spatial / Minimized, Spatial, Flat.
        values = iter((4, 3, 1, 4, 8, 5, 4, 4, 3))
        for i, line in enumerate(lines):
            if not line.startswith("Hosted window "):
                continue
            row = json.loads(line.removeprefix("Hosted window "))
            if row["mode"] in ("spatial", "flat", "minimized"):
                row["cpu"] = next(values)
                row["compile_ms"] = 10 - row["cpu"]
                lines[i] = "Hosted window " + json.dumps(row)
        pairs = review("\n".join(lines).encode())["within_rotation"]
        self.assertEqual(pairs["minimized_minus_spatial"]["cpu"],
                         dict(differences=[-3, 3, 0], mean=0, sample_sd=3))
        self.assertEqual(pairs["flat_minus_spatial"]["cpu"]["differences"], [-1] * 3)
        self.assertEqual(pairs["flat_minus_spatial"]["compile_ms"]["mean"], 1)
        self.assertEqual(pairs["minimized_minus_spatial"]["rss"]["sample_sd"], 0)

    def test_merged_desktop(self):
        path = (Path(__file__).resolve().parents[1]
                / "docs/evidence/qualification-t8-windows-0546283.txt")
        result = review(path.read_bytes().replace(b"\r\n", b"\n"))
        self.assertEqual(result["sha256"],
                         "66fb6c02dbd603ac29d29768ee49bf60216c1d4d78d274c8735ba6aa57edf327")
        self.assertEqual(result["ack_seconds"], {3: 0.056, 5: 0.058, 7: 0.057})
        self.assertEqual((result["collector_saved"], result["desktop_saved"]), (27, 85))
        delta = result["within_rotation"]["minimized_minus_spatial"]
        self.assertAlmostEqual(delta["cpu"]["mean"], -0.75901742)
        self.assertAlmostEqual(delta["cpu"]["sample_sd"], 0.47965441)
        self.assertAlmostEqual(delta["rss"]["mean"], -25.25651042)
        self.assertAlmostEqual(delta["compile_ms"]["mean"], -0.41913333)

    def test_incomplete_stale_duplicate_and_late_acknowledgments(self):
        lines = fixture()
        i = lines.index("Hosted suspension acknowledged 5 0.12")
        for replacement in (
            [],
            [lines[i]] * 2,
            [lines[i].replace("5 ", "3 ")],
            [lines[i].replace("0.12", "6.1")],
        ):
            with self.assertRaises(ValueError):
                review("\n".join(lines[:i] + replacement + lines[i + 1 :]).encode())
        lines[i : i + 2] = reversed(lines[i : i + 2])
        with self.assertRaises(ValueError):
            review("\n".join(lines).encode())

    def test_invalid_costs_losses_or_partial_runs(self):
        text = "\n".join(fixture())
        for invalid in (
            text + "\n" + text,
            text.rsplit("\n", 1)[0],
            text.replace("85 0 0", "85 1 0"),
            text.replace("dropped=0", "dropped=1"),
            text.replace('"wall": 6', '"wall": 5'),
            text.replace('"cpu": 0', '"cpu": null'),
            text.replace('"cpu": 0', '"cpu": NaN'),
            text.replace('"cpu": 0', '"cpu": false'),
            text.replace('"cpu": 0', '"cpu": 0, "cpu": 1'),
            text.replace('"units_per_second": 3', '"units_per_second": 2'),
        ):
            with self.assertRaises(ValueError):
                review(invalid.encode())
