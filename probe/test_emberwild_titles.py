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
