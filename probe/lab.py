"""Reference laptop only. Explicit, low-duty synthetic microprobes, no settings."""

# Native and graphics controllers still own their own low-level lease.
from sensors import Sentinel as Sentinel
from sensors import AERO_GPU, reference_sensor, MiB, psutil
from machine_lease import qualification_lease
from contextlib import contextmanager
import concurrent.futures
import hashlib
import json
import math
import multiprocessing as mp
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
import win32evtlog as evt
import win32api

clock = time.perf_counter
stop = Path("captures/STOP")
cases = [
    "idle",
    "single",
    "dual",
    "burst",
    "memory",
    "storage-C",
    "storage-D",
    "development",
    "raster",
    "compute",
    "mixed",
]
guard = Path(os.environ["LOCALAPPDATA"]) / "AeroStorageWatch/ReserveGuard.ps1"


def admission(d, running=False):
    return _admission(d, running, faults_only=False)


def faults_admission(d, running=False):
    """Owner-selected CPU contention policy for a single attended Faults request."""
    return _admission(d, running, faults_only=True)


def _admission(d, running, *, faults_only):
    required = (
        "temp",
        "zone",
        "power",
        "apuW",
        "ceiling",
        "limit",
        "throttle",
        "reasons",
        "gpu",
        "busy",
        "free",
        "age",
        "collection_seconds",
    )
    if (
        any(type(d.get(k)) not in (int, float) or not math.isfinite(d[k]) for k in required)
        or (faults_only and not 0 <= d["busy"] <= 100)
        or d["collection_seconds"] < 0
        or d["age"] != d["collection_seconds"]
    ):
        return "sensor loss"
    if d["collection_seconds"] > 0.6:
        return "slow direct read"
    if d.get("ac") is not True:
        return "power transition"
    if d["limit"] < 100 or d["throttle"] or int(d["reasons"]) & 0xEC:
        return "hardware limit"
    if not 5 < d["zone"] < (88 if running else 83) or not 5 < d["temp"] < min(
        74 if running else 69, d["ceiling"] - 14
    ):
        return "thermal hold"
    if not 0 < d["apuW"] < 43 or not 0 < d["power"] < 40:
        return "power hold"
    start_cpu = 45 if faults_only else 35
    if (
        d["busy"] > (55 if running else start_cpu)
        or d["gpu"] > (50 if running else 30)
        or d["free"] < 6144
    ):
        return "contention"


def watch(d, running, *, walkthrough=False):
    if stop.exists():
        raise InterruptedError("manual stop")
    if any(
        shutil.disk_usage(v + ":/").free <= 30 * 1024 * MiB + 128 * MiB for v in "CD"
    ):
        raise InterruptedError("reserve")
    path = "*[System[(Provider[@Name='Microsoft-Windows-WHEA-Logger'] or (Provider[@Name='Display'] and EventID=4101)) and TimeCreated[timediff(@SystemTime)<=60000]]]"
    if evt.EvtNext(evt.EvtQuery("System", evt.EvtQueryChannelPath, path), 1, 0):
        raise InterruptedError("hardware event")
    if walkthrough and d.get("nvml_device") != AERO_GPU:
        raise InterruptedError("GPU identity unavailable")
    reason = admission(d, running)
    if reason and (
        running or reason not in ("thermal hold", "contention", "power hold")
    ):
        raise InterruptedError(reason)
    if (win32api.GetTickCount() - win32api.GetLastInputInfo()) % 2**32 < 5000:
        if running:
            raise InterruptedError("user return")
        return "interactive"
    return reason


def graphics(case):
    import moderngl

    ctx = moderngl.create_standalone_context(require=430)
    renderer = ctx.info["GL_RENDERER"]
    if "RTX 5070" not in renderer:
        raise RuntimeError("unqualified renderer " + renderer)
    if case == "compute":
        buf = ctx.buffer(reserve=4 * 65536)
        buf.bind_to_storage_buffer(0)
        kernel = ctx.compute_shader("""#version 430
        layout(local_size_x=64) in;
        layout(std430,binding=0) buffer Out {uint outp[];};
        void main(){uint i=gl_GlobalInvocationID.x; outp[i]=i*37u+11u;}""")

        def work():
            kernel.run(1024)
            ctx.memory_barrier()
            return int.from_bytes(buf.read(4, 65535 * 4), "little") == 65535 * 37 + 11
    else:
        target = ctx.simple_framebuffer((512, 512))
        target.use()
        program = ctx.program(
            vertex_shader="""#version 430
        void main(){vec2 p=vec2((gl_VertexID<<1)&2,gl_VertexID&2);
                    gl_Position=vec4(p*2.-1.,0.,1.);}""",
            fragment_shader="""#version 430
        out vec4 color;
        void main(){color=vec4(gl_FragCoord.xy/512.,1.,1.);}""",
        )
        mesh = ctx.vertex_array(program, [])

        def work():
            target.clear()
            mesh.render(vertices=3)
            return target.read(viewport=(256, 256, 1, 1)) == bytes([128, 128, 255])

    return work, renderer


def worker(case, pipe):
    psutil.Process().nice(psutil.BELOW_NORMAL_PRIORITY_CLASS)
    block = bytes(range(256)) * 4096
    digest = hashlib.sha256(block).digest()
    source = "\n".join(f"def f{i}(x): return x * {i} + 11" for i in range(128))

    def develop():
        scope = {}
        exec(compile(source, "synthetic", "exec"), scope)
        return scope["f127"](2) == 265

    def hash_one():
        return hashlib.sha256(block).digest() == digest

    def copy():
        return bytearray(block) == block

    renderer = None
    if case in ("raster", "compute"):
        op, renderer = graphics(case)
    elif case == "development":
        op = develop
    elif case == "memory":
        op = copy
    else:
        op = hash_one
    if case.startswith("storage"):
        # Delete-on-close survives termination by the watchdog.
        scratch = "captures" if case.endswith("C") else "D:/"
        with tempfile.NamedTemporaryFile(
            dir=scratch, prefix="astral-", buffering=0
        ) as f:
            for count in (1, 8):
                f.seek(0)
                start = clock()
                for _ in range(count):
                    if f.write(block) != MiB:
                        raise IOError("short write")
                os.fsync(f.fileno())
                written = clock() - start
                f.seek(0)
                start = clock()
                for _ in range(count):
                    if f.read(MiB) != block:
                        raise IOError("readback")
                elapsed = clock() - start
        time.sleep(0.55)
        pipe.send(
            dict(
                writeMiBs=count / written,
                readMiBs=count / elapsed,
                flushBatchMs=written * 1000,
            )
        )
        return
    if case == "idle":
        time.sleep(2)
        pipe.send(dict(seconds=2))
        return
    lanes = [op, develop] if case == "mixed" else [op, op] if case == "dual" else [op]
    with concurrent.futures.ThreadPoolExecutor(len(lanes)) as pool:
        if not op():
            raise ValueError("warmup")
        time.sleep(0.15)
        samples = []
        start = clock()
        for i in range(24):
            before = clock()
            count = 4 if case == "burst" else 1
            for _ in range(count):
                if not (
                    op() if len(lanes) == 1 else all(pool.map(lambda fn: fn(), lanes))
                ):
                    raise ValueError("incorrect result")
            samples.append((clock() - before) * 1000 / count)
            time.sleep(0.065 if case == "burst" else 0.04)
        elapsed = clock() - start
    pipe.send(
        dict(
            renderer=renderer,
            seconds=elapsed,
            cycles=len(samples) * count,
            cyclesPerSecond=len(samples) * count / elapsed,
            medianMs=statistics.median(samples),
            p95Ms=sorted(samples)[-2],
        )
    )


@contextmanager
def recording(kind):
    """Allocate once inside the outer guard. Keep failed and partial attempts."""
    if kind not in ("cost", "lab"):
        raise ValueError("unknown recording")
    Path("captures").mkdir(exist_ok=True)
    with tempfile.NamedTemporaryFile(
        mode="w",
        dir="captures",
        prefix=kind + "-",
        suffix=".jsonl",
        encoding="utf8",
        delete=False,
    ) as stream:
        try:
            yield stream
        except BaseException as error:
            reason = (
                str(error)
                if isinstance(error, InterruptedError)
                else type(error).__name__
            )
            print(
                json.dumps(dict(complete=False, reason=reason)), file=stream, flush=True
            )
            raise


@qualification_lease()
def run(names):
    subprocess.run(
        [
            "powershell.exe",
            "-NoProfile",
            "-File",
            guard,
            "-EstimatedCBytes",
            str(128 * MiB),
            "-EstimatedDBytes",
            str(64 * MiB if "storage-D" in names else 0),
        ],
        check=True,
    )
    print("Stop with Ctrl+C or create captures/STOP", flush=True)
    deadline = clock() + 190
    interrupted = False
    with recording("lab") as out:

        def record(**data):
            print(json.dumps(data), file=out, flush=True)

        def check(running):
            d = s.sample()
            record(sample=d)
            if clock() > deadline:
                raise InterruptedError("session timeout")
            return watch(d, running)

        with reference_sensor() as s:
            for rep in range(3):
                for name in names:
                    for attempt in range(100):
                        time.sleep(0.55)
                        if not check(False):
                            break
                    else:
                        raise InterruptedError("no quiet window")
                    receive, send = mp.Pipe(False)
                    p = mp.Process(target=worker, args=(name, send), daemon=True)
                    record(case=name, rep=rep, start=time.time())
                    p.start()
                    try:
                        start = clock()
                        while p.is_alive():
                            p.join(0.4)
                            try:
                                rss = (
                                    psutil.Process(p.pid).memory_info().rss
                                    if p.is_alive()
                                    else 0
                                )
                            except psutil.NoSuchProcess:
                                rss = 0
                            if clock() - start > 6 or rss > 512 * MiB:
                                raise InterruptedError("worker budget")
                            check(True)
                        if p.exitcode or not receive.poll(0.1):
                            raise InterruptedError("worker failed")
                        result = receive.recv()
                        record(case=name, rep=rep, result=result, end=time.time())
                        print(name, rep, result, flush=True)
                    except InterruptedError as error:
                        if str(error) != "user return":
                            raise
                        record(case=name, rep=rep, incomplete=str(error))
                        print(name, rep, "cancelled on input", flush=True)
                        interrupted = True
                    finally:
                        if p.is_alive():
                            p.kill()
                        p.join()
                        receive.close()
                        send.close()
        record(complete=not interrupted)


if __name__ == "__main__":
    if sys.argv[1:2] != ["--start"] or not set(sys.argv[2:]).issubset(cases):
        sys.exit("Use --start [case ...] on the inventoried AC laptop only")
    run(list(dict.fromkeys(sys.argv[2:])) or cases)
