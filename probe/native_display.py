"""Offline design review of the built UI. Recorded values and simulated IPC only."""

from pathlib import Path
import argparse
import json
import time

from native_check import ready, button, sync_playwright, walkthrough_job, stop
from observe import launch
import win32api
import win32job


def review(source, film):
    ready()
    assert source.resolve().is_relative_to(Path("captures").resolve())
    assert source.stat().st_size <= 2 << 20
    rows = [json.loads(line) for line in source.read_bytes().splitlines()]
    assert 1 <= len(rows) <= 32
    assert all(b["version"] == 1 for b in rows)
    prefix = Path("captures") / ("design-" + str(time.time_ns()))
    prefix.mkdir()
    print(prefix, flush=True)
    job = walkthrough_job()
    win32job.AssignProcessToJobObject(job, win32api.GetCurrentProcess())
    with sync_playwright() as pw:
        browser = launch(pw)
        size = dict(width=1440, height=900)
        ctx = browser.new_context(
            viewport=size,
            offline=True,
            **(dict(record_video_dir=prefix, record_video_size=size) if film else {}),
        )
        page = ctx.new_page()
        page.set_default_timeout(30000)
        errors = []
        page.on("pageerror", lambda e: errors.append(str(e)))
        page.add_init_script(
            """(()=>{
          localStorage.setItem("ignition.preference", """
            + json.dumps("First Ignition" if film else "Instant")
            + """);
          const batches="""
            + json.dumps(rows)
            + """;
          const last=batches.at(-1);
          Date.now=()=>last.utc;
          let i=0;
          window.__TAURI_INTERNALS__={invoke:async (cmd,request)=>{
            if(cmd==="snapshot")return {latest:batches[Math.min(++i,batches.length-1)],age:0,paused:false,days:1,mib:16,faults:0,
              storage:"Recorded data · simulated IPC",saved:batches.length,dropped:0};
            if(cmd==="history")return {points:batches.map(b=>({...b,metric:b.metrics[request.id]})),damaged:0,truncated:false};
            throw Error("Unexpected command");
          }};
          document.addEventListener("DOMContentLoaded",()=>{
            const ribbon=document.createElement("div");
            ribbon.textContent="RECORDING  /  SIMULATED IPC";
            ribbon.style="position:fixed;top:0;left:0;z-index:99;background:#ffcc83;color:#081624;font:11px monospace;padding:2px 7px;pointer-events:none";
            document.body.append(ribbon);
          });
        })()"""
        )
        page.goto(Path("dist/native/index.html").resolve().as_uri())

        def capture(name):
            if stop.exists():
                raise InterruptedError("manual stop")
            page.wait_for_timeout(820)
            page.screenshot(
                path=prefix / (name + ".png"), full_page=name != "core-1100"
            )
            issues = page.evaluate("""()=>{
              const nodes=Array.from(document.querySelectorAll(".node"),e=>e.getBoundingClientRect());
              const crossed=nodes.some((a,i)=>nodes.slice(i+1).some(b=>a.left<b.right && b.left<a.right && a.top<b.bottom && b.top<a.bottom));
              const overflow=Array.from(document.querySelectorAll("aside,nav,header,.strip,.signals,.node,.signal,.subsystems,article")).filter(e=>e.scrollWidth>e.clientWidth+2).map(e=>e.className||e.tagName);
              return {crossed,overflow,scroll:document.documentElement.scrollWidth-innerWidth}
            }""")
            print(name, issues, flush=True)
            if issues["crossed"] or issues["scroll"] > 1 or issues["overflow"]:
                errors.append(name)

        if film:
            page.wait_for_selector(".ignition")
            capture("opening")
            page.wait_for_selector(".native", timeout=60000)
            print(
                "Renderer release",
                page.locator(".native").evaluate(
                    "el=>[el.dataset.release,el.dataset.textures]"
                ),
                flush=True,
            )
        page.wait_for_selector(".status .on")
        if film:
            page.wait_for_selector(".approachVeil", state="detached")
        capture("core")
        if film:
            page.wait_for_timeout(1700)
        button(page, "Hardware Atlas").press("Enter")
        for key in ["CPU", "Storage", "GPU"]:
            button(page, key).click()
            capture(key)
            if film:
                page.wait_for_timeout(850)
            if key == "Storage":
                for disk in page.locator(".drives button").all()[1:3]:
                    disk.click()
                    page.wait_for_timeout(700)
        button(page, "Signals").click()
        page.get_by_label("Search metrics").fill("NVML")
        capture("signals")
        page.locator(".signal").filter(has_text="GPU utilization").first.click()
        capture("history")
        if film:
            page.get_by_label("Inspect recorded sample").press("ArrowLeft")
            page.wait_for_timeout(1000)
        button(page, "System Core").click()
        page.emulate_media(reduced_motion="reduce")
        cdp = ctx.new_cdp_session(page)
        for w, h, scale in [(1100, 760, 2), (640, 600, 1)]:
            page.set_viewport_size(dict(width=w, height=h))
            cdp.send(
                "Emulation.setDeviceMetricsOverride",
                dict(width=w, height=h, deviceScaleFactor=scale, mobile=False),
            )
            assert page.evaluate("[innerWidth,devicePixelRatio]") == [w, scale]
            capture(f"core-{w}")
        button(page, "Flat").click()
        capture("flat")
        page.locator("summary").click()
        capture("diagnostics")
        ctx.close()
        browser.close()
        if film:
            print("Recording", page.video.path(), flush=True)
    assert not errors, errors


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("recording", type=Path)
    parser.add_argument("--film", action="store_true")
    args = parser.parse_args()
    review(args.recording, args.film)
