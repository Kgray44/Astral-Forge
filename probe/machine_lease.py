"""Opt-in cross-process exclusion only. Outer controllers retain their safety checks."""

import ctypes
from contextlib import contextmanager
import os

NAME = r"Global\AstralForge.Qualification.v1"
LOW_LEVEL_NAME = r"Global\AstralForge.LowLevel.v1"


@contextmanager
def qualification_lease():
    with _acquire(NAME):
        yield


@contextmanager
def low_level_lease():
    """Inside the outer lease, cover one sensor engine through its final shutdown."""
    with _acquire(LOW_LEVEL_NAME):
        yield


@contextmanager
def _acquire(name):
    if os.name != "nt":
        raise OSError("Windows machine lease unavailable")
    api = ctypes.WinDLL("kernel32", use_last_error=True)
    create = api.CreateMutexW
    create.argtypes = ctypes.c_void_p, ctypes.c_int, ctypes.c_wchar_p
    create.restype = ctypes.c_void_p
    for fn in (api.ReleaseMutex, api.CloseHandle):
        fn.argtypes = (ctypes.c_void_p,)
        fn.restype = ctypes.c_int
    ctypes.set_last_error(0)
    handle = create(None, True, name)
    error = ctypes.get_last_error()
    if not handle:
        raise ctypes.WinError(error)
    try:
        if error == 183:
            raise BlockingIOError("Qualification slot already held")
        try:
            yield
        finally:
            if not api.ReleaseMutex(handle):
                raise ctypes.WinError(ctypes.get_last_error())
    finally:
        if not api.CloseHandle(handle):
            raise ctypes.WinError(ctypes.get_last_error())
