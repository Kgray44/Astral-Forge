"""Offline design review of the built UI. Recorded values and simulated IPC only."""

from pathlib import Path
import argparse
import json
import shutil
import subprocess
import sys
import tempfile
import time

from lab import MiB, evt, psutil

from native_check import (
    button, competing, dashboard, enrolled_collector, out, qualification_lease,
    ready, reserve_receipt, stop, sync_playwright,
)
from observe import launch


def check_host():
    if stop.exists():
        raise InterruptedError("manual stop")
    if any(
        shutil.disk_usage(v + ":/").free <= 30 * 1024 * MiB + 128 * MiB for v in "CD"
    ):
        raise InterruptedError("reserve")
    path = "*[System[(Provider[@Name='Microsoft-Windows-WHEA-Logger'] or (Provider[@Name='Display'] and EventID=4101)) and TimeCreated[timediff(@SystemTime)<=60000]]]"
    if evt.EvtNext(evt.EvtQuery("System", evt.EvtQueryChannelPath, path), 1, 0):
        raise InterruptedError("hardware event")


class DesignMonitor:
    """Offline, CPU-capped replay only. Never creates a live telemetry engine."""

    def __init__(self):
        self.power = None

    def verify(self):
        check_host()
        if competing():
            raise InterruptedError("overlapping work")
        battery = psutil.sensors_battery()
        if battery is None or battery.power_plugged is None:
            raise InterruptedError("power unavailable")
        if self.power is not None and self.power != battery.power_plugged:
            raise InterruptedError("power transition")
        self.power = battery.power_plugged
        if not self.power and not 30 < battery.percent <= 100:
            raise InterruptedError("low battery")
        if psutil.virtual_memory().available < 6144 * 1024**2:
            raise InterruptedError("memory pressure")

    def own(self, child):
        self.verify()


def recording(source):
    source = source.resolve(strict=True)
    if not source.is_relative_to(Path("captures").resolve()) or not source.is_file():
        raise ValueError("Expected a private recording under captures")
    with source.open("rb") as stream:
        data = stream.read((2 << 20) + 1)
    if len(data) > 2 << 20:
        raise ValueError("Recording exceeds 2 MiB")
    rows = [json.loads(line) for line in data.splitlines()]
    if not 1 <= len(rows) <= 32 or any(
        not isinstance(b, dict) or b.get("version") != 1 or not isinstance(b.get("metrics"), dict)
        for b in rows
    ):
        raise ValueError("Expected 1 to 32 version 1 snapshots")
    if not any("free" in row["metrics"] for row in rows):
        raise ValueError("Expected a Phase 1 memory recording")
    return rows


def exercise(args, prefix, monitor):
    # Keep the parent and its watchdog outside the kill-on-close job.
    command = [
        sys.executable,
        "-B",
        "-c",
        "import sys; from pathlib import Path; sys.path.insert(0, 'probe'); "
        "from native_display import review; "
        "review(Path(sys.argv[1]), sys.argv[2] == '1', Path(sys.argv[3]))",
        str(args.recording),
        str(int(args.film)),
        str(prefix),
    ]
    deadline = time.monotonic() + 155
    with enrolled_collector(command, monitor, walkthrough=True, stderr=None) as child:
        while time.monotonic() < deadline:
            monitor.verify()
            try:
                result = child.wait(timeout=0.7)
            except (subprocess.TimeoutExpired, psutil.TimeoutExpired):
                continue
            if result != 0:
                raise InterruptedError("Design replay did not finish")
            return
        raise InterruptedError("Design replay timed out")


def review(source, film, prefix):
    rows = recording(source)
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
          const openings = new WeakSet();
          window.contextCount = 0;
          const context = HTMLCanvasElement.prototype.getContext;
          HTMLCanvasElement.prototype.getContext = function(type, ...args) {
            const result = context.call(this, type, ...args);
            if(result && type.includes("webgl") && !openings.has(this)){
              openings.add(this);
              window.contextCount++;
            }
            return result;
          };
          const batches="""
            + json.dumps(rows, allow_nan=False)
            + """;
          const last=batches.at(-1);
          Date.now=()=>last.utc;
          let i=0;
          window.__TAURI_INTERNALS__={invoke:async (cmd,request)=>{
            if(cmd==="snapshot")return {latest:batches[Math.min(i++,batches.length-1)],age:0,paused:false,days:1,mib:16,faults:0,
              storage:"Recorded data · simulated IPC",saved:batches.length,dropped:0};
            if(cmd==="history")return {points:batches.filter(b=>b.utc>=request.start&&b.utc<=request.end).map(b=>({...b,metric:b.metrics[request.id]})),damaged:0,truncated:false};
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

        def sky_state():
            return page.evaluate("""()=>{
                const camera = document.querySelector(".camera");
                return ["::before", "::after"].map(layer => {
                    const s = getComputedStyle(camera, layer);
                    return [s.animationName, s.transform];
                });
            }""")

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
            if name.startswith("core-") or name == "flat":
                assert all(layer[0] == "none" for layer in sky_state()), name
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
        # Check real resource decode and compositor transforms separately
        # from geometry. Instant bypasses the opening but still supports motion.
        before = sky_state()
        capture("core")
        if film:
            page.wait_for_timeout(2600)
        page.evaluate("""async()=>{
          await Promise.all(["ion","veil","stars"].map(name=>{
            const image = new Image();
            image.src = name + ".png";
            return image.decode();
          }));
          await document.querySelector(".skyPlate").decode();
        }""")
        if page.locator('.native[data-render="spatial"]').count():
            after = sky_state()
            assert after[0][0] == "cloudDrift" and before[0][1] != after[0][1]
            if not page.locator(".native.compact").count():
                assert after[1][0] == "cloudEddy" and before[1][1] != after[1][1]
        if film:
            page.wait_for_selector(".arrival.arriving", state="detached", timeout=5000)
            if page.evaluate("window.contextCount") > 1:
                raise RuntimeError("Unexpected additional WebGL canvas")
            assert not page.locator(".arrival.arriving").count()
            print("WebGL canvases", page.evaluate("window.contextCount"), flush=True)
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
        # Use the current Explorer and the same scoped count-aware selector
        # as the live controller. This path exercises legacy snapshots only.
        page.get_by_label("Search metrics").fill("GlobalMemoryStatusEx")
        page.get_by_role("button", name="Pin Available", exact=True).click()
        capture("signals")
        dashboard(page).click()
        page.locator(".comparison").get_by_role("button", name="History", exact=True).click()
        page.wait_for_function(
            r"""() => Array.from(document.querySelectorAll(".comparison .lane"))
              .some(l => l.querySelector("strong")?.textContent === "Available" &&
                /\b[1-9][0-9]* samples/.test(l.textContent))"""
        )
        capture("dashboard")
        button(page, "Catalog").click()
        page.get_by_label("Search metrics").fill("GlobalMemoryStatusEx")
        page.get_by_role("button", name="History for Available", exact=True).click()
        page.get_by_label("Time range").select_option("30000")
        page.get_by_label("Inspect recorded sample").press("ArrowLeft")
        capture("history")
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
    if errors:
        raise RuntimeError("Offline UI checks failed", errors)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("recording", type=Path)
    parser.add_argument("--film", action="store_true")
    args = parser.parse_args()
    recording(args.recording)
    # The outer exclusive lease covers allocation through job cleanup.
    # A recording never needs the hardware lease or a live watchdog.
    with qualification_lease():
        reserve_receipt()
        ready()
        monitor = DesignMonitor()
        monitor.verify()
        prefix = Path(tempfile.mkdtemp(prefix="design-", dir=out))
        print(prefix, flush=True)
        exercise(args, prefix, monitor)
        monitor.verify()
    (prefix / "complete.txt").write_text("design", encoding="ascii")


if __name__ == "__main__":
    main()
