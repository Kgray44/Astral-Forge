"""Measure the smoke-only T0 directory in the actual app on hosted Windows."""

import json
import os
from pathlib import Path
import subprocess
import tempfile
import time

import win32gui
import win32process
from native_check import environment, finish, psutil


def measure():
    assert os.environ.get("GITHUB_ACTIONS") == "true"
    env = environment()
    with tempfile.TemporaryDirectory(dir=os.environ["RUNNER_TEMP"]) as output:
        env["AF_DIRECTORY_OUTPUT"] = output
        env["WEBVIEW2_USER_DATA_FOLDER"] = str(
            Path(os.environ["RUNNER_TEMP"]) / "af-directory"
        )
        env["WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"] = "--enable-precise-memory-info"
        p = psutil.Popen(
            [Path("native/target/debug/astral-forge.exe")],
            env=env,
            stderr=subprocess.PIPE,
        )
        try:
            deadline = time.monotonic() + 185
            measured = set()
            last = ""
            while time.monotonic() < deadline:
                assert p.poll() is None
                hits = []

                def find(hwnd, hits):
                    if win32process.GetWindowThreadProcessId(hwnd)[1] == p.pid:
                        title = win32gui.GetWindowText(hwnd)
                        if title.startswith("AF test "):
                            hits.append(title)

                win32gui.EnumWindows(find, hits)
                for title in hits:
                    if title == last:
                        continue
                    print(title, flush=True)
                    last = title
                    assert "failed" not in title
                    if title == "AF test scaled":
                        assert measured == {20000, 32768, 65536, 100000}
                        return
                    if title.startswith("AF test measured "):
                        n = int(title.split()[-1])
                        row = json.loads(
                            (Path(output) / f"directory-{n}.json").read_text()
                        )
                        row["nativeRSS"] = p.memory_info().rss
                        row["childrenRSS"] = sum(
                            child.memory_info().rss
                            for child in p.children(recursive=True)
                            if child.is_running()
                        )
                        row["catalogMiBs"] = round(
                            row["bytes"] * 1000 / row["loadMs"] / 1048576, 2
                        )
                        row["observationsPerSecond"] = round(
                            row["delivered"] * 1000 / row["subscriptionMs"], 2
                        )
                        print(
                            "Directory scaling",
                            json.dumps(row, sort_keys=True),
                            flush=True,
                        )
                        assert (
                            row["size"] == n
                            and row["delivered"] >= 8
                            and row["frames"] > 10
                        )
                        assert row["heapBytes"] and 0 < row["mounted"] <= 32
                        measured.add(n)
                time.sleep(0.1)
            raise TimeoutError(last)
        finally:
            finish(p)


if __name__ == "__main__":
    measure()
