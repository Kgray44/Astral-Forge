"""Local review package only. No network publication."""

from render import out, ff, sp, reserve, available, here
import hashlib
import json
import sys
import shutil


def run(*args):
    sp.run(
        [ff, "-nostdin", "-hide_banner", "-loglevel", "error", "-xerror", "-y", *args],
        cwd=out,
        check=True,
    )


def media():
    source = "Ignition-UHD-Silent.mp4"
    track = "Score/First-Ignition.wav"

    def mux(video, dest):
        run(
            "-i",
            video,
            "-i",
            track,
            "-c:v",
            "copy",
            "-c:a",
            "aac",
            "-b:a",
            "320k",
            "-movflags",
            "+faststart",
            dest,
        )

    mux(source, "First-Ignition-4K-HEVC.mp4")
    run(
        "-i",
        source,
        "-vf",
        "format=yuv420p",
        "-c:v",
        "h264_nvenc",
        "-preset",
        "p6",
        "-tune",
        "hq",
        "-rc",
        "vbr",
        "-cq",
        "14",
        "-b:v",
        "0",
        "-maxrate",
        "150M",
        "-bufsize",
        "200M",
        "-movflags",
        "+faststart",
        "Ignition-AVC-Silent.mp4",
    )
    mux("Ignition-AVC-Silent.mp4", "First-Ignition-4K-H264.mp4")
    run(
        "-i",
        source,
        "-i",
        track,
        "-vf",
        "scale=1920:1080:flags=lanczos,format=yuv420p",
        "-c:v",
        "h264_nvenc",
        "-preset",
        "p5",
        "-b:v",
        "8M",
        "-c:a",
        "aac",
        "-b:a",
        "224k",
        "-movflags",
        "+faststart",
        "First-Ignition-1080p.mp4",
    )
    for file in out.glob("*.mp4"):
        if file.name.startswith(("First-Ignition", "Ignition-")):
            run("-i", file.name, "-f", "null", "-")
            print("decoded", file.name, file.stat().st_size, flush=True)


def package():
    brand = out / "Brand"
    for name in ["icons", "emblem", "wordmark", "color", "source"]:
        for file in (here.parents[1] / "branding" / name).iterdir():
            if file.is_file() and file.suffix in {
                ".png",
                ".ico",
                ".svg",
                ".json",
                ".mjs",
                ".py",
            }:
                (brand / name).mkdir(exist_ok=True, parents=True)
                shutil.copy2(file, brand / name / file.name)
    shutil.copy2(here / "Review.html", out / "Review.html")
    shutil.copy2(out / "Cinematic.png", brand / "emblem" / "cinematic.png")
    shutil.copy2(out / "Starforge.obj", brand / "Starforge.obj")
    import zipfile

    kit = [
        p
        for p in brand.rglob("*")
        if p.is_file()
        and p.suffix in {".png", ".ico", ".svg", ".json", ".mjs", ".py", ".obj"}
    ]
    with zipfile.ZipFile(
        out / "Starforge-Brand.zip", "w", compression=zipfile.ZIP_DEFLATED
    ) as archive:
        for path in kit:
            archive.write(path, path.relative_to(brand))
    dest = out / "Review"
    dest.mkdir(exist_ok=True)
    for name in [
        "index.html",
        "preview.js",
        "preview.css",
        "Awakening.wav",
        "First-Ignition.wav",
    ]:
        shutil.copy2(here / "dist" / name, dest / name)
    run(
        "-i",
        "Starforge.png",
        "-vf",
        "scale=1280:720:flags=lanczos,crop=1280:640",
        "GitHub.png",
    )
    run("-i", "Starforge.png", "-vf", "scale=1600:900:flags=lanczos", "Reveal.png")
    files = [
        p
        for p in out.rglob("*")
        if p.is_file()
        and (
            p.parts[len(out.parts)] in ["Score", "Review", "Brand"]
            or p.parent == out
            and (
                p.stem
                in [
                    "Walkthrough",
                    "Review",
                    "Starforge-Brand",
                    "Observe",
                    "Understand",
                    "Refine",
                    "Transcend",
                    "Starforge",
                    "Core",
                    "Cinematic",
                    "GitHub",
                    "Reveal",
                    "Approach",
                    "Settled",
                    "pacing",
                ]
                or p.name.startswith(("Ignition-", "First-Ignition-"))
            )
        )
    ]
    index = [
        {
            "path": p.relative_to(out).as_posix(),
            "bytes": p.stat().st_size,
            "sha256": hashlib.file_digest(p.open("rb"), "sha256").hexdigest(),
        }
        for p in sorted(files)
    ]
    (out / "manifest.json").write_text(json.dumps(index, indent=2))


if __name__ == "__main__":
    reserve()
    available()
    if sys.argv[1] == "media":
        media()
    elif sys.argv[1] == "package":
        package()
    else:
        raise ValueError(sys.argv[1])
