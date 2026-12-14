"""Prepare a fresh, ignored combined source tree from the specified local Git objects only."""

from pathlib import Path
import json
import re
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent


def git(*args):
    return subprocess.check_output(
        ["git", "--no-replace-objects", *args], cwd=HERE.parent
    )


def prepare():
    pins = json.loads((HERE / "stack/revisions.json").read_text())
    if set(pins) != {
        "sentinel",
        "windows-native",
        "hardware",
        "gpu",
        "graphics",
        "etw",
        "profiling",
        "echo",
    }:
        raise ValueError("missing stack member")
    sources = []
    for name, revision in pins.items():
        if not re.fullmatch("[0-9a-f]{40}", revision):
            raise ValueError("full revision required")
        tree = f"crates/{name}/"
        files = git("ls-tree", "-rl", revision, "--", tree).decode().splitlines()
        total = 0
        if not 1 <= len(files) <= 200:
            raise ValueError("unexpected source count")
        for line in files:
            mode, kind, sha, n, path = line.split(None, 4)
            total += int(n)
            if (
                mode not in ("100644", "100755")
                or kind != "blob"
                or total > 4 << 20
                or not path.startswith(tree)
                or not re.fullmatch(r"[a-zA-Z0-9_./-]+", path)
                or ".." in Path(path).parts
                or ".git" in Path(path).parts
            ):
                raise ValueError("invalid tree entry")
            sources.append((path, sha))
    parent = HERE / "target"
    parent.mkdir(exist_ok=True)
    root = Path(tempfile.mkdtemp(prefix="stack-", dir=parent))
    for path, sha in sources:
        dst = root / path
        dst.parent.mkdir(exist_ok=True, parents=True)
        with dst.open("xb") as stream:
            stream.write(git("cat-file", "blob", sha))
    for rel in ["Cargo.toml", "Cargo.lock", "tests/stack.rs", "examples/native.rs"]:
        dst = root / "qualification/stack" / rel
        dst.parent.mkdir(exist_ok=True, parents=True)
        with dst.open("xb") as stream:
            stream.write((HERE / "stack" / rel).read_bytes())
    return root


if __name__ == "__main__":
    print(prepare())
