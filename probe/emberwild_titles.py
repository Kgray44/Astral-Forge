"""Read only a complete hosted smoke title. No session or hardware access."""

import ctypes as ct
import re


def read_title(hwnd):
    # The smoke writer limits every message to 63 ASCII characters. Read the
    # returned length from a single call, independent of any prior title size.
    read = ct.WinDLL("user32.dll", winmode=0x800, use_last_error=True).GetWindowTextW
    read.argtypes = (ct.c_void_p, ct.c_wchar_p, ct.c_int)
    read.restype = ct.c_int
    buf = ct.create_unicode_buffer(65)
    ct.set_last_error(0)
    n = read(hwnd, buf, len(buf))
    if not n and ct.get_last_error():
        raise OSError("Hosted title query failed")
    return buf[:n]


def fields(title, label, count):
    prefix = "AF test " + label
    if title != prefix and not title.startswith(prefix + " "):
        return None
    values = title[len(prefix):].split()
    if (len(title) >= 64 or len(values) != count
            or " ".join([prefix, *values]) != title
            or any(not re.fullmatch(r"[A-Za-z0-9.]+", item) for item in values)):
        # Keep unexpected title text private, including error suffixes.
        raise ValueError(f"Malformed {label} receipt ({len(values)} fields, expected {count})")
    return values


def renderer(values, profile):
    kind, setup = values
    expected = "static" if profile == "Gaming" else "running"
    if kind not in (expected, "folio") or not re.fullmatch(r"0|[1-9][0-9]{0,5}", setup):
        raise ValueError("Invalid renderer or setup duration")
    return kind, int(setup)
