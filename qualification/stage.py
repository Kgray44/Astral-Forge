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
    extra = {
        "phase1": [
            "native/Cargo.lock",
            "package-lock.json",
            "ui/port.mjs",
            "ui/port.test.mjs",
            "experience/first-ignition/integration.mjs",
        ],
        "fusion": [
            "native/Cargo.lock",
            "ui/explorer/model.ts",
            "ui/explorer/sentinel.ts",
            "ui/explorer/stream.ts",
        ],
        "explorer": [
            f"ui/explorer/{part}.ts"
            for part in ("model", "sentinel", "recordings", "directory")
        ],
    }
    if set(pins) != set(extra) | {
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
        paths = extra.get(name, [tree])
        files = git("ls-tree", "-rl", revision, "--", *paths).decode().splitlines()
        if name in extra and len(files) != len(paths):
            raise ValueError("missing pinned inputs")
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
                or not (path in paths if name in extra else path.startswith(tree))
                or not re.fullmatch(r"[a-zA-Z0-9_./-]+", path)
                or ".." in Path(path).parts
                or ".git" in Path(path).parts
            ):
                raise ValueError("invalid tree entry")
            if name == "fusion":
                path = "fusion/" + path
            sources.append((path, sha))
    parent = HERE / "target"
    parent.mkdir(exist_ok=True)
    root = Path(tempfile.mkdtemp(prefix="stack-", dir=parent))
    for path, sha in sources:
        dst = root / path
        dst.parent.mkdir(exist_ok=True, parents=True)
        with dst.open("xb") as stream:
            stream.write(git("cat-file", "blob", sha))
    for rel in [
        "Cargo.toml",
        "src/lib.rs",
        "src/bin/lab.rs",
        "src/accuracy.rs",
        "src/windows.rs",
        "stack/Cargo.toml",
        "stack/Cargo.lock",
        "stack/tests/stack.rs",
        "stack/examples/native.rs",
        "stack/examples/pipeline.rs",
        "stack/examples/discovery.rs",
    ]:
        dst = root / "qualification" / rel
        dst.parent.mkdir(exist_ok=True, parents=True)
        with dst.open("xb") as stream:
            stream.write((HERE / rel).read_bytes())
    (root / "ui/package.json").write_text('{"type":"module"}', encoding="utf8")
    (root / "fusion/ui/package.json").write_text('{"type":"module"}', encoding="utf8")
    return root


if __name__ == "__main__":
    print(prepare())
