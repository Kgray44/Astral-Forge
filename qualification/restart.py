"""Independently recount T10 restart inputs. Read only, never print raw fields."""

import hashlib
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
RECEIPT = ROOT / "docs/evidence/qualification-t8-restart.json"
MAX_BYTES = 2 << 20
FIELDS = ("batches", "samples", "nulls", "cached", "newly_hidden")
REVISION = "232e5163ffd938813fbf4f859d97dc6fef74f1dd"


def counts(raw, native=False):
    if native:
        rows = list(map(json.loads, raw.splitlines()))
        if not 1 <= len(rows) <= 32:
            raise ValueError("native frame count")
        values = [[m["value"] for m in r["metrics"].values()] for r in rows]
        # Phase 1 sends full snapshots. Its bridge sets sample age to zero.
        return (
            len(rows),
            sum(map(len, values)),
            sum(v is None for frame in values for v in frame),
            len(values[-1]),
            sum(v is not None for v in values[-1]),
        )

    envelope = json.loads(raw)
    tape = envelope["body"]
    batches = tape["batches"]
    if (
        envelope["version"] != 1
        or tape["closed"] is not True
        or not 1 <= len(batches) <= 64
    ):
        raise ValueError("incomplete tape")
    horizons = {m["id"]: m["cadence"]["stale_us"] for m in tape["catalog"]["metrics"]}
    latest = {}
    total = nulls = 0
    for batch in batches:
        if batch["gap"]:
            latest.clear()
        end = batch["stamp"]["mono_us"]
        for s in batch["samples"]:
            total += 1
            nulls += s["value"] is None
            latest[s["id"]] = (s["value"] is not None, end - s["age_us"])
    # Silence hides only the still-present numbers. A sparse final batch need
    # not contain every cached ID. Preserve already expired and missing slots.
    hidden = sum(
        present and end - observed < horizons[key]
        for key, (present, observed) in latest.items()
    )
    return len(batches), total, nulls, len(latest), hidden


def verify(paths):
    receipt = json.loads(RECEIPT.read_bytes())
    private = receipt["private"]
    pending = {r["sha256"]: r for r in private}
    if (
        receipt["revision"] != REVISION
        or len(pending) != len(private)
        or len(private) != 8
        or receipt["physical"] is not False
        or any(r["cleanup"] is not True for r in private)
        or [sum(r[k] for r in private) for k in FIELDS] != [141, 10502, 590, 3020, 905]
    ):
        raise ValueError("incomplete receipt")
    public = []
    for name in (
        "sentinel/tests/fixtures/psapi-process-count.json",
        "gpu/src/radeon.json",
        "etw/fixtures/memory-info.json",
    ):
        ref = REVISION + ":crates/" + name

        def git(*args):
            return subprocess.check_output(
                ["git", "--no-replace-objects", "cat-file", *args, ref], cwd=ROOT
            )

        if not 0 < int(git("-s")) <= MAX_BYTES:
            raise ValueError("public tape length")
        public.append(counts(git("blob")))
    if [sum(column) for column in zip(*public, strict=True)] != [11, 15, 2, 5, 4]:
        raise ValueError("public recording mismatch")
    if not paths:
        return "Three public inputs and receipt totals checked. Private inputs omitted."
    if len(paths) != len(private):
        raise ValueError("supply all eight private inputs")
    for path in paths:
        file = Path(path)
        if (
            file.is_symlink()
            or not file.is_file()
            or not 0 < file.stat().st_size <= MAX_BYTES
        ):
            raise ValueError("invalid recording")
        with file.open("rb") as f:
            raw = f.read(MAX_BYTES + 1)
        case = pending.pop(hashlib.sha256(raw).hexdigest(), None)
        if not case or counts(raw, case["case"].startswith("phase1-")) != tuple(
            case[k] for k in FIELDS
        ):
            raise ValueError("unknown, duplicate or mismatched recording")
    return (
        "Three public and eight private inputs matched. No physical or benchmark claim."
    )


if __name__ == "__main__":
    try:
        print(verify(sys.argv[1:]))
    except (OSError, ValueError, KeyError, TypeError, subprocess.CalledProcessError):
        sys.exit(
            "Restart receipt check failed. Check Git objects, input identities and completeness."
        )
