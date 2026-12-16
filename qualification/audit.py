"""Match exact dependency identities to reviewed metadata. No installs or network access."""

from pathlib import Path
import json
import sys
import tomllib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent


def npm_inputs(packages, covered):
    for path, pkg in packages.items():
        if path:
            key = ("npm", path.split("node_modules/")[-1], pkg["version"], pkg["integrity"])
            if key not in covered or pkg.get("license") != covered[key]:
                raise ValueError("npm identity or license declaration needs review")
            yield key


def locked(root, covered, *, staged=False):
    pins = json.loads((HERE / "stack/revisions.json").read_text(encoding="utf8"))
    crates = set(pins) - {"explorer", "phase1", "fusion"}
    paths = [root / "qualification/stack/Cargo.lock"]
    if staged:
        paths.append(root / "fusion/native/Cargo.lock")
        paths.extend(
            root / "crates" / member / "Cargo.lock" for member in sorted(crates)
        )
    else:
        paths.append(HERE / "Cargo.lock")
        paths.extend(sorted((root / "crates").glob("*/Cargo.lock")))
    if staged or (root / "native/Cargo.toml").exists():
        paths.append(root / "native/Cargo.lock")
    for name in paths:
        for pkg in tomllib.loads(name.read_text(encoding="utf8"))["package"]:
            if "source" in pkg:
                if (
                    pkg["source"]
                    != "registry+https://github.com/rust-lang/crates.io-index"
                ):
                    raise ValueError("unreviewed registry")
                yield "cargo", pkg["name"], pkg["version"], pkg["checksum"]
            elif not pkg["name"].startswith("astral-"):
                raise ValueError("unreviewed local package")
    npm = json.loads((root / "package-lock.json").read_text(encoding="utf8"))
    yield from npm_inputs(npm["packages"], covered)
    if staged:
        return
    for line in (root / "requirements.txt").read_text().splitlines():
        name, version = line.split("==")
        yield "python", name, version, None


def check(stage=None):
    inventory = json.loads((HERE / "licenses.json").read_text(encoding="utf8"))
    licenses = inventory["licenses"]
    covered = {}
    for row in inventory["packages"]:
        ecosystem, name, version, digest, expression = row
        key = (ecosystem, name, version, digest)
        if key in covered or expression not in licenses:
            raise ValueError("unknown license or duplicate entry")
        covered[key] = expression
    observed = set(locked(ROOT, covered))
    if stage is not None:
        observed.update(locked(Path(stage), covered, staged=True))
    if observed - covered.keys():
        raise ValueError("dependency change requires license review")
    return len(covered)


if __name__ == "__main__":
    print(
        check(*sys.argv[1:]),
        "reviewed package identities. Distribution requires separate clearance.",
    )
