"""Exercise the build monitor's read-only process APIs on hosted Windows x64.

This is a contract test. The private supervisor must still prove the identity,
membership and exit status of every tool it exempts. No exemption is made here.
"""

import ctypes as ct
import os
from pathlib import Path
import subprocess
import sys
import unittest

import etw_inventory


Handle = ct.c_void_p
Dword = ct.c_uint32
ERROR_NO_MORE_FILES = 18
TH32CS_SNAPPROCESS = 2


class WtsRow(ct.Structure):
    _fields_ = [("session", Dword), ("pid", Dword), ("name", ct.c_wchar_p), ("sid", Handle)]


class ProcessEntry(ct.Structure):
    _fields_ = [
        ("size", Dword), ("use", Dword), ("pid", Dword), ("heap", Handle),
        ("tail", Dword * 5), ("name", ct.c_uint16 * 260),
    ]


def require(ok, reason):
    if not ok:
        raise InterruptedError(reason)


def witness(seen, pid, name, expected):
    require(pid not in seen and len(seen) < 65535, "process row")
    require((not pid or name.strip()) and not any(ord(c) < 32 for c in name), "process name")
    if pid in expected:
        require(name.casefold() == expected[pid], "unexpected image")
    seen.add(pid)


def wts_boundary(wts, errors, expected):
    rows = ct.POINTER(WtsRow)()
    count = Dword()
    errors.set_last_error(0)
    if not wts.WTSEnumerateProcessesW(None, 0, 1, ct.pointer(rows), ct.pointer(count)):
        error = errors.get_last_error()
        raise InterruptedError(f"WTS {error}")
    try:
        require(rows and 0 < count.value <= 65535, "WTS bounds")
        seen = set()
        for i in range(count.value):
            row = rows[i]
            witness(seen, row.pid, row.name or "", expected)
        require(expected.keys() <= seen, "WTS missing witness")
    finally:
        if rows:
            wts.WTSFreeMemory(rows)


def toolhelp(kernel, errors, expected):
    handle = kernel.CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)
    if handle in (None, 0, Handle(-1).value):
        error = errors.get_last_error()
        raise InterruptedError(f"snapshot {error}")
    try:
        seen = set()
        first = True
        while True:
            row = ProcessEntry()
            ct.memset(ct.addressof(row) + ProcessEntry.name.offset, 255, ct.sizeof(row.name))
            row.size = ct.sizeof(row)
            read = kernel.Process32FirstW if first else kernel.Process32NextW
            errors.set_last_error(0)
            if not read(handle, ct.pointer(row)):
                error = errors.get_last_error()
                require(not first and error == ERROR_NO_MORE_FILES, f"process iteration {error}")
                break
            first = False
            require(row.size == ct.sizeof(row), "process layout")
            units = list(row.name)
            require(0 in units and 0 < units.index(0) < 259, "truncated name")
            try:
                name = bytes(row.name)[:2 * units.index(0)].decode("utf-16-le")
            except UnicodeError:
                raise InterruptedError("invalid name") from None
            witness(seen, row.pid, name, expected)
        require(expected.keys() <= seen, "snapshot missing witness")
    finally:
        require(kernel.CloseHandle(handle), "snapshot close")


def windows_apis():
    require((ct.sizeof(Handle), ct.sizeof(ProcessEntry), ProcessEntry.name.offset,
             ct.sizeof(WtsRow)) == (8, 568, 44, 24), "Windows x64 layout")
    kernel = ct.WinDLL("kernel32.dll", winmode=0x800, use_last_error=True)
    wts = ct.WinDLL("wtsapi32.dll", winmode=0x800, use_last_error=True)
    for fn, args, result in [
        (wts.WTSEnumerateProcessesW, [Handle, Dword, Dword, ct.POINTER(ct.POINTER(WtsRow)),
                                      ct.POINTER(Dword)], ct.c_int),
        (wts.WTSFreeMemory, [Handle], None),
        (kernel.CreateToolhelp32Snapshot, [Dword, Dword], Handle),
        (kernel.Process32FirstW, [Handle, ct.POINTER(ProcessEntry)], ct.c_int),
        (kernel.Process32NextW, [Handle, ct.POINTER(ProcessEntry)], ct.c_int),
        (kernel.CloseHandle, [Handle], ct.c_int),
    ]:
        fn.argtypes = args
        fn.restype = result
    return kernel, wts


class FakeApi:
    """The first call must be decisive, including a false return with error 0."""

    def __init__(self, rows, *, failure=None, end=ERROR_NO_MORE_FILES, close=True):
        self.rows = rows
        self.failure = failure
        self.end = end
        self.close = close
        self.calls = self.closed = 0
        self.index = 0
        self.buffer = None
        self.count = len(rows)

    def set_last_error(self, error):
        self.error = error

    def get_last_error(self):
        return self.error

    def WTSEnumerateProcessesW(self, server, reserved, version, ptr, count):
        assert (server, reserved, version) == (None, 0, 1)
        self.calls += 1
        if self.failure is not None:
            self.error = self.failure
            return False
        self.buffer = (WtsRow * len(self.rows))(*(WtsRow(0, p, n, None) for p, n in self.rows))
        ptr[0] = ct.cast(self.buffer, ct.POINTER(WtsRow))
        count[0] = self.count
        return True

    def WTSFreeMemory(self, ptr):
        assert ct.addressof(ptr.contents) == ct.addressof(self.buffer)
        self.closed += 1

    def CreateToolhelp32Snapshot(self, flags, pid):
        assert (flags, pid) == (2, 0)
        self.calls += 1
        if self.failure is not None:
            self.error = self.failure
            return Handle(-1).value
        return 7

    def Process32FirstW(self, handle, ptr):
        assert self.index == 0
        return self.Process32NextW(handle, ptr)

    def Process32NextW(self, handle, ptr):
        entry = ptr.contents
        assert handle == 7 and entry.size == ct.sizeof(entry) and entry.name[0] == 65535
        if self.index == len(self.rows):
            self.error = self.end
            return False
        entry.pid, name = self.rows[self.index]
        self.index += 1
        raw = ((name or "") + "\0").encode("utf-16-le", "surrogatepass")
        ct.memmove(entry.name, raw, min(ct.sizeof(entry.name), len(raw)))
        return True

    def CloseHandle(self, handle):
        assert handle == 7
        self.closed += 1
        return self.close


class ProcessContract(unittest.TestCase):
    def test_first_failure_is_final(self):
        for call in (wts_boundary, toolhelp):
            for error in (0, 5, 87, 4200):
                fake = FakeApi([], failure=error)
                with self.assertRaisesRegex(InterruptedError, f" {error}$"):
                    call(fake, fake, {9: "test"})
                self.assertEqual((fake.calls, fake.closed), (1, 0))

    def test_success_and_bad_rows_release_once(self):
        for call in (wts_boundary, toolhelp):
            fake = FakeApi([(9, "TEST"), (3, "another")])
            call(fake, fake, {9: "test"})
            self.assertEqual((fake.calls, fake.closed), (1, 1))
            for rows in ([], [(9, None)], [(9, "private")], [(8, "test")],
                         [(9, "test"), (9, "test")], [(9, "test"), (8, " ")]):
                fake = FakeApi(rows)
                with self.assertRaises(InterruptedError) as result:
                    call(fake, fake, {9: "test"})
                self.assertNotIn("private", str(result.exception))
                self.assertEqual((fake.calls, fake.closed), (1, 1))

    def test_wts_invalid_count(self):
        for count in (0, 65536):
            fake = FakeApi([(9, "test")])
            fake.count = count
            with self.assertRaisesRegex(InterruptedError, "bounds"):
                wts_boundary(fake, fake, {9: "test"})
            self.assertEqual(fake.closed, 1)

    def test_snapshot_requires_eof_full_name_and_close(self):
        valid = [(9, "test")]
        for fake in (FakeApi(valid, end=0), FakeApi(valid, end=5), FakeApi(valid, close=False),
                     FakeApi(valid + [(2, "x" * 259)]), FakeApi(valid + [(2, "x" * 260)]),
                     FakeApi(valid + [(2, "\ud800")])):
            with self.assertRaises(InterruptedError):
                toolhelp(fake, fake, {9: "test"})
            self.assertEqual(fake.closed, 1)

    @unittest.skipUnless(sys.platform == "win32" and os.getenv("GITHUB_ACTIONS") == "true"
                         and os.getenv("RUNNER_ENVIRONMENT") == "github-hosted",
                         "disposable GitHub Windows runner only")
    def test_windows_process_boundaries(self):
        kernel, wts = windows_apis()
        image = Path(sys.executable).name.casefold()
        owner = {os.getpid(): image}
        reference = etw_inventory.inventory()
        wts_boundary(wts, ct, owner)
        toolhelp(kernel, ct, owner)
        try:
            wts_boundary(wts, ct, owner)
            with subprocess.Popen(
                [sys.executable, "-I", "-B", "-c", "import sys; sys.stdin.buffer.read(1)"],
                stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
            ) as child:
                try:
                    toolhelp(kernel, ct, {**owner, child.pid: image})
                    require(child.poll() is None, "child lost")
                    child.communicate(input=b"x", timeout=5)
                    require(child.returncode == 0, "child failed")
                finally:
                    if child.poll() is None:
                        child.kill()
                        child.wait(timeout=5)
        finally:
            # A failing boundary must not suppress the other independent checks.
            try:
                wts_boundary(wts, ct, owner)
            finally:
                try:
                    toolhelp(kernel, ct, owner)
                finally:
                    etw_inventory.confirm(reference)
        print("Windows process witnesses and fixed ETW inventory passed")
