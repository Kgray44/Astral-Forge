"""Small offline SQLite cross-check on real native batches. No hardware polling."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile
import time
import zlib


def replay(source):
    folder = Path("captures").resolve()
    assert source.resolve().is_relative_to(folder)
    assert source.stat().st_size <= 2 * 1024**2
    guard = Path(os.environ["LOCALAPPDATA"]) / "AeroStorageWatch/ReserveGuard.ps1"
    subprocess.run(
        [
            "powershell.exe",
            "-MTA",
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            str(guard),
            "-EstimatedCBytes",
            str(32 << 20),
            "-EstimatedDBytes",
            "0",
        ],
        check=True,
    )
    frames = source.read_bytes().splitlines()
    assert 5 <= len(frames) <= 32
    rows = [json.loads(b) for b in frames]
    assert all(b["version"] == 1 for b in rows)
    groups = []
    for i in range(0, len(rows), 5):
        timestamps = [b["utc"] for b in rows[i : i + 5]]
        groups.append(
            (
                min(timestamps),
                max(timestamps),
                b"[" + b",".join(frames[i : i + 5]) + b"]",
            )
        )

    def stamp():
        return time.perf_counter_ns() / 1e6

    with (source.parent / "offline-replay.jsonl").open("x") as receipt:
        for codec in (0, 1, 1, 0, 0, 1):
            if (folder / "STOP").exists():
                raise InterruptedError()
            with tempfile.TemporaryDirectory(dir=folder) as work:
                path = Path(work) / "scratch.sqlite"
                c = sqlite3.connect(path)
                c.executescript("""PRAGMA synchronous=FULL; PRAGMA journal_mode=DELETE;
                CREATE TABLE chunks(id INTEGER PRIMARY KEY,lo INTEGER NOT NULL,hi INTEGER NOT NULL,payload BLOB NOT NULL,codec INTEGER NOT NULL DEFAULT 0);
                CREATE INDEX by_time ON chunks(hi,lo); PRAGMA user_version=2;""")
                start = stamp()
                for lo, hi, data in groups:
                    with c:
                        c.execute(
                            "INSERT INTO chunks(lo,hi,payload,codec) VALUES(?,?,?,?)",
                            (lo, hi, zlib.compress(data, 3) if codec else data, codec),
                        )
                write = stamp() - start
                c.close()
                start = stamp()
                c = sqlite3.connect(path)
                assert c.execute("PRAGMA quick_check(1)").fetchone() == ("ok",)
                reopen = stamp() - start
                start = stamp()
                times = [b["utc"] for b in rows]
                lo, hi = min(times), max(times)
                found = []
                for blob, compressed in c.execute(
                    "SELECT payload,codec FROM chunks WHERE hi>=? AND lo<=? ORDER BY hi,id",
                    (lo, hi),
                ):
                    found.extend(
                        b
                        for b in json.loads(
                            zlib.decompress(blob) if compressed else blob
                        )
                        if lo <= b["utc"] <= hi
                    )
                query = stamp() - start
                assert found == rows
                c.close()
                row = dict(
                    codec=codec,
                    sqlite=sqlite3.sqlite_version,
                    count=len(rows),
                    bytes=path.stat().st_size,
                    write_ms=write,
                    reopen_ms=reopen,
                    query_ms=query,
                    sha256=hashlib.sha256(source.read_bytes()).hexdigest(),
                )
                print(json.dumps(row), file=receipt, flush=True)
                print(row)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("source", type=Path)
    replay(parser.parse_args().source)
