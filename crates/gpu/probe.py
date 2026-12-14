"""Bounded private smoke and observer comparison for the T3 Sentinel worker."""
import json
import queue
import subprocess
import threading
import time
from pathlib import Path


SOURCES = ("pnp", "dxgi", "dxcore", "nvml", "nvapi", "adl", "igcl", "clients", "engines")
ROOT = Path(__file__).resolve().parent
EXE = ROOT / "target/debug/astral-gpu.exe"
BOOT = "private-window"
START = time.perf_counter_ns()


class Worker:
    def __init__(self, source):
        if source not in SOURCES or not __debug__:
            raise RuntimeError("worker validation required")
        self.source = source
        self.child = subprocess.Popen([EXE, source, BOOT], stdin=subprocess.PIPE,
                                      stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        self.responses = queue.Queue(maxsize=2)
        self.thread = threading.Thread(target=self.receive, daemon=True)
        self.thread.start()

    def receive(self):
        while True:
            data = self.child.stdout.readline(8388609)
            self.responses.put(data, timeout=1)
            if not data:
                break

    def call(self, body):
        self.child.stdin.write(json.dumps(dict(version=1, body=body)).encode() + b"\n")
        self.child.stdin.flush()
        try:
            data = self.responses.get(timeout=3)
        except queue.Empty as e:
            raise TimeoutError("worker deadline") from e
        if not data or not data.endswith(b"\n"):
            raise RuntimeError(f"worker disconnected {self.child.poll()}")
        response = json.loads(data)
        assert response["version"] == 1
        result = response["body"]
        if "Err" in result:
            raise RuntimeError(result["Err"])
        return result["Ok"]

    def __enter__(self):
        return self

    def discover(self):
        assert self.call("Initialize") == "Ready"
        self.catalog = self.call("Discover")["Catalog"]
        self.ids = [m["id"] for m in self.catalog["metrics"]]
        assert len(set(self.ids)) == len(self.ids) > 0

    def sample(self):
        stamp = dict(boot=BOOT, run=str(START), mono_us=(time.perf_counter_ns()-START)//1000,
                     utc_us=time.time_ns()//1000)
        batch = self.call(dict(Sample=dict(ids=self.ids, stamp=stamp)))["Batch"]
        assert batch["generation"] == self.catalog["generation"]
        assert batch["stamp"] == stamp
        assert [s["id"] for s in batch["samples"]] == self.ids
        for s in batch["samples"]:
            assert (s["quality"] == "Good") == (s["value"] is not None)
        return batch

    def __exit__(self, kind, *_):
        try:
            if not kind:
                assert self.call("Shutdown") == "Stopped"
                assert self.child.wait(timeout=2) == 0
        finally:
            if self.child.poll() is None:
                self.child.kill()
                self.child.wait(timeout=2)
            self.thread.join(timeout=2)
            self.child.stdout.close()
            self.child.stdin.close()
