"""Compare a sleeping harness, collector and isolated UI process tree."""

import json
import statistics
import time
from sensors import Sentinel, psutil, MiB
from observe import launch, connect, feed, sync_playwright
from pathlib import Path

root = psutil.Process()
seconds = 6


def usage():
    cpu = mem = 0
    for proc in [root, *root.children(recursive=True)]:
        try:
            t = proc.cpu_times()
            cpu += t.user + t.system
            mem += proc.memory_info().rss
        except psutil.NoSuchProcess:
            continue
    return cpu, mem / MiB


def measure(mode, s=None, page=None):
    if page and mode != "background":
        page.evaluate("""()=>{
           window.intervals=[]
           let last=performance.now()
           function step(t){
               intervals.push(t-last);last=t
               if(intervals.length<2000&&performance.now()-start<6100)requestAnimationFrame(step)
           }
           const start=last
           if(!document.hidden)requestAnimationFrame(step)
        }""")
    cpu, _ = usage()
    start = time.perf_counter()
    samples = []
    for _ in range(seconds):
        t = time.perf_counter()
        if s:
            d = s.sample()
            samples.append(d)
            if page:
                page.evaluate("d=>ingest(d)", d)
        time.sleep(max(0, 1 - time.perf_counter() + t))
    after, rss = usage()
    wall = time.perf_counter() - start
    row = dict(
        mode=mode,
        cpu=round((after - cpu) * 100 / psutil.cpu_count() / wall, 3),
        rss=round(rss, 1),
    )
    if s:
        for key in ("busy", "power", "temp", "zone", "apuW"):
            values = [d[key] for d in samples if d.get(key) is not None]
            if values:
                row[key] = round(statistics.mean(values), 2)
    if page:
        intervals = page.evaluate("intervals.slice(1)") if mode != "background" else []
        row.update(
            hidden=page.evaluate("document.hidden"),
            focused=page.evaluate("document.hasFocus()"),
            canvases=page.locator("canvas").count(),
        )
        if intervals:
            row.update(
                rafHz=round(1000 / statistics.mean(intervals), 1),
                p95ms=round(sorted(intervals)[int(0.95 * len(intervals))], 2),
            )
    print(row, flush=True)
    return row


if __name__ == "__main__":
    from machine_lease import qualification_lease

    Path("captures").mkdir(exist_ok=True)
    with qualification_lease(), open(f"captures/cost-{time.time_ns()}.jsonl", "x") as f:

        def save(*args):
            print(json.dumps(measure(*args)), file=f, flush=True)

        sensor = Sentinel()
        for i in range(3):
            save("sleep")
            save("collector", sensor)
        with sync_playwright() as play:
            b = launch(play)
            ctx = b.new_context(offline=True, viewport={"width": 1440, "height": 900})
            blank = ctx.new_page()
            page = ctx.new_page()
            connect(page)
            feed(page, sensor, 4)
            for i in range(3):
                for mode in (
                    ["spatial", "flat", "background"]
                    if i % 2 == 0
                    else ["background", "flat", "spatial"]
                ):
                    page.bring_to_front()
                    page.get_by_role(
                        "button",
                        name="Flat" if mode == "flat" else "Spatial",
                        exact=True,
                    ).click(timeout=3000)
                    if mode == "background":
                        blank.bring_to_front()
                    feed(page, sensor, 2)
                    save(mode, sensor, page)
            ctx.close()
            b.close()
