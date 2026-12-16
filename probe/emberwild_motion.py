"""Offline animation proof on a disposable hosted runner, separate from the UI film."""

import base64
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time


# Only the isolated study bundle uses a 40 ms animation interval. The desktop
# and wall-clock tests retain the ordinary software limits. Keep actual
# rendering, software detail budgets, placement, engraving and camera easing.
BUILD = r"""
import {build} from 'esbuild';
const result = await build({
  entryPoints: ['probe/emberwild_motion.mjs'],
  write: false, bundle: true, format: 'iife',
  plugins: [{
    name: 'offline-timestep',
    setup(b) {
      b.onResolve({filter: /^\.\.\/registry\.ts$/}, a =>
        a.importer.endsWith('/emberwild/renderer.js')
          ? {path: 'clock', namespace: 'study'} : undefined);
      b.onLoad({filter: /.*/, namespace: 'study'}, () => ({
        resolveDir: process.cwd(),
        contents: 'export * from "./ui/universes/registry.ts"; export const minimumInterval = () => 40;'
      }));
    }
  }]
});
process.stdout.write(result.outputFiles[0].contents);
"""


def block_times(data):
    """Read the VP8 SimpleBlock times from this single-track WebM only."""
    def integer(pos, identifier=False):
        width = 9 - data[pos].bit_length()
        assert 1 <= width <= 8
        value = int.from_bytes(data[pos:pos + width], "big")
        return (value if identifier else value & ((1 << (7 * width)) - 1)), pos + width

    def fields(pos, end):
        while pos < end:
            tag, pos = integer(pos, True)
            size, pos = integer(pos)
            limit = min(pos + size, end)
            yield tag, pos, limit
            pos = limit

    scale = 1_000_000
    for tag, pos, end in fields(0, len(data)):
        if tag != 0x18538067:
            continue
        for section, start, stop in fields(pos, end):
            if section == 0x1549A966:
                for key, i, j in fields(start, stop):
                    if key == 0x2AD7B1:
                        scale = int.from_bytes(data[i:j], "big")
            if section != 0x1F43B675:
                continue
            cluster = None
            for key, i, j in fields(start, stop):
                if key == 0xE7:
                    cluster = int.from_bytes(data[i:j], "big")
                if key == 0xA3:
                    track, i = integer(i)
                    assert track == 1 and not data[i + 2] & 6 and cluster is not None
                    offset = int.from_bytes(data[i:i + 2], "big", signed=True)
                    yield (cluster + offset) * scale


def motion_study(browser, out, fixture):
    assert os.getenv("GITHUB_ACTIONS") == "true" and os.getenv("RUNNER_OS") == "Linux"
    start = time.monotonic()
    bundle = subprocess.check_output(
        ["node", "--input-type=module", "-e", BUILD], timeout=10,
    )
    origin = "https://study.invalid"
    issues = []

    def serve(route):
        url = route.request.url
        if url == origin + "/":
            return route.fulfill(content_type="text/html", body=(
                '<meta charset="utf-8"><style>body{margin:0}canvas{display:block;'
                'width:768px;height:480px}</style><div class="emberwild"><canvas></canvas></div>'
                '<script src="/study.js"></script>'
            ))
        if url == origin + "/study.js":
            return route.fulfill(content_type="text/javascript", body=bundle)
        if url == origin + "/grove-color.js":
            return route.fulfill(content_type="text/javascript", path="dist/native/grove-color.js")
        if url != origin + "/favicon.ico":
            issues.append("Unexpected study request")
        route.abort()

    frames, hashes = bytearray(), set()
    ctx = browser.new_context(offline=True, service_workers="block",
                              viewport={"width": 768, "height": 480})
    try:
        ctx.route("**/*", serve)
        page = ctx.new_page()
        page.on("pageerror", lambda exc: issues.append(str(exc)))
        page.add_init_script(fixture)
        page.goto(origin + "/", timeout=10000)
        assert not issues, issues
        for i in range(150):
            assert time.monotonic() - start < 120, "Offline study deadline"
            frame = base64.b64decode(page.evaluate("i => window.studyFrame(i)", i), validate=True)
            assert frame.startswith(b"\xff\xd8") and len(frame) < 384 * 1024
            assert not issues, issues
            hashes.add(hashlib.sha256(frame).digest())
            frames.extend(frame)
    finally:
        ctx.close()
    assert len(hashes) == 150, "Repeated source frame"

    # Use the same bundled encoder as the main film, with one supplied
    # JPEG per step. No wall-clock padding or interpolation.
    tools = list((Path.home() / ".cache/ms-playwright").glob("ffmpeg-*/ffmpeg-linux"))
    assert len(tools) == 1, "Expected one Playwright encoder"
    with tempfile.TemporaryDirectory() as temp:
        path = Path(temp) / "study.webm"
        subprocess.run([
            str(tools[0]), "-loglevel", "error", "-f", "image2pipe",
            "-c:v", "mjpeg", "-r", "25", "-i", "pipe:0", "-an",
            "-c:v", "vp8", "-threads", "2", "-deadline", "realtime", "-speed", "4",
            "-b:v", "5M", "-crf", "8", "-qmin", "0", "-qmax", "42", str(path),
        ], input=frames, check=True, timeout=20)
        assert 0 < path.stat().st_size < 8 * 1024**2
        clip = path.read_bytes()
    assert list(block_times(clip)) == [i * 40_000_000 for i in range(150)]
    with (out / "synthetic-motion-study.webm").open("xb") as stream:
        stream.write(clip)
    print("WOODLAND_MOTION", json.dumps(dict(
        mode="offline synthetic frames, no performance inference", unique=len(hashes),
        interval_ms=40, duration_ms=6000, elapsed_s=round(time.monotonic() - start, 2),
        size=len(clip), sha256=hashlib.sha256(clip).hexdigest(),
    )), flush=True)
