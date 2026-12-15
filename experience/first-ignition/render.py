"""Offline, deterministic frames. Never run a render alongside the First Light probe."""

import os
import base64
import time
import subprocess as sp
import sys
from pathlib import Path
import psutil
from playwright.sync_api import sync_playwright

here = Path(__file__).resolve().parent
out = Path(os.environ["OUT"])
ff = os.environ["FFMPEG"]
flags = ["--enable-gpu", "--use-angle=d3d11", "--force_high_performance_gpu"]


def available():
    for proc in psutil.process_iter(["name", "cmdline"]):
        if (proc.info["name"] or "").lower().startswith("python") and any(
            Path(s).name in ["lab.py", "cost.py", "observe.py"]
            for s in (proc.info["cmdline"] or [])
        ):
            raise RuntimeError("Measurement window in use")


def reserve():
    guard = Path(os.environ["LOCALAPPDATA"]) / "AeroStorageWatch/ReserveGuard.ps1"
    if guard.exists():
        sp.run(
            [
                "powershell.exe",
                "-NoProfile",
                "-File",
                str(guard),
                "-EstimatedCBytes",
                "805306368",
                "-EstimatedDBytes",
                "3221225472",
            ],
            check=True,
        )


def launch(p, w, h, master=False):
    b = p.chromium.launch(channel="chromium", headless=True, args=flags)
    page = b.new_page(viewport={"width": w, "height": h})
    page.on("pageerror", lambda msg: print("ERROR", msg))
    page.on(
        "console",
        lambda msg: print(msg.type, msg.text[:1600]) if msg.type == "error" else None,
    )
    page.goto((here / "dist/capture.html").as_uri())
    print(b.version, page.evaluate(f"start({w},{h},{int(master)})"), flush=True)
    return b, page


def save(page, t, path, cut=False):
    path.write_bytes(
        base64.b64decode(page.evaluate(f'snap({t},"png",{str(cut).lower()})'))
    )


if __name__ == "__main__":
    available()
    reserve()
    mode = sys.argv[1]
    with sync_playwright() as p:
        if mode == "bake":
            b, page = launch(p, 1536, 864, True)
            (here / "gas.png").write_bytes(
                base64.b64decode(page.evaluate("app.bake()"))
            )
            b.close()
        elif mode == "study":
            b, page = launch(p, 960, 540, True)
            for i, t in enumerate(
                [
                    0.7,
                    1.94,
                    2.85,
                    3.96,
                    5.46,
                    6.42,
                    7.36,
                    8.4,
                    8.93,
                    9.53,
                    11.67,
                    13.65,
                    14.3,
                ]
            ):
                save(page, t, out / f"s{i}.png")
            b.close()

        elif mode in ["rush", "master"]:
            # Lossless RGBA shuttle. Loopback only, per-job URL, exact sizes and sequence.
            from http.server import ThreadingHTTPServer, BaseHTTPRequestHandler
            from threading import Thread
            from secrets import token_urlsafe

            key = "/" + token_urlsafe(32) + "/"
            full = mode == "master"
            w, h, fps = (3840, 2160, 60) if full else (960, 540, 30)
            frames = round(12.4 * fps)
            color = [
                "-colorspace",
                "bt709",
                "-color_primaries",
                "bt709",
                "-color_trc",
                "bt709",
            ]
            output = out / ("Ignition-UHD-Silent.mp4" if full else "rush.mp4")
            cmd = [
                ff,
                "-y",
                "-v",
                "error",
                "-f",
                "image2pipe",
                "-vcodec",
                "png",
                "-framerate",
                str(fps),
                "-i",
                "pipe:0",
                "-vf",
                "scale=out_color_matrix=bt709:out_range=tv",
                "-c:v",
                "hevc_nvenc" if full else "h264_nvenc",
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
                "170M",
                "-bufsize",
                "200M",
                "-pix_fmt",
                "p010le" if full else "yuv420p",
                *color,
                "-movflags",
                "+faststart",
            ]
            if full:
                cmd += ["-tag:v", "hvc1"]
            enc = sp.Popen([*cmd, str(output)], stdin=sp.PIPE)

            class Sink(BaseHTTPRequestHandler):
                protocol_version = "HTTP/1.1"

                def log_message(self, *args):
                    pass

                def do_GET(self):
                    if self.path not in (key + "capture.html", key + "capture.js"):
                        return self.send_error(404)
                    data = (here / "dist" / self.path.split("/")[-1]).read_bytes()
                    if self.path.endswith(".html"):
                        data = data.replace(
                            b"default-src", b"connect-src 'self'; default-src"
                        )
                    self.send_response(200)
                    self.send_header("Content-Length", str(len(data)))
                    self.send_header(
                        "Content-Type",
                        "text/html"
                        if self.path.endswith(".html")
                        else "text/javascript",
                    )
                    self.end_headers()
                    self.wfile.write(data)

                def do_POST(self):
                    expected = int(self.headers.get("Content-Length", "0"))
                    if (
                        self.path != key + str(self.server.index)
                        or not 0 < expected <= w * h * 5
                        or self.headers.get("Origin") != origin
                    ):
                        return self.send_error(403)
                    raw = self.rfile.read(expected)
                    if len(raw) != expected:
                        return self.send_error(400)
                    enc.stdin.write(raw)
                    self.server.index += 1
                    self.send_response(200)
                    self.send_header("Content-Length", "0")
                    self.end_headers()

            server = ThreadingHTTPServer(("127.0.0.1", 0), Sink)
            origin = "http://127.0.0.1:" + str(server.server_port)
            server.index = 0
            Thread(target=server.serve_forever, daemon=True).start()
            b = p.chromium.launch(channel="chromium", headless=True, args=flags)
            try:
                page = b.new_page(viewport={"width": w, "height": h})
                page.on("requestfailed", lambda r: print(r.failure, flush=True))
                page.goto(origin + key + "capture.html")
                print(page.evaluate(f"start({w},{h},true)"), flush=True)
                session = page.context.new_cdp_session(page)
                start = last = time.monotonic()
                for first in range(0, frames, 12):
                    available()
                    if time.monotonic() - last > 145:
                        reserve()
                        last = time.monotonic()
                    page.evaluate(
                        """async ([first,end,fps])=>{
                      const g=document.querySelector('canvas').getContext('webgl2')
                      const w=g.drawingBufferWidth,h=g.drawingBufferHeight
                      const canvas=document.querySelector("canvas")
                      for(let i=first;i<end;i++){
                        app.render(i/fps)
                        const raw=await new Promise(resolve=>canvas.toBlob(resolve,"image/png"))
                        if(g.getError()!==g.NO_ERROR)throw Error('GPU readback failed')
                        const res=await fetch(String(i),{method:"POST",body:await raw.arrayBuffer()}); await res.text()
                        if(!res.ok)throw Error('Pipe failure')
                      }
                    }""",
                        [first, min(first + 12, frames), fps],
                    )
                    session.send("HeapProfiler.collectGarbage")
                    print(server.index, round(time.monotonic() - start, 2), flush=True)
                assert server.index == frames
            finally:
                b.close()
                server.shutdown()
                server.server_close()
                enc.stdin.close()
                if enc.wait(timeout=60):
                    raise RuntimeError("Encoder failed")
        elif mode == "stills":
            b, page = launch(p, 3840, 2160, True)
            for name, t in zip(
                [
                    "Observe",
                    "Understand",
                    "Refine",
                    "Transcend",
                    "Starforge",
                    "Approach",
                ],
                [1.83, 4.21, 7.28, 9.24, 11.59, 14.3],
            ):
                save(page, t, out / (name + ".png"))
            (out / "Starforge.obj").write_text(
                page.evaluate("app.render(11.59); model()")
            )
            b.close()
            b, page = launch(p, 2048, 2048, True)
            save(page, 11.59, out / "Cinematic.png", True)
            b.close()
        else:
            raise ValueError(mode)
