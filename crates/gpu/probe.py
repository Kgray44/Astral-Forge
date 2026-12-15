"""Bounded private smoke and observer comparison for the T3 Sentinel worker."""
import json
import queue
import subprocess
import sys
import threading
import time
from pathlib import Path


SOURCES = ("pnp", "dxgi", "dxcore", "nvml", "nvapi", "adl", "igcl", "clients", "engines")
ROOT = Path(__file__).resolve().parent
EXE = ROOT / "target/debug/astral-gpu.exe"
BOOT = "private-window"
START = time.perf_counter_ns()
MAX_FRAME = 8 * 1024 * 1024
DEADLINE = 3


class Worker:
    def __init__(self, source):
        if source not in SOURCES or not __debug__:
            raise RuntimeError("worker validation required")
        self.source = source
        self.start([EXE, source, BOOT])

    def start(self, command):
        self.child = subprocess.Popen(command, stdin=subprocess.PIPE,
                                      stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        self.requests = queue.Queue(maxsize=1)
        self.responses = queue.Queue(maxsize=1)
        self.thread = threading.Thread(target=self.exchange, daemon=True)
        try:
            self.thread.start()
        except BaseException:
            self.stop()
            raise

    def exchange(self):
        try:
            while (request := self.requests.get()) is not None:
                view = memoryview(request)
                while view:
                    sent = self.child.stdin.write(view)
                    if not sent:
                        raise OSError("worker input closed")
                    view = view[sent:]
                self.child.stdin.flush()
                data = self.child.stdout.readline(MAX_FRAME + 1)
                self.responses.put_nowait(data)
                if not data:
                    break
        except (OSError, ValueError):
            self.responses.put_nowait(b"")

    def call(self, body):
        request = json.dumps(dict(version=1, body=body), separators=(",", ":")).encode() + b"\n"
        data = self.transfer(request)
        response = json.loads(data)
        if response["version"] != 1:
            raise RuntimeError("unsupported protocol version")
        result = response["body"]
        if "Err" in result:
            raise RuntimeError(result["Err"])
        return result["Ok"]

    def transfer(self, request):
        if len(request) > MAX_FRAME:
            raise RuntimeError("oversize worker request")
        try:
            self.requests.put_nowait(request)
            data = self.responses.get(timeout=DEADLINE)
        except (queue.Full, queue.Empty) as e:
            # Never start another RPC after an ambiguous timeout.
            raise TimeoutError("worker exchange deadline") from e
        if not data or len(data) > MAX_FRAME or not data.endswith(b"\n"):
            raise RuntimeError("invalid worker frame or disconnect")
        return data

    def __enter__(self):
        return self

    def discover(self):
        assert self.call("Initialize") == "Ready"
        self.catalog = self.call("Discover")["Catalog"]
        if self.catalog["provider"] != "graphics." + self.source:
            raise RuntimeError("unexpected worker identity")
        self.sequence = 0
        self.ids = [m["id"] for m in self.catalog["metrics"]]
        assert len(set(self.ids)) == len(self.ids) > 0

    def sample(self):
        stamp = dict(boot=BOOT, run=str(START), mono_us=(time.perf_counter_ns()-START)//1000,
                     utc_us=time.time_ns()//1000)
        batch = self.call(dict(Sample=dict(ids=self.ids, stamp=stamp)))["Batch"]
        if (any(batch[key] != self.catalog[key] for key in ("provider", "provider_version", "generation"))
                or batch["sequence"] != self.sequence + 1 or (batch["gap"] and self.sequence)):
            raise RuntimeError("discontinuous worker samples")
        self.sequence = batch["sequence"]
        assert batch["stamp"] == stamp
        assert [s["id"] for s in batch["samples"]] == self.ids
        for s in batch["samples"]:
            assert (s["quality"] == "Good") == (s["value"] is not None)
        return batch

    def stop(self):
        if self.child.poll() is None:
            self.child.kill()
        self.child.wait(timeout=2)
        if self.thread.ident is not None:
            try:
                self.requests.put_nowait(None)
            except queue.Full:
                # A timed-out request is still pending. The pipe is now closed.
                pass
            self.thread.join(timeout=2)
            if self.thread.is_alive():
                raise RuntimeError("worker pipe did not stop")
        self.child.stdout.close()
        try:
            self.child.stdin.close()
        except BrokenPipeError:
            pass

    def __exit__(self, kind, *_):
        try:
            if not kind:
                assert self.call("Shutdown") == "Stopped"
                assert self.child.wait(timeout=2) == 0
        finally:
            self.stop()


BRIDGE = EXE.with_name("gpu-admission.exe" if sys.platform == "win32" else "gpu-admission")


class Governor(Worker):
    """A single T0 Governor in a hardware-free child for the whole window."""
    def __init__(self):
        self.start([BRIDGE])

    def authorize(self, op, conditions):
        reply = self.transfer(json.dumps([op, *conditions]).encode() + b"\n")
        if reply.strip() != b"ok":
            raise RuntimeError("T0 denied " + op + " " + reply[:64].decode("ascii"))
        if op == "done" and self.child.wait(timeout=2):
            raise RuntimeError("T0 shutdown failed")

    def __exit__(self, *_):
        self.stop()
