"""Allowlisted aggregate report from one complete run only."""

from collections import defaultdict
import json
import statistics as st
import sys


def summarize(path):
    rows = defaultdict(list)
    with open(path) as f:
        samples = []
        for line in f:
            e = json.loads(line)
            if "start" in e:
                samples = []
            if "sample" in e:
                samples.append(e["sample"])
            if "result" in e:
                rows[e["case"]].append((e["result"], samples[:]))
        if not e.get("complete"):
            raise ValueError("incomplete session")
    for name, runs in rows.items():
        if len(runs) != 3:
            raise ValueError("incomplete repetitions")
        vals = [v for _, group in runs for v in group]

        def mean(key):
            return round(st.mean(d[key] for d in vals), 2)

        print(
            name,
            "CPU%",
            mean("busy"),
            "CPU W",
            mean("cpuW"),
            "APU W",
            mean("apuW"),
            "GPU W",
            mean("power"),
            "zone peak",
            max(d["zone"] for d in vals),
            "GPU peak",
            max(d["temp"] for d in vals),
        )
        for k in (
            "medianMs",
            "p95Ms",
            "cyclesPerSecond",
            "writeMiBs",
            "readMiBs",
            "flushBatchMs",
        ):
            if k in runs[0][0]:
                data = [r[k] for r, _ in runs]
                print(" ", k, round(st.mean(data), 3), "+/-", round(st.stdev(data), 3))


if __name__ == "__main__":
    summarize(sys.argv[1])
