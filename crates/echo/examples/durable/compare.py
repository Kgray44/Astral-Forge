"""Compare hosted 10k runs on the same runner, including the original schema."""
import json
from pathlib import Path
import sys


def check(records):
    cases = {(r["mode"], r["rep"], "summary_records" in r["layout"]): r for r in records}
    assert len(cases) == len(records) == 8
    for mode, rep in (("zlib", 0), ("zlib", 1), ("zlib", 2), ("paced", 0)):
        old, new = (cases[mode, rep, current] for current in (False, True))
        for k in ("input_samples", "input_frames", "source_frame_bytes", "source_catalog_bytes",
                  "commits", "compacted", "retained_samples", "retained_frame_json", "nulls", "events"):
            assert old[k] == new[k], (mode, rep, k)
        for r in (old, new):
            assert r["active"] == 10000 and r["layout"]["cache_size"] == -2048
            assert r["layout"]["synchronous"] == 2 and r["recovery"]["marker"]
            assert r["dropped"] == r["rejected"] == 0
            assert r["layout"]["summaries"] == 49100
            assert len(r["reads"]) == 2
            assert sum(q["started_during_retention"] for q in r["reads"]) > 0
            assert sum(q["overlapping_reader"] for q in r["reads"]) > 0
        assert new["recovery"]["verified"] == old["recovery"]["verified"]
        assert old["layout"]["journal_mode"] == "delete" and old["recovery"]["hot_journal_bytes"] > 512
        assert new["layout"]["journal_mode"] == "wal" and new["recovery"]["wal_bytes"] > 262144
        assert new["layout"]["database_bytes"] * 2 < old["layout"]["database_bytes"]
        assert new["layout"]["summary_bytes"] * 3 < old["layout"]["summary_bytes"]
        assert new["io"]["through_close_bytes"] < old["io"]["through_close_bytes"]
        timeouts = [sum(q["timeouts"] for q in r["reads"]) for r in (old, new)]
        print(mode, rep, "timeouts before / after", *timeouts)
        assert timeouts[1] == 0
        if mode == "paced":
            assert new["overdue"] == 0
            assert new["recovery"]["verified"]["summary_audit"] == {"count": 49100, "crc": 2107485759}


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Enable assertions for receipt checks")
    check([json.loads(line) for line in Path(sys.argv[1]).read_text().splitlines()])
