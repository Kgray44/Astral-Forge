"""Review closed Phase 1/T10 journey checkpoints offline, without starting a controller."""

import argparse
import hashlib
import json
from pathlib import Path

REASONS = {
    "ready",
    "interactive",
    "thermal hold",
    "contention",
    "power hold",
    "desktop memory",
    "overlapping work",
}


def endings(tails, longest, steps, ready, target):
    """Which ready streaks can end this interval given the checkpoint totals?"""
    states = {(tail, longest, 0) for tail in tails}
    for _ in range(steps):
        next_states = set()
        for tail, peak, used in states:
            if tail == 4:  # The real loop stops on the first successful streak.
                continue
            next_states.add((0, peak, used))
            if used < ready and tail < target:
                next_states.add((tail + 1, max(peak, tail + 1), used + 1))
        states = next_states
    return {tail for tail, peak, used in states if peak == target and used == ready}


def review(checkpoints):
    """Validate cumulative summaries. Never sum the cumulative rows."""
    previous = {}
    checks = longest = 0
    tails = {0}
    for row in checkpoints:
        n = row["checks"]
        counts = row["reasons"]
        streak = row["longest_ready"]
        if (
            type(n) is not int
            or type(streak) is not int
            or not isinstance(counts, dict)
            or not counts.keys() <= REASONS
            or any(type(v) is not int or v <= 0 for v in counts.values())
            or sum(counts.values()) != n
            or any(counts.get(k, 0) < v for k, v in previous.items())
            or not checks < n <= min(checks + 30, 120)
            or longest == 4
            or not longest <= streak <= min(4, counts.get("ready", 0))
            or (n % 30 and streak != 4)
        ):
            raise ValueError("inconsistent admission checkpoint")
        added = counts.get("ready", 0) - previous.get("ready", 0)
        tails = endings(tails, longest, n - checks, added, streak)
        if not tails:
            raise ValueError("impossible ready streak")
        checks, longest, previous = n, streak, counts
    return dict(checks=checks, reasons=previous, longest_ready=longest)


def bounded(path, limit):
    with path.open("rb") as f:
        data = f.read(limit + 1)
    if len(data) > limit:
        raise ValueError("oversized receipt")
    return data


def unique(items):
    fields = dict(items)
    if len(fields) != len(items):
        raise ValueError("duplicate checkpoint field")
    return fields


def audit(folder):
    """Report saved evidence only. Publication cannot establish successful cleanup."""
    log = folder / "admission.jsonl"
    data = bounded(log, 16384) if log.exists() else b""
    result = review(json.loads(line, object_pairs_hook=unique) for line in data.splitlines())
    pending = folder / "pending.txt"
    interrupted = folder / "interrupted.txt"
    complete = folder / "complete.txt"
    if not data and not any(p.exists() for p in (pending, interrupted, complete)):
        raise ValueError("no journey evidence")
    if complete.exists():
        if (
            interrupted.exists()
            or pending.exists()
            or bounded(complete, 7) != b"journey"
            or result["longest_ready"] != 4
        ):
            raise ValueError("inconsistent journey publication")
        state = "published"
    elif interrupted.exists():
        if bounded(interrupted, 1024).split()[:1] != [b"journey"]:
            raise ValueError("unexpected interruption marker")
        state = "interrupted"
    else:
        state = "unpublished"
    return dict(
        **result,
        publication=state,
        pending=pending.exists(),
        admission_sha256=hashlib.sha256(data).hexdigest() if data else None,
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    try:
        print(json.dumps(audit(parser.parse_args().folder), allow_nan=False))
    except (OSError, KeyError, TypeError, ValueError, RecursionError):
        parser.exit(1, "Missing or inconsistent journey evidence. Exclude this attempt.\n")
