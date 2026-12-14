"""Cross-language exclusion on the T0 unit test's disposable Windows name."""

import json
import os
from pathlib import Path
import subprocess
import sys

from test_machine import lease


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


if __name__ == "__main__":
    if os.name != "nt" or len(sys.argv) != 2:
        sys.exit("Expected a trusted Windows lab stage")
    check(Path(sys.argv[1]))
