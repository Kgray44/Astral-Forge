"""Fixed 96-sample local feasibility comparison, no persistent store."""

from pathlib import Path
from tempfile import TemporaryDirectory
import sqlite3
import json
import time
import sys
import zlib

with open(sys.argv[1]) as stream:
    rows = [
        json.dumps(x["sample"], separators=(",", ":")).encode()
        for x in map(json.loads, stream)
        if "sample" in x
    ][:96]
if len(rows) != 96 or any(len(r) > 2048 for r in rows):
    raise ValueError("need 96 bounded samples")
print(sqlite3.sqlite_version)
for i in range(3):
    for compressed in [False, True] if i % 2 == 0 else [True, False]:
        with TemporaryDirectory(dir="captures") as temp:
            db = Path(temp) / "data.sqlite"
            conn = sqlite3.connect(db)
            conn.execute("create table batch(id integer primary key, body blob)")
            start = time.perf_counter()
            for j in range(0, len(rows), 16):
                batch = rows[j : j + 16]
                if compressed:
                    batch = [zlib.compress(b"\n".join(batch), 3)]
                conn.executemany(
                    "insert into batch(body) values(?)", [(b,) for b in batch]
                )
                conn.commit()
            mid = time.perf_counter()
            recovered = []
            for (b,) in conn.execute("select body from batch order by id"):
                recovered.extend(zlib.decompress(b).splitlines() if compressed else [b])
            end = time.perf_counter()
            conn.close()
            if rows != recovered:
                raise IOError("round trip failed")
            print(
                compressed,
                db.stat().st_size,
                round((mid - start) * 1000, 2),
                round((end - mid) * 1000, 3),
            )
