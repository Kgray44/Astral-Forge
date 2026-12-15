"""Disposable Windows runner only. Echo's caller-available byte check."""

import ctypes
import os
from pathlib import Path

MIB = 1 << 20
ECHO = (30 * 1024 + 392) * MIB
# Additional allowance for two WebView launches sharing a test profile.
ALLOWANCE = 512 * MIB


def capacity():
    if not (os.name == "nt" and os.getenv("GITHUB_ACTIONS") == "true"
            and os.getenv("ASTRAL_RUNNER_KIND") == "github-hosted"):
        raise RuntimeError("requires disposable hosted Windows")
    parent = Path(os.environ["LOCALAPPDATA"])
    if not parent.is_absolute() or not parent.is_dir():
        raise RuntimeError("app data missing")
    ok = True
    for label, root in [("C", "C:\\"), ("D", "D:\\"), ("app", str(parent))]:
        n = ctypes.c_ulonglong()
        if not ctypes.windll.kernel32.GetDiskFreeSpaceExW(root, ctypes.byref(n), None, None):
            print(label, "unavailable", flush=True)
            ok = False
        else:
            print(label, "available", n.value, "Echo margin", n.value - ECHO,
                  "remaining after allowance", n.value - ECHO - ALLOWANCE, flush=True)
            ok &= n.value > ECHO + ALLOWANCE
    return ok


if __name__ == "__main__":
    print("Restart capacity", "eligible" if capacity() else "HELD")
