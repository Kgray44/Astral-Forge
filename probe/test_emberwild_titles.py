import unittest

from emberwild_titles import fields, renderer


class TitleTest(unittest.TestCase):
    def test_profile_receipt_is_exact(self):
        for profile, kind in (("Eco", "running"), ("Gaming", "static"), ("Eco", "folio")):
            label = f"EW 8 {profile}"
            receipt = fields(f"AF test {label} {kind} 731", label, 2)
            self.assertEqual(renderer(receipt, profile), (kind, 731))
        self.assertEqual(fields("AF test 9 minimized", "9 minimized", 0), [])
        self.assertIsNone(fields("AF test EW draw 10 27", "EW draw 1", 8))
        self.assertEqual(fields("AF test EW draw 8 4 12.5 4 sw 0 24 348 2", "EW draw 8", 8)[1], "12.5")

    def test_invalid_frame_does_not_advance(self):
        for suffix in ("", " running", " running 4 extra", " running  4",
                       " running 4\0", " running 4\n", " x " + "9" * 60):
            with self.assertRaises(ValueError) as exc:
                fields("AF test EW 8 Eco" + suffix, "EW 8 Eco", 2)
            self.assertNotIn("extra", str(exc.exception))
        for pair in (("static", "2"), ("running", "-1"), ("running", "2.5"),
                     ("running", "00"), ("running", "1000000")):
            with self.assertRaises(ValueError):
                renderer(pair, "Eco")

    def test_typed_receipts_before_conversion(self):
        for label, suffix, count in (
            ("EW policy", "native privateWord", 2),
            ("EW automatic", "00", 1),
            ("EW draw 1", "4 12.2.5 99 sw 0 24 10 2", 8),
            ("EW draw 1", "4 12.5 99 junk 0 24 10 2", 8),
            ("EW draw 1", "invalid na na na 0 24 10 2", 8),
            ("EW miss 1", "Other 1 2 3 4", 5),
            ("EW miss 1", "Unknown 1 -2 3 4", 5),
            ("EW counts", "2 0 0 unknown 1", 5),
            ("EW series", "1 0 0 0 0 0 0 0 0 0.0", 10),
        ):
            with self.assertRaises(ValueError) as exc:
                fields(f"AF test {label} {suffix}", label, count)
            self.assertNotIn(suffix, str(exc.exception))
        miss = "AF test EW miss 7 Stale 146 -1 5 250"
        self.assertEqual(fields(miss, "EW miss 7", 5)[2], "-1")
        prefix = "AF test EW counts " + "11111111 " * 4
        exact = prefix + "1" * (63 - len(prefix))
        self.assertEqual(len(fields(exact, "EW counts", 5)), 5)
        with self.assertRaises(ValueError):
            fields(exact + "1", "EW counts", 5)
