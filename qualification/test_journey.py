import json
from pathlib import Path
import tempfile
import unittest

from journey import audit, review


def point(ready, held, longest):
    reasons = {k: v for k, v in (("ready", ready), ("thermal hold", held)) if v}
    return dict(checks=ready + held, longest_ready=longest, reasons=reasons)


class Checkpoints(unittest.TestCase):
    def test_cross_boundary_success(self):
        rows = [point(2, 28, 2), point(4, 28, 4)]
        summary = review(rows)
        self.assertEqual(summary["checks"], 32)
        self.assertEqual(summary["reasons"]["ready"], 4)

    def test_contradictory_counts(self):
        for rows in (
            [point(2, 28, 2), point(1, 59, 1)],
            [point(0, 30, 0), point(4, 29, 4)],
            [point(0, 30, 0), point(0, 90, 0)],
            [point(0, 29, 0)],
            [point(4, 0, 4), point(4, 26, 4)],
            [point(2, 28, 1), point(4, 28, 4)],
            [point(5, 0, 4)],
            [point(0, 30, False)],
        ):
            with self.subTest(rows=rows), self.assertRaises(ValueError):
                review(rows)

    def test_release_markers(self):
        with tempfile.TemporaryDirectory() as name:
            folder = Path(name)
            (folder / "admission.jsonl").write_text(json.dumps(point(4, 0, 4)))
            self.assertEqual(audit(folder)["publication"], "unpublished")
            pending = folder / "pending.txt"
            pending.write_bytes(b"journey")
            self.assertTrue(audit(folder)["pending"])
            pending.rename(folder / "complete.txt")
            self.assertEqual(audit(folder)["publication"], "published")
            (folder / "interrupted.txt").write_bytes(b"journey user return")
            with self.assertRaises(ValueError):
                audit(folder)
            (folder / "complete.txt").unlink()
            self.assertEqual(audit(folder)["publication"], "interrupted")

    def test_no_promotion_on_timeout_or_malformed_data(self):
        with tempfile.TemporaryDirectory() as name:
            folder = Path(name)
            (folder / "complete.txt").write_bytes(b"journey")
            for data in (
                b"",
                b"{",
                b" " * 16385,
                b'{"checks":3,"checks":4,"longest_ready":4,"reasons":{"ready":4}}',
                b"\n".join(json.dumps(point(0, n, 0)).encode() for n in (30, 60, 90, 120)),
            ):
                (folder / "admission.jsonl").write_bytes(data)
                with self.assertRaises(ValueError):
                    audit(folder)
