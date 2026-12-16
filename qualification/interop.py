"""Cross-language exclusion on the T0 unit test's disposable Windows name."""

import json
import os
from pathlib import Path
import subprocess
import sys

from test_machine import lease


def bridge(stage, crate, name):
    result = subprocess.run(
        [
            "cargo",
            "build",
            "--locked",
            "--manifest-path",
            str(stage / "crates" / crate / "Cargo.toml"),
            "--bin",
            name,
            "--message-format=json",
        ],
        capture_output=True,
        check=True,
        timeout=180,
    )
    (binary,) = [
        record["executable"]
        for line in result.stdout.splitlines()
        if (record := json.loads(line)).get("executable")
        and record["target"]["name"] == name
    ]
    return binary


def exchange(command, pulses, messages, *, denied=False):
    raw = b"".join(json.dumps(p).encode("ascii") + b"\n" for p in pulses)
    result = subprocess.run(
        command,
        input=raw,
        capture_output=True,
        timeout=5,
        creationflags=subprocess.CREATE_NO_WINDOW,
    )
    if result.returncode != int(denied) or result.stdout.splitlines() != messages:
        raise RuntimeError(
            f"Unexpected admission response from {Path(command[0]).name}"
        )


def check_bridges(stage):
    # Only the standalone stdin policy helpers. No vendor API, trace or sensor.
    gpu = [bridge(stage, "gpu", "gpu-admission")]
    frames = [
        bridge(stage, "graphics", "astral-graphics"),
        "functional-budget",
        "2",
        "2",
    ]
    floor = 30 << 30

    def pulse(op, *, ac=True, quiet=True, clear=True, low=True, storage=True):
        return [op, ac, quiet, clear, low, storage, [floor + (64 << 20) + 1, floor + 1]]

    start = [pulse("pnp"), pulse("nvml")]
    exchange(gpu, [*start, pulse("release"), pulse("done")], [b"ok"] * 4)
    for key in ("ac", "quiet", "clear", "low", "storage"):
        loss = pulse("check", **{key: False})
        exchange(gpu, [*start, loss], [b"ok", b"ok", b"Denied"], denied=True)
    exchange(gpu, [*start, pulse("adl")], [b"ok", b"ok", b"Conflict"], denied=True)
    exchange(gpu, [pulse("pnp")], [b"ok"], denied=True)  # EOF without cleanup

    for drive in (0, 1):
        command = [*frames, str(drive)]
        free = [floor + 1, floor + 1]
        free[drive] += 192 << 20
        exchange(command, [free, free], [b"ok", b"ok"])
        for volume in (0, 1):
            pressure = free.copy()
            pressure[volume] -= 1
            exchange(command, [free, pressure, free], [b"ok"], denied=True)
        exchange(command, [free, []], [b"ok"], denied=True)
    print(
        "T3 and T4 admission helpers rejected conflicts, lost conditions and volume pressure"
    )


def check(stage):
    # Only the existing Rust unit test can choose a disposable lock name.
    run = subprocess.run(
        [
            "cargo",
            "test",
            "--locked",
            "--manifest-path",
            str(stage / "crates/sentinel/Cargo.toml"),
            "--lib",
            "--no-run",
            "--message-format=json",
        ],
        stdout=subprocess.PIPE,
        check=True,
        timeout=180,
    )
    (binary,) = [
        record["executable"]
        for line in run.stdout.splitlines()
        if (record := json.loads(line)).get("executable")
        and record["target"]["name"] == "astral_sentinel"
    ]
    owner = str(os.getpid())

    def child(mode, expected):
        result = subprocess.run(
            [binary, "--exact", "admission::machine::tests::contender"],
            env=dict(os.environ, T8_LEASE_FIXTURE=mode, T8_LEASE_TEST_PID=owner),
            capture_output=True,
            timeout=10,
            creationflags=subprocess.CREATE_NO_WINDOW,
        )
        if result.returncode != expected or (
            expected == 0 and b"1 passed" not in result.stdout
        ):
            raise RuntimeError("Sentinel controller did not enforce exclusion")

    name = f"{lease.NAME}.Test.{owner}"
    with lease._acquire(name):
        child("conflict", 0)
    child("exit", 13)
    with lease._acquire(name):
        child("conflict", 0)
    print("Python excluded Rust across process boundaries and recovered")
    check_bridges(stage)


if __name__ == "__main__":
    if os.name != "nt" or len(sys.argv) != 2:
        sys.exit("Expected a trusted Windows lab stage")
    check(Path(sys.argv[1]))
