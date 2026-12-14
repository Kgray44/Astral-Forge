"""Separate presentation measurement, with an isolated headless browser tree."""

from render import (
    reserve,
    available,
    sp,
    out,
    here,
    flags,
    sync_playwright,
    time,
    psutil,
)
from check import ready, until, shots
import numpy as np
import threading
import sys
import json


def monitor(done, samples):
    current = psutil.Process()
    known = {}
    while not done.is_set():
        total = mem = 0
        for child in current.children(recursive=True):
            try:
                if "chrome" not in child.name().lower():
                    continue
                proc = known.setdefault(child.pid, child)
                total += proc.cpu_percent(None)
                mem += proc.memory_info().rss
            except psutil.Error:
                pass
        gpu = sp.check_output(
            [
                "nvidia-smi",
                "--query-gpu=utilization.gpu,memory.used",
                "--format=csv,noheader,nounits",
            ],
            text=True,
            creationflags=sp.CREATE_NO_WINDOW,
        )
        samples.append(
            [
                round(total / psutil.cpu_count(), 2),
                round(mem / 1048576),
                *map(int, gpu.strip().splitlines()[0].split(",")),
            ]
        )
        done.wait(0.6)


def run(page, iteration):
    samples = []
    done = threading.Event()
    worker = threading.Thread(target=monitor, args=(done, samples), daemon=True)
    worker.start()
    if not iteration:
        page.goto((here / "dist/index.html").as_uri())
    else:
        page.get_by_role("button", name="Replay First Ignition").click()
    until(page, "window.presentation?.count>4")
    ready(page)
    done.set()
    worker.join(5)
    stats = page.evaluate("JSON.parse(JSON.stringify(presentation))")
    assert stats["renderer"]["residual"] == {"geometries": 0, "textures": 0}
    stamps = stats.pop("stamps")
    delta = np.diff(stamps[2:])
    rows = np.array(samples[1:])
    record = {
        "startup": round(stats["firstSubmit"] - stats["requested"], 2),
        "setup": round(stats["renderer"]["setup"], 1),
        "sky": round(stats["renderer"]["sky"], 2),
        "context": round(stats["renderer"]["context"], 2),
        "load": round(
            page.evaluate('performance.getEntriesByType("navigation")[0].loadEventEnd'),
            2,
        ),
        "submit": round(stats["renderer"]["compileSubmit"], 1),
        "frames": len(stamps),
        "fps": round(1000 / delta.mean(), 2),
        "times": np.round(np.percentile(delta, [50, 95, 99, 100]), 2).tolist(),
        "above22": int(sum(delta > 22)),
        "limit": stats.get("limit", 1920),
        "mean": np.round(rows.mean(axis=0), 2).tolist(),
        "peak": rows.max(axis=0).tolist(),
        "samples": len(rows),
    }
    print(record, flush=True)
    return record


def controls(page):
    page.get_by_role("button", name="Replay First Ignition").click()
    until(page, "presentation.count>2")
    page.get_by_label("Enable sound").click()
    until(page, "window.tracks.some(t=>!t.paused&&t.currentTime>0.08)")
    cover = page.context.new_page()
    cover.bring_to_front()
    page.wait_for_timeout(1100)
    page.bring_to_front()
    cover.close()
    page.wait_for_timeout(180)
    events = page.evaluate("window.visibilityLog")
    print("Native tab visibility events", events, flush=True)
    if not events:
        print("Headless tab did not hide. Testing a simulated visibility event.")
        page.evaluate("""() => {
          Object.defineProperty(document, 'hidden', {configurable: true, value: true})
          document.dispatchEvent(new Event('visibilitychange'))
        }""")
        stamp = page.evaluate("presentation.count")
        page.wait_for_timeout(700)
        assert page.evaluate("presentation.count") == stamp
        assert page.evaluate("tracks.every(t=>t.paused)")
        page.evaluate("""() => {
          delete document.hidden
          document.dispatchEvent(new Event('visibilitychange'))
        }""")
        page.wait_for_timeout(300)
        assert page.evaluate("presentation.count") > stamp
    print("Audio", page.evaluate("tracks.map(t=>[t.paused,t.currentTime,t.volume])"))
    page.get_by_label("Mute").click()
    page.wait_for_timeout(350)
    assert page.evaluate("tracks.every(t=>t.paused)")
    page.keyboard.press("Escape")
    ready(page)
    btn = page.get_by_role("button", name="CPU Available")
    latency = []
    for i in range(6):
        t = time.perf_counter()
        btn.click()
        page.locator("article").wait_for(state="visible" if i % 2 == 0 else "hidden")
        latency.append(round(1000 * (time.perf_counter() - t)))
    print("Click through DOM (ms)", latency)
    page.wait_for_timeout(5100)
    assert page.locator(".galaxy canvas,.movie").count() == 0
    print(
        "settled",
        page.evaluate('document.querySelectorAll("canvas").length'),
        flush=True,
    )


if __name__ == "__main__":
    available()
    reserve()
    with sync_playwright() as p:
        b = p.chromium.launch(
            channel="chromium",
            headless=True,
            ignore_default_args=[
                "--disable-backgrounding-occluded-windows",
                "--disable-background-timer-throttling",
                "--disable-renderer-backgrounding",
            ],
            args=flags + ["--mute-audio"],
        )
        page = b.new_context(viewport={"width": 1920, "height": 1080}).new_page()
        page.on("pageerror", lambda err: print(err))
        page.add_init_script("""window.instrumentPresentation=s=>{s.stamps=[];s.sample=t=>s.stamps.push(t)};
        window.visibilityLog=[];document.addEventListener('visibilitychange',()=>visibilityLog.push([document.visibilityState,performance.now(),window.presentation?.count]))
        window.tracks=[];const Original=Audio;window.Audio=function(src){const t=new Original(src);tracks.push(t);return t}""")
        if "--controls" in sys.argv:
            page.goto((here / "dist/index.html").as_uri())
            until(page, "presentation.count>2")
            page.keyboard.press("Escape")
            ready(page)
            controls(page)
        else:
            print("Chromium", b.version)
            print(
                "GPU starting sample",
                sp.check_output(
                    [
                        "nvidia-smi",
                        "--query-gpu=utilization.gpu,memory.used",
                        "--format=csv,noheader,nounits",
                    ],
                    text=True,
                ),
            )
            runs = [run(page, i) for i in range(3)]
            (out / "pacing.json").write_text(json.dumps(runs, indent=2))
            page.wait_for_timeout(1250)
            shots(page, "Core")
            page.wait_for_timeout(4100)
            shots(page, "Settled")
        b.close()
