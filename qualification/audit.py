"""Match exact dependency identities to reviewed metadata. No installs or network access."""

from pathlib import Path
import json
import tomllib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
LOCKS = [
    "qualification/Cargo.lock",
    "qualification/stack/Cargo.lock",
    "crates/sentinel/Cargo.lock",
    "crates/echo/Cargo.lock",
    "crates/etw/Cargo.lock",
    "crates/profiling/Cargo.lock",
]


def locked():
    for name in LOCKS:
        for pkg in tomllib.loads((ROOT / name).read_text(encoding="utf8"))["package"]:
            if "source" in pkg:
                if (
                    pkg["source"]
                    != "registry+https://github.com/rust-lang/crates.io-index"
                ):
                    raise ValueError("unreviewed registry")
                yield "cargo", pkg["name"], pkg["version"], pkg["checksum"]
            elif not pkg["name"].startswith("astral-"):
                raise ValueError("unreviewed local package")
    npm = json.loads((ROOT / "package-lock.json").read_text(encoding="utf8"))
    for path, pkg in npm["packages"].items():
        if path:
            yield (
                "npm",
                path.split("node_modules/")[-1],
                pkg["version"],
                pkg["integrity"],
            )
    for line in (ROOT / "requirements.txt").read_text().splitlines():
        name, version = line.split("==")
        yield "python", name, version, None


def check():
    inventory = json.loads((HERE / "licenses.json").read_text(encoding="utf8"))
    licenses = inventory["licenses"]
    covered = {}
    for row in inventory["packages"]:
        ecosystem, name, version, digest, expression = row
        key = (ecosystem, name, version, digest)
        if key in covered or expression not in licenses:
            raise ValueError("unknown license or duplicate entry")
        covered[key] = expression
    if set(locked()) - covered.keys():
        raise ValueError("dependency change requires license review")
    return len(covered)


if __name__ == "__main__":
    print(
        check(),
        "reviewed package identities. Distribution requires separate clearance.",
    )
