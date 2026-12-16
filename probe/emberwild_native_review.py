"""Four canvas-only captures and process restart, separate from timed runs."""

import base64
import hashlib
import os
from pathlib import Path
import time

import win32gui
import win32process

from machine_lease import qualification_lease
from native_check import environment, enrolled_process, finish


def journey(env, restart=False):
    exe = Path("native/target/debug/astral-forge.exe")
    app = enrolled_process([exe], env)
    try:
        deadline = time.monotonic() + (35 if restart else 80)
        while app.poll() is None and time.monotonic() < deadline:
            receipts = []

            def visit(hwnd, _):
                if win32process.GetWindowThreadProcessId(hwnd)[1] == app.pid:
                    title = win32gui.GetWindowText(hwnd)
                    if title.startswith("AF test captures "):
                        receipts.append(title.split()[3:])

            win32gui.EnumWindows(visit, None)
            for result in receipts:
                if restart:
                    assert result == ["restored"], result
                    print("New desktop process retained Emberwild and explicit Folio")
                    return True
                if result == ["unavailable"]:
                    print("No WebGL 2 context. Folio visible. No frames captured.")
                    return False
                assert len(result) == 2 and result[0] == "verified", result
                print(
                    "Native live memory and timestamp matched. Selection to draw submission ms",
                    float(result[1]),
                    flush=True,
                )
                return True
            time.sleep(0.1)
        raise InterruptedError("Hosted capture timeout or early exit")
    finally:
        finish(app)


def run():
    if (
        os.getenv("GITHUB_ACTIONS") != "true"
        or os.getenv("ASTRAL_RUNNER_KIND") != "github-hosted"
    ):
        raise RuntimeError("Disposable Windows worker required")
    prefix = Path(os.environ["RUNNER_TEMP"]) / "af-woodland-capture"
    prefix.mkdir()
    env = environment()
    env.update(
        AF_SMOKE_MEMORY="1",
        AF_EMBERWILD_REVIEW=str(prefix),
        WEBVIEW2_USER_DATA_FOLDER=str(prefix / "webview"),
    )
    with qualification_lease():
        if not journey(env):
            return
        out = Path("captures/desktop")
        out.mkdir(parents=True)
        for index, name in enumerate(
            ["native", "native-heart", "native-archive", "native-workshop"]
        ):
            raw = prefix / f"scene-{index}.b64"
            assert 8192 <= raw.stat().st_size <= 4 * 1024**2
            image = base64.b64decode(raw.read_bytes(), validate=True)
            assert image.startswith(b"\xff\xd8\xff") and image.endswith(b"\xff\xd9")
            (out / (name + ".jpg")).write_bytes(image)
            print(name, len(image), hashlib.sha256(image).hexdigest(), flush=True)
        journey(env, restart=True)


if __name__ == "__main__":
    run()
