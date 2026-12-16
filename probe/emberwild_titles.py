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


def _shape(label):
    # Only fixed values and bounded numbers can reach the receipt parser.
    number = r"(?:0|[1-9][0-9]{0,9})"
    timing = r"(?:0|[1-9][0-9]{0,5})"
    if label == "EW automatic":
        return [timing]
    if label == "EW policy":
        return ["native|emulated", timing]
    if label.startswith("EW draw "):
        return [number, r"na|[0-9]{1,6}\.[0-9]", f"na|{number}", "sw|na"] + [timing] * 4
    if label.startswith("EW miss "):
        # -1 records an unavailable time. Any miss still vetoes the run.
        return ["Stale|Disconnected|Waiting|Paused|Dormant|Incompatible|Unknown"] + [
            f"-1|{timing}"
        ] * 4
    if label.startswith("EW switch "):
        return [timing, timing]
    if label == "EW series":
        return [number] * 10
    if label == "EW counts":
        return [number] * 5
    if label == "9 minimized":
        return []
    if re.fullmatch(r"EW [1-9][0-9]? (Eco|Balanced|Immersive|Showcase|Gaming)", label):
        return ["static|running|folio", timing]
    raise ValueError("Unknown hosted receipt type")


def fields(title, label, count):
    prefix = "AF test " + label
    if title != prefix and not title.startswith(prefix + " "):
        return None
    values = title[len(prefix):].split()
    shape = _shape(label)
    if (len(title) >= 64 or len(values) != count or len(shape) != count
            or " ".join([prefix, *values]) != title
            or any(not re.fullmatch(pattern, value) for pattern, value in zip(shape, values))):
        # Keep unexpected title text private, including error suffixes.
        raise ValueError(f"Malformed {label} receipt ({len(values)} fields, expected {count})")
    return values


def renderer(values, profile):
    kind, setup = values
    expected = "static" if profile == "Gaming" else "running"
    if kind not in (expected, "folio") or not re.fullmatch(r"0|[1-9][0-9]{0,5}", setup):
        raise ValueError("Invalid renderer or setup duration")
    return kind, int(setup)
