import contextlib
import ctypes as ct
import io
import os
import subprocess
import sys
import unittest
from unittest.mock import patch

import etw_inventory as inv


def fake(names=("Kernel", "Audio"), *, status=0, count=None, change=None):
    def query(slots, n, found):
        assert n == 64
        for ptr in slots:
            p = ptr.contents
            assert p.wnode.size == ct.sizeof(inv._Storage)
            assert (p.name_offset, p.file_offset) == (120, 2170)
            assert not any(bytes(p)[4:112])
        for ptr, name in zip(slots, names):
            p = ptr.contents
            raw = name.encode("utf-16-le", "surrogatepass")
            assert len(raw) <= 2050
            ct.memmove(ct.addressof(p) + p.name_offset, raw, len(raw))
            p.wnode.context = ord(name[0]) if name else 0
            p.wnode.guid[1] = 42
        if change:
            change(slots)
        found[0] = len(names) if count is None else count
        return status
    return query


def sequence(*calls):
    it = iter(calls)
    return lambda *args: next(it)(*args)


class InventoryTests(unittest.TestCase):
    def test_identity_survives_order_and_changing_statistics(self):
        def counters(slots):
            slots[0].contents.settings_and_counters[10] = 8
            slots[1].contents.file_offset = 0

        names = ["Unicode \U0001F30C", "Kernel"]
        first = inv._stable(fake(names))
        self.assertEqual(first[0], 2)
        self.assertEqual(first, inv._stable(sequence(fake(names), fake(names[::-1], change=counters))))
        self.assertEqual(inv._stable(fake([str(i) for i in range(64)]))[0], 64)

    def test_churn_in_any_identity_field(self):
        for changed in (fake(["Kernel", "Other"]), fake(["Kernel"]),
                        fake(change=lambda s: setattr(s[0].contents.wnode, "context", 999)),
                        fake(change=lambda s: s[0].contents.wnode.guid.__setitem__(0, 1))):
            with self.assertRaisesRegex(inv.InventoryError, "churn"):
                inv._stable(sequence(fake(), changed))

    def test_no_partial_read_or_retry(self):
        for code in (5, 87, 234, 4200):
            for calls in [(fake(status=code),), (fake(), fake(status=code))]:
                with self.assertRaises(inv.InventoryError) as caught:
                    inv._stable(sequence(*calls))
                self.assertEqual(caught.exception.code, code)
        for count in (0, 65):
            with self.assertRaisesRegex(inv.InventoryError, "count"):
                inv._snapshot(fake(count=count))

    def test_name_conflicts_and_corruption(self):
        for name in ("AF-X", " af-test", "AstralForge.Sentinel.T5.1",
                     "SomePrEsEnTmOnSession", "kERnEL", "", " ", "a\nb",
                     "\ud800", "x" * 1025):
            with self.assertRaises(inv.InventoryError):
                inv._snapshot(fake(["Kernel", name]))

    def test_invalid_memory_layout(self):
        for field, value in (("name_offset", 0), ("name_offset", 121),
                             ("name_offset", 65536), ("file_offset", 120),
                             ("file_offset", 131), ("file_offset", 65536)):
            with self.assertRaisesRegex(inv.InventoryError, "bounds"):
                inv._snapshot(fake(change=lambda s: setattr(s[0].contents, field, value)))
        def redirect(slots):
            p = slots[0].contents
            p.name_offset, p.file_offset = p.file_offset, 0
            ct.memmove(ct.addressof(p) + p.name_offset, b"X\0", 2)

        for change in (lambda s: setattr(s[0].contents, "name_offset", 122),
                       lambda s: setattr(s[0].contents, "file_offset", 2172), redirect):
            with self.assertRaisesRegex(inv.InventoryError, "bounds"):
                inv._snapshot(fake(["AF-X"], change=change))
        for size in (119, 0xFFFFFFFF):
            with self.assertRaisesRegex(inv.InventoryError, "bounds"):
                inv._snapshot(fake(change=lambda s: setattr(s[0].contents.wnode, "size", size)))
        with self.assertRaisesRegex(inv.InventoryError, "pointer"):
            inv._snapshot(fake(change=lambda s: s.__setitem__(0, s[1])))

    def test_no_names_in_protocol(self):
        for query, code in [(fake(["PrivateName"]), 0), (fake(["AF-PrivateName"]), 1)]:
            out, err = io.StringIO(), io.StringIO()
            with patch.object(inv, "_query", return_value=query), \
                    contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
                self.assertEqual(inv.main(), code)
            self.assertNotIn("PrivateName", out.getvalue() + err.getvalue())
            if code:
                self.assertEqual(err.getvalue(), "AFETW1 ERROR conflict 0\n")
                self.assertFalse(out.getvalue())
            else:
                self.assertRegex(out.getvalue(), r"^AFETW1 1 [a-f0-9]{64}\n$")
                self.assertFalse(err.getvalue())

    @patch("etw_inventory.subprocess.run")
    def test_child_protocol_and_fixed_parity(self, run):
        digest = "b" * 64
        line = f"AFETW1 36 {digest}\r\n".encode()
        run.return_value = subprocess.CompletedProcess([], 0, line, b"")
        self.assertEqual(inv.confirm((36, digest)), (36, digest))
        self.assertEqual(run.call_args.args[0][1:3], ["-I", "-B"])
        for baseline in ((36, "a" * 64), (35, digest), None):
            with self.assertRaisesRegex(inv.InventoryError, "parity"):
                inv.confirm(baseline)
        for code, out, err in ((1, line, b""), (0, line, b"warning"),
                               (0, line * 2, b""), (0, line[:-2], b""),
                               (0, line.replace(b"36", b"65"), b""),
                               (0, line.replace(b"36", b"00"), b""),
                               (0, b"", b""), (0, b"\xff", b"")):
            run.return_value = subprocess.CompletedProcess([], code, out, err)
            with self.assertRaises(inv.InventoryError):
                inv.inventory()
        run.return_value = subprocess.CompletedProcess([], 1, b"", b"AFETW1 ERROR query 4200\n")
        with self.assertRaisesRegex(inv.InventoryError, "query .4200"):
            inv.inventory()
        run.side_effect = subprocess.TimeoutExpired([], 1)
        with self.assertRaisesRegex(inv.InventoryError, "timeout"):
            inv.inventory()
        run.side_effect = None
        with patch("etw_inventory.time.monotonic", side_effect=[1, 3]):
            with self.assertRaisesRegex(inv.InventoryError, "timeout"):
                inv.inventory()

    @unittest.skipUnless(sys.platform == "win32" and os.getenv("GITHUB_ACTIONS") == "true"
                         and os.getenv("RUNNER_ENVIRONMENT") == "github-hosted",
                         "read-only GitHub Windows runner check")
    def test_hosted_windows_api(self):
        count, digest = inv.inventory()
        self.assertGreater(count, 0)
        self.assertEqual(len(digest), 64)
        print("ETW hosted caller-visible inventory pair passed")
