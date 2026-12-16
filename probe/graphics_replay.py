"""Offline end-to-end check with the published PresentMon 2.6.1 Gold case 1 ETL."""

import json
from pathlib import Path
import subprocess as sp
import tempfile
import time

import graphics as g


def check():
    fixture = g.ROOT / ".private/test_case_1.etl"
    if (
        g.digest(g.CONSOLE, 980320) != g.SHA
        or g.digest(fixture, 9099819)
        != "5a200b1d03eb2ee9f29a22ca9b0dee05d189087eaaabf80df43f3627804c4517"
    ):
        raise ValueError("Unexpected fixture or console")
    g.reserve(96 * 1024**2)
    with tempfile.TemporaryDirectory(dir=fixture.parent) as temp:
        for compat in (False, True):
            opts = g.flags(1564, "unused", 1, compat)
            # Same metric options as live capture. No live session or timer.
            csv = sp.check_output(
                [
                    str(g.CONSOLE),
                    "--etl_file",
                    str(fixture),
                    "--process_id",
                    "1564",
                    *opts[opts.index("--output_stdout") :],
                ],
                timeout=10,
                cwd=temp,
            )
            if len(csv) > 65536 or len(csv.splitlines()) != 41:
                raise ValueError("Unexpected case size")
            times = []
            for trial in range(3):
                path = Path(temp) / "events.jsonl"
                # Upstream supplied a trace, not a resolvable local process.
                # Boot and creation ticks here identify the test harness only.
                start = time.perf_counter_ns()
                summary = json.loads(
                    sp.check_output(
                        [
                            str(g.WORKER),
                            "recorded-fixture",
                            "10000000",
                            "-",
                            str(path),
                            "fixture",
                            "gold",
                            "1564",
                            "1",
                        ],
                        input=csv,
                        timeout=5,
                        cwd=temp,
                    )
                )
                times.append((time.perf_counter_ns() - start) / 1e6)
                metadata = dict(
                    complete=True,
                    sha256=g.digest(path),
                    run="gold",
                    pid=1564,
                    boot="fixture",
                    creationTicks="1",
                    qpcHz=10000000,
                    conditions={"refreshHz": None},
                )
                replay = g.replay(path.parent, metadata)
                if trial == 0:
                    tape = json.loads(g.encode_tape(path.parent, metadata))["body"]
                    source = [
                        json.loads(line)["body"]
                        for line in path.read_bytes().splitlines()
                    ]
                    if (
                        tape["id"] != "gold"
                        or not tape["closed"]
                        or tape["catalog"] != source[0]
                        or tape["batches"] != source[1:]
                    ):
                        raise ValueError("Tape export mismatch")
                if replay != summary or len(summary) != 2:
                    raise ValueError("Replay mismatch")
                chain = summary["0x2408E0B7CA0"]
                key = "DisplayLatency" if compat else "derived.cpu_start_to_display"
                if abs(chain["means_ms"][key][1] - 1500.4683 / 25) > 0.0001:
                    raise ValueError("Latency mismatch")
                size = path.stat().st_size
                path.unlink()
            print(
                json.dumps(
                    dict(
                        mode="v2" if compat else "default",
                        rows=40,
                        bytes=size,
                        workerWallMs=times,
                    )
                )
            )


if __name__ == "__main__":
    check()
