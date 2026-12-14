"""Render the authored vectors in Chromium, including native-size optical masters."""

from pathlib import Path
from playwright.sync_api import sync_playwright
import base64
import struct
import re

root = Path(__file__).resolve().parents[1]
icons = root / "icons"
icons.mkdir(exist_ok=True)
with sync_playwright() as p:
    browser = p.chromium.launch()
    page = browser.new_page()

    def png(svg, w, h):
        data = page.evaluate(
            """async ([svg,w,h])=>{
          const img=new Image()
          img.src='data:image/svg+xml;charset=utf-8,'+encodeURIComponent(svg)
          await img.decode()
          const c=document.createElement('canvas')
          c.width=w;c.height=h
          c.getContext('2d').drawImage(img,0,0,w,h)
          return c.toDataURL().split(',')[1]
        }""",
            [svg, w, h],
        )
        return base64.b64decode(data)

    for folder in ["emblem", "wordmark"]:
        for path in (root / folder).glob("*.svg"):
            svg = path.read_text(encoding="utf8")
            w, h = map(int, re.search(r'viewBox="[^"]*? (\d+) (\d+)"', svg).groups())
            path.with_suffix(".png").write_bytes(png(svg, 1536, round(h * 1536 / w)))
    frames = []
    for size in [16, 24, 32, 48, 64, 128, 256, 512, 1024]:
        name = "micro" if size <= 32 else "icon"
        svg = (
            (root / "emblem" / (name + ".svg"))
            .read_text()
            .replace(
                "<defs>",
                '<rect x="-500" y="-450" width="1000" height="1000" rx="200" fill="#071522"/><defs>',
            )
        )
        (icons / (name + ".svg")).write_text(svg, newline="
")
        img = png(svg, size, size)
        (icons / f"{size}.png").write_bytes(img)
        if size <= 256:
            frames.append((size, img))
    offset = 6 + 16 * len(frames)
    header = struct.pack("<HHH", 0, 1, len(frames))
    for size, data in frames:
        header += struct.pack(
            "<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), offset
        )
        offset += len(data)
    (icons / "starforge.ico").write_bytes(header + b"".join(data for _, data in frames))
    browser.close()
