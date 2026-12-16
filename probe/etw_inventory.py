"""Read-only inventory of caller-visible, nonprivate ETW sessions on Windows x64.

The caller establishes PLU membership and pins this file. Compare inventory()
results at every boundary. Do not log the digest outside private evidence.
"""

import ctypes as ct
import hashlib
from pathlib import Path
import re
import subprocess
import sys
import time


class InventoryError(InterruptedError):
    def __init__(self, category, code=0):
        self.category = category
        self.code = code
        super().__init__(f"ETW inventory {category} ({code})")


_U32 = ct.c_uint32
_CAPACITY = 64
_CHARS = 1025  # 1024 UTF-16 units plus a terminator


class _Wnode(ct.Structure):
    _fields_ = [
        ("size", _U32), ("provider", _U32),
        ("context", ct.c_uint64), ("timestamp", ct.c_int64),
        ("guid", ct.c_ubyte * 16), ("client", _U32), ("flags", _U32),
    ]


class _Properties(ct.Structure):
    # EVENT_TRACE_PROPERTIES V1. Never interpret the volatile counters.
    _fields_ = [
        ("wnode", _Wnode), ("settings_and_counters", _U32 * 14),
        ("thread", ct.c_void_p), ("file_offset", _U32), ("name_offset", _U32),
    ]


class _Storage(ct.Structure):
    _fields_ = [
        ("props", _Properties),
        ("name", ct.c_uint16 * _CHARS), ("file", ct.c_uint16 * _CHARS),
    ]


def _query():
    if sys.platform != "win32" or ct.sizeof(ct.c_void_p) != 8:
        raise InventoryError("platform")
    if (ct.sizeof(_Wnode), ct.sizeof(_Properties), _Properties.file_offset.offset,
            _Properties.name_offset.offset) != (48, 120, 112, 116):
        raise InventoryError("layout")
    query = ct.WinDLL("advapi32.dll", winmode=0x800).QueryAllTracesW
    query.argtypes = [ct.POINTER(ct.POINTER(_Properties)), _U32, ct.POINTER(_U32)]
    query.restype = _U32
    return query


def _identity(slot):
    p = slot.props
    begin, end = p.name_offset, p.file_offset
    size = p.wnode.size
    if begin != _Storage.name.offset or not begin < size <= ct.sizeof(_Storage):
        raise InventoryError("bounds")
    if end and (not begin < end <= _Storage.file.offset or end % 2 or end + 2 > size):
        raise InventoryError("bounds")
    limit = min(end or size, _Storage.file.offset)
    raw = bytes(slot)
    stop = next((i for i in range(begin, limit - 1, 2) if raw[i:i + 2] == b"\0\0"), None)
    if stop is None:
        raise InventoryError("unterminated")
    try:
        name = raw[begin:stop].decode("utf-16-le", "strict")
    except UnicodeError:
        raise InventoryError("encoding") from None
    key = name.strip().casefold()
    if not key or any(ord(ch) < 32 for ch in name):
        raise InventoryError("name")
    if key.startswith(("af-", "astralforge.sentinel.t5")) or "presentmon" in key:
        raise InventoryError("conflict")
    return key, (name, bytes(p.wnode.guid), p.wnode.context)


def _snapshot(query):
    slots = (_Storage * _CAPACITY)()
    array = (ct.POINTER(_Properties) * _CAPACITY)()
    for i, slot in enumerate(slots):
        slot.props.wnode.size = ct.sizeof(_Storage)
        slot.props.name_offset = _Storage.name.offset
        slot.props.file_offset = _Storage.file.offset
        array[i] = ct.pointer(slot.props)
    count = _U32()
    # The API returns a Win32 status directly. Never use a partial list,
    # including ERROR_MORE_DATA, and never infer success from GetLastError.
    status = query(array, _CAPACITY, ct.pointer(count))
    if status:
        raise InventoryError("query", status)
    if not 1 <= count.value <= _CAPACITY:
        raise InventoryError("count")
    rows = {}
    for i in range(count.value):
        if ct.cast(array[i], ct.c_void_p).value != ct.addressof(slots[i]):
            raise InventoryError("pointer")
        key, identity = _identity(slots[i])
        if key in rows:
            raise InventoryError("duplicate")
        rows[key] = identity
    return sorted(rows.values())


def _stable(query):
    rows = _snapshot(query)
    if rows != _snapshot(query):
        raise InventoryError("churn")
    digest = hashlib.sha256(b"AFETW1\0")
    for name, guid, context in rows:
        digest.update(name.encode("utf-16-le") + b"\0\0")
        digest.update(guid)
        digest.update(context.to_bytes(8, "little"))
    return len(rows), digest.hexdigest()


def inventory(timeout=1.7):
    """Isolate the native calls. A single failed boundary invalidates the run."""
    if not 0 < timeout <= 1.7:
        raise InventoryError("timeout")
    started = time.monotonic()
    try:
        result = subprocess.run(
            [sys.executable, "-I", "-B", str(Path(__file__).resolve(strict=True))],
            stdin=subprocess.DEVNULL, capture_output=True, timeout=timeout,
            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
        )
    except subprocess.TimeoutExpired:
        raise InventoryError("timeout") from None
    except OSError as exc:
        raise InventoryError("launch", getattr(exc, "winerror", 0) or 0) from None
    if not 0 <= time.monotonic() - started < timeout:
        raise InventoryError("timeout")
    if result.returncode == 1 and not result.stdout:
        error = re.fullmatch(rb"AFETW1 ERROR ([a-z]{1,16}) ([0-9]{1,10})\r?\n", result.stderr)
        if error:
            raise InventoryError(error[1].decode("ascii"), int(error[2]))
    if result.returncode or result.stderr:
        raise InventoryError("child", result.returncode)
    match = re.fullmatch(rb"AFETW1 ([1-9][0-9]?) ([a-f0-9]{64})\r?\n", result.stdout)
    if not match or int(match[1]) > _CAPACITY:
        raise InventoryError("protocol")
    return int(match[1]), match[2].decode("ascii")


def confirm(reference, timeout=1.7):
    """Compare with the original admission, never with a moving baseline."""
    current = inventory(timeout)
    if current != reference:
        raise InventoryError("parity")
    return current


def main():
    try:
        count, digest = _stable(_query())
    except InventoryError as exc:
        print("AFETW1 ERROR", exc.category, exc.code, file=sys.stderr)
        return 1
    except Exception:
        print("AFETW1 ERROR internal 0", file=sys.stderr)
        return 1
    print("AFETW1", count, digest)
    return 0


if __name__ == "__main__":
    sys.exit(main())
