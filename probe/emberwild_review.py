"""Production shell under a labelled synthetic transport on hosted workers.
On Windows, wrap recorded replays in the project's bounded design controller.
"""

import argparse
import base64
import json
import os
import re
from pathlib import Path
import subprocess
import sys
import time

from playwright.sync_api import sync_playwright
from explorer_check import transport

fixture = (
    transport
    + """
window.ewPublicFixture = true;
{
  const key = 'astral.universes.v1';
  try {
    window.ewAtBoot = {raw: localStorage.getItem(key)};
  } catch (e) {
    window.ewAtBoot = {error: e.name};
  }
  if (window.name === 'fail-one-preference-read') {
    window.name = '';
    const read = Storage.prototype.getItem;
    Storage.prototype.getItem = function (id) {
      if (id === key && this === localStorage) {
        Storage.prototype.getItem = read;
        window.ewReadBlocked = true;
        throw new DOMException('Synthetic preference read failure', 'SecurityError');
      }
      return read.call(this, id);
    };
  }
}
const original=window.__TAURI_INTERNALS__.invoke;
window.__TAURI_INTERNALS__.invoke=async(method,args)=>{
  const r=await original(method,args);
  if(method==='snapshot'&&r.latest){
    if (window.steady) {
      r.latest.metrics.busy.value = window.steady;
      r.latest.metrics.gpu.value = 100 - window.steady;
    }
    const add=(id,name,device,unit,value)=>r.latest.metrics[id]={name,device,unit,value,quality:"Measured",source:"Synthetic"};
    add("rx","Receive","link","MiB/s",1.2);
    add("tx","Send","link","MiB/s",.05);
    add("read","Read","disk","MiB/s",3.25);
    add("write","Write","disk","MiB/s",.5);
    add("igpu","Integrated","adapter","%",22);
    add("temp","GPU temperature","gpu.test","°C",49);
    if (window.thermal) {
      // Synthetic identity pair exercises the native-bridge threshold
      // contract, including a stale source carrying its last numeric value.
      const m=r.latest.metrics;
      add("ceiling","Thermal limit","gpu.test","°C",82);
      m.ceiling.source=m.temp.source="NVIDIA NVML";
      m.temp.value=window.thermal==="recovered" ? 57 : 84;
      if(window.thermal==="stale")m.temp.quality="Stale";
    }
    add("charge","Charge","battery","%",93);
    add("npuW","NPU meter","neural","W",null);
  }
  return r;
}
"""
)
playback = """
const batches=RECORDING;
let i=0;
Date.now=()=>batches.at(-1).utc;
window.__TAURI_INTERNALS__={invoke:async (cmd,arg)=>{
  if(cmd==="snapshot" && window.minimized)return {minimized:true};
  if(cmd==="snapshot")return {latest:batches[Math.min(i++,batches.length-1)],age:0,
    paused:false,days:1,mib:16,faults:0,storage:"Recorded · simulated IPC",saved:batches.length,dropped:0};
  if(cmd==="history")return {points:batches.filter(b=>b.utc>=arg.start&&b.utc<=arg.end)
    .map(b=>({...b,metric:b.metrics[arg.id]})),damaged:0,truncated:false};
  if(cmd==="explorer_manifest")return [];
  throw Error("Unexpected command");
}};
"""


def lighting_study(browser, out):
    # Public source modules and a fixed synthetic frame. This second page
    # has no IPC shim, desktop connection, recording or outside routes.
    origin = "https://mesh.invalid"
    modules = {
        "/three.module.js": Path("node_modules/three/build/three.module.js"),
        "/three.core.js": Path("node_modules/three/build/three.core.js"),
        "/probe/emberwild_light.mjs": Path("probe/emberwild_light.mjs"),
    }
    for name in ("relics", "relics-stone", "relics-heart", "relics-etch",
                 "relics-instruments", "relics-mesh", "relic-shade", "woodlandSurface"):
        path = Path("ui/universes/emberwild") / (name + ".js")
        modules["/" + path.as_posix()] = path
    failures = []

    def serve(route):
        url = route.request.url
        if url == origin + "/":
            return route.fulfill(
                content_type="text/html",
                body='<meta charset="utf-8"><script type="importmap">'
                     '{"imports":{"three":"/three.module.js"}}</script>',
            )
        if url.startswith(origin + "/") and url[len(origin):] in modules:
            return route.fulfill(content_type="text/javascript", path=modules[url[len(origin):]])
        if not url.endswith("/favicon.ico"):
            failures.append("Unexpected route")
        route.abort()

    context = browser.new_context(offline=True, service_workers="block")
    try:
        context.route("**/*", serve)
        stage = context.new_page()
        stage.on("pageerror", lambda exc: failures.append(str(exc)))
        stage.goto(origin + "/", timeout=10000)
        study = stage.evaluate("""async () => {
            const {study} = await import("/probe/emberwild_light.mjs");
            return study();
        }""")
        assert not failures, failures
    finally:
        context.close()
    row = study["result"]
    print("WOODLAND_LIGHT", json.dumps(row, allow_nan=False), flush=True)
    assert row["casters"] == 24 and row["map"] == 1024 and row["errors"] == 0
    assert row["dark"] > 100 and row["light"] < row["dark"] * .1
    assert row["mismatch"] == 0 and row["dapple"] > 100
    assert len(row["angles"]) == 2
    for angle in row["angles"]:
        assert min(angle["hidden"], angle["visible"]) > 20
        assert angle["conflicts"] <= 2
    for name in ("cast", "control"):
        image = base64.b64decode(study[name], validate=True)
        assert image.startswith(b"\x89PNG") and len(image) < 2 * 1024**2
        with (out / ("synthetic-shadow-" + name + ".png")).open("xb") as stream:
            stream.write(image)


def review(args):
    out = args.folder
    if args.hosted:
        assert os.getenv("GITHUB_ACTIONS") == "true" and not args.recording
        ipc, badge = fixture, "SYNTHETIC  /  SIMULATED IPC"
    else:
        import pywin32_bootstrap  # noqa: F401
        from native_display import recording

        ipc = playback.replace(
            "RECORDING", json.dumps(recording(args.recording), allow_nan=False)
        )
        badge = "RECORDING  /  SIMULATED IPC"
    with sync_playwright() as pw:
        if args.hosted:
            browser = pw.chromium.launch(headless=True)
        else:
            from observe import launch

            browser = launch(pw)
        size = {"width": 1440, "height": 900}
        ctx = browser.new_context(
            viewport=size,
            offline=True,
            **(dict(record_video_dir=out, record_video_size=size) if args.film else {}),
        )
        page = ctx.new_page()
        page.set_default_timeout(30000)
        errors = []
        page.on("pageerror", lambda e: errors.append(str(e)))
        if args.hosted:
            page.on("pageerror", lambda e: print("Synthetic page error", e.stack, flush=True))
        page.on(
            "console",
            lambda m: print(m.text[:1400], flush=True) if m.type == "error" else None,
        )
        page.add_init_script(
            ipc
            + """
          // The simulated HWND can be iconic while the document stays visible.
          window.addEventListener('forge-suspend',()=>{window.minimized=true;});
          window.addEventListener('forge-restore',()=>{window.minimized=false;});
          localStorage.setItem('ignition.preference','Instant');
          window.addEventListener('DOMContentLoaded',()=>{
            const tag=document.createElement('div');tag.innerText='BADGE';
            tag.style='position:fixed;left:0;top:0;background:#f9cf86;color:#111;padding:1px 6px;z-index:100;pointer-events:none;font:10px monospace';
            document.body.append(tag);
          });
        """.replace("BADGE", badge)
        )
        def visible(selector, timeout=None):
            # In Playwright Python 1.59, Locator.wait_for delegates to
            # wait_for_selector, discarding its returned element handle.
            # A held browser handle keeps a detached canvas alive. Release
            # every visible-canvas handle at the point of observation.
            handle = page.wait_for_selector(selector, state="visible", timeout=timeout)
            assert handle is not None
            handle.dispose()

        start = time.monotonic()
        page.goto(Path("dist/native/index.html").resolve().as_uri())
        visible(".status .on")

        def capture(name, delay=260):
            page.wait_for_timeout(delay)
            print("chapter", name, round(time.monotonic() - start, 2), flush=True)
            page.screenshot(path=out / (name + ".jpg"), quality=90)
            overflow = page.evaluate("document.documentElement.scrollWidth-innerWidth")
            print(name, "overflow", overflow, flush=True)
            if overflow > 1:
                errors.append(name + " overflow")
            if not page.evaluate("""() => {
                const rect = sel => document.querySelector(sel)?.getBoundingClientRect();
                const compass = rect('.ew-compass'), rose = rect('.ew-rose');
                const sheet = rect('.emberwild :is(.signals.archive,.explorer,.ew-shop,.ew-ledger)');
                const article = document.querySelector('.emberwild article');
                const clears = (a,b) => !a || !b || !a.width || !b.width
                  || a.top >= b.bottom || a.bottom <= b.top || a.left >= b.right || a.right <= b.left;
                const inside = box => !box || (box.left >= -1 && box.top >= -1
                  && box.right <= innerWidth + 1 && box.bottom <= innerHeight + 1);
                return inside(sheet) && inside(compass) && clears(compass,rose)
                  && !(article && article.scrollWidth > article.clientWidth + 1);
            }"""):
                errors.append(name + " obstructed instruments")

        def resources():
            # The public fixture only. Do not export the native inventory,
            # provider labels, or the rest of the diagnostics drawer.
            if not args.hosted:
                return
            page.wait_for_function("""() =>
                document.querySelector('.ew-report')?.textContent.includes('draw calls')
            """)
            row = page.evaluate("""() => {
                const c = document.querySelector('.ew-canvas canvas');
                const stats = document.querySelector('.ew-report').cloneNode(true);
                // The drawer's heap reading belongs to its last toggle.
                // Query a separate current estimate at each checkpoint.
                stats.querySelector('p').remove();
                stats.querySelectorAll('br,p').forEach(e=>e.before(' | '));
                return {
                    profile: document.querySelector('.native').dataset.profile,
                    estimated_heap_bytes: performance.memory?.usedJSHeapSize ?? null,
                    renderer: c.dataset.acceleration ?? 'unclassified',
                    mode: c.dataset.lifecycle,
                    offscreen_faces: Number(stats.dataset.skippedFaces),
                    visibility_bytes: Number(stats.dataset.visibilityBytes),
                    size: [c.width, c.height],
                    diagnostics: stats.textContent
                };
            }""")
            assert row["profile"] in row["diagnostics"] and min(row["size"]) > 0
            assert "Open River" in row["diagnostics"]
            if row["renderer"] == "software":
                assert row["offscreen_faces"] > 0 and 0 < row["visibility_bytes"] < 524288
                print("Grove offscreen triangles and index bytes", row["profile"],
                      row["offscreen_faces"], row["visibility_bytes"], flush=True)
            with (out / "synthetic-resources.jsonl").open("a", encoding="utf8") as log:
                print(json.dumps(row, allow_nan=False), file=log)

        def button(name):
            return page.get_by_role("button", name=name, exact=True)

        def select(universe):
            button("Presentation universe").click()
            page.locator('[data-universe-option="' + universe + '"]').click()

        def rendered():
            visible(".ew-canvas canvas[data-frame],.ew-failure")
            enable = page.locator("[data-enable-software]")
            if args.hosted and enable.count():
                assert page.locator(".ew-index button").count()
                if not (out / "software-default.jpg").exists():
                    capture("software-default")
                enable.click()
                enable.wait_for(state="detached")
                visible(".ew-canvas canvas[data-frame],.ew-failure")
            if page.locator(".ew-failure").count():
                capture("failure")
                raise AssertionError(page.locator(".ew-failure").inner_text())

        capture("astral")
        button("Presentation universe").click()
        capture("gallery")
        page.locator('[data-universe-option="emberwild"]').click()
        rendered()
        capture("sanctuary", 860)
        assert page.locator(".ew-canvas canvas").get_attribute("data-surface") == "scans"
        # Hold a new camera angle over the mountings. Returning the pointer
        # to the exact origin before releasing must never select the CPU.
        scene = page.locator(".ew-canvas canvas")
        if scene.get_attribute("data-lifecycle") == "running":
            area = scene.bounding_box()
            origin = (area["x"] + area["width"] / 3, area["y"] + area["height"] * .276)
            page.mouse.move(*origin)
            page.mouse.down()
            page.mouse.move(origin[0] + area["width"] * .26, origin[1] + 112, steps=5)
            visible('.ew-canvas canvas[data-view="glance"]')
            capture("glance", 810)
            page.mouse.move(*origin)
            page.mouse.up()
            visible('.ew-canvas canvas:not([data-view])')
            assert not page.get_by_label("Inspect artifact").input_value()
        button("Presentation universe").click()
        capture("wild-gallery")
        button("Close gallery").click()
        for label in ["Startup settings", "Replay First Ignition", "Open Workshop almanac"]:
            assert button(label).evaluate("""node => {
                const box = node.getBoundingClientRect();
                const at = document.elementFromPoint(box.x + box.width/2, box.y + box.height/2);
                return node.contains(at);
            }"""), label + " is covered"
        button("Startup settings").click()
        capture("startup")
        button("Close settings").click()
        if args.hosted:
            toggle = page.locator("footer > details > summary")
            toggle.click()
            page.locator(".ew-report").wait_for()
            capture("diagnostics")
            details = page.locator("footer > details").text_content()
            assert "Displayed batch age" in details and "Last snapshot round trip" in details
            resources()
            toggle.click()
        if args.quick:
            ctx.close()
            browser.close()
            assert not errors, errors
            return
        if args.hosted:
            # Trap one publication across a full hide/show and hold the next
            # request too. The old response cannot wake a canvas or publish.
            page.evaluate("""() => {
                const ipc=window.__TAURI_INTERNALS__, original=ipc.invoke;
                window.held=[];
                ipc.invoke=async (method, args)=>{
                    const value=await original(method,args);
                    if(method==="snapshot" && held.length<2) {
                        if(!held.length) value.age=60000;
                        await new Promise(resolve=>held.push(resolve));
                    }
                    return value;
                };
                window.endHold=()=>{ipc.invoke=original;delete window.held;delete window.endHold;};
            }""")
            page.wait_for_function("held.length === 1")
            host = page.locator(".native")
            publication = host.get_attribute("data-publication")
            page.evaluate("window.dispatchEvent(new Event('forge-suspend'))")
            visible('[data-lifecycle="suspended"]')
            page.evaluate("""() => {
                for (let i=0;i<3;i++) dispatchEvent(new Event("forge-restore"));
                held[0]();
            }""")
            page.wait_for_function("held.length === 2")
            page.evaluate("() => new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))")
            assert host.get_attribute("data-publication") == publication
            assert host.get_attribute("data-visible") == "false"
            assert page.locator('[data-lifecycle="suspended"]').count() == 1
            page.evaluate("() => {held[1]();endHold()}")
            visible('.native[data-visible="true"] .status .on')
            visible('[data-lifecycle="running"]')
            assert int(host.get_attribute("data-publication")) > int(publication)
            print("Restore rejected the retired response and resumed on a new publication", flush=True)
            page.evaluate("window.dispatchEvent(new Event('forge-blur'))")
            visible('[data-lifecycle="on demand"]')
            assert page.locator('.native[data-visible="true"] .status .on').count()
            page.evaluate("window.dispatchEvent(new Event('forge-restore'))")
            visible('[data-lifecycle="running"]')
            # The source label must agree with the engraving. Wait for the
            # following submitted frame as well as the accessible projection.
            def signal(state, reading):
                page.evaluate("(name) => {window.thermal = name}", state)
                page.wait_for_function(
                    """needle => document.querySelector(
                    '.ew-shelf option[value="temp"]')?.textContent.includes(needle)""",
                    arg=reading,
                )
                frame = page.locator(".ew-canvas canvas").get_attribute("data-frame")
                page.wait_for_function(
                    """last => Number(document.querySelector(
                    '.ew-canvas canvas').dataset.frame) > Number(last)""",
                    arg=frame,
                )

            alert = page.locator(".ew-alert[role=alert]")
            signal("warning", "84.0 °C · Measured")
            assert "82 °C" in alert.inner_text()
            capture("warning", 690)
            signal("stale", "— · Stale")
            assert alert.count() == 0
            capture("stale", 690)
            signal("recovered", "57.0 °C · Measured")
            assert alert.count() == 0
            capture("recovered", 690)
            signal(None, "49.0 °C · Measured")
            # Center of the processor instrument, in the fixed fixture's opening view.
            canvas = page.locator(".ew-canvas canvas").bounding_box()
            page.mouse.click(
                canvas["x"] + canvas["width"] / 3,
                canvas["y"] + canvas["height"] * 0.276,
            )
            button("Details").click()
            assert page.get_by_label("Inspect artifact").input_value() == "busy"
            capture("detail", 1600)
            button("Presentation universe").click()
            page.keyboard.press("Escape")
            page.locator(".ew-ledger").wait_for()
            button("All signals").click()
            page.get_by_role("button", name=re.compile("^Register index")).wait_for()
            button("Sanctuary").click()
            page.keyboard.press("Escape")
        button("Heart of the Forge").click()
        capture("heart", 1600)
        button("Show artifacts").click()
        page.locator('[aria-label="Inspect artifact"]').select_option("busy")
        capture("inspection", 1600)
        if args.hosted:
            # A publication must reach accessible readings even if the
            # software renderer still has the preceding sample on screen.
            picker = page.get_by_label("Inspect artifact", exact=True)
            option = picker.locator("option:checked")
            cpu = page.locator('.ew-sr[aria-label="Current readings"] li').first
            for value in (30, 41):
                page.evaluate("n => {window.steady = n}", value)
                page.wait_for_function(
                    """value => document.querySelector(
                        '.ew-sr[aria-label="Current readings"] li'
                    )?.textContent.includes(' · '+value+' % · Measured')""",
                    arg=value,
                )
                assert str(value) + " %" in cpu.text_content()
                assert option.text_content().startswith("CPU · Measured")
                assert "%" not in option.text_content()
            page.evaluate("delete window.steady")
            # The offset drum used to rotate through the disk reading.
            # Hold the mounted artifact and move only the viewpoint.
            picker.select_option("read")
            capture("capstan", 1700)
            if scene.get_attribute("data-lifecycle") == "running":
                area = scene.bounding_box()
                origin = (area["x"] + area["width"] * .31, area["y"] + area["height"] * .48)
                page.mouse.move(*origin)
                page.mouse.down()
                page.mouse.move(origin[0] + area["width"] * .26, origin[1] - 108, steps=5)
                scene_check = page.locator('.ew-canvas canvas[data-view="glance"]')
                visible('.ew-canvas canvas[data-view="glance"]')
                capture("capstan-glance", 860)
                page.mouse.up()
                scene_check.wait_for(state="detached")
                assert picker.input_value() == "read"
            page.evaluate("window.thermal = 'warning'")
            alert.wait_for()
            picker.select_option("temp")
            capture("basalt-collar", 1600)
            page.evaluate("window.thermal = 'stale'")
            page.wait_for_function(
                """() => document.querySelector(
                    '.ew-shelf option:checked'
                )?.textContent.includes("Stale")"""
            )
            assert alert.count() == 0 and "°C" not in option.text_content()
            page.evaluate("window.thermal = null")
            picker.select_option("busy")
            print("Instrument identity followed two samples and stale withdrawal")
        page.keyboard.press("Escape")
        button("Archive").click()
        capture("archive", 1400)
        button("River").click()
        capture("waterwheel", 1100)
        if args.hosted:
            channel = page.get_by_label("River channel", exact=True)
            assert channel.input_value() == "busy"
            assert "%" not in channel.locator("option:checked").text_content()
        button("Unroll register").click()
        capture("river", 1100)
        clasp = page.get_by_role("button", name=re.compile("^Register index"))
        clasp.click()
        if args.hosted:
            capture("river-index")
            clasp.press("Escape")
            assert clasp.get_attribute("aria-expanded") == "false"
            button("Next · Dashboard").click()
            page.get_by_label("Chart window", exact=True).wait_for()
            button("Previous · Catalog").click()
            clasp.click()
        page.get_by_role("group", name="Telemetry explorer").get_by_role(
            "button", name=re.compile(r"^Dashboard\s*[0-6]$")
        ).click()
        select("astral")
        assert (
            page.locator(".explorer").count() and not page.locator(".ew-canvas").count()
        )
        select("emberwild")
        rendered()
        page.get_by_label("Chart window", exact=True).wait_for()
        capture("dashboard", 1200)
        if args.hosted:
            page.get_by_label("Chart window", exact=True).select_option("120")
            button("Roll up register").click()
            page.locator(".explorer").wait_for(state="hidden")
            button("Unroll register").click()
            page.get_by_label("Chart window", exact=True).wait_for()
            assert page.get_by_label("Chart window", exact=True).input_value() == "120"
        button("Chronicle").click()
        capture("chronicle", 1000)
        button("Close Chronicle").click()
        capture("book", 900)
        button("Read Chronicle").click()
        if args.hosted:
            button("Pin reference").click()
            page.get_by_label("Inspect recorded sample").press("Home")
            page.locator(".ew-reference strong").wait_for()
            assert (
                "percentage points" in page.locator(".ew-reference strong").inner_text()
            )
            capture("reference")
            scrub = page.get_by_label("Inspect recorded sample")
            selected = scrub.input_value()
            assert int(selected) < int(scrub.get_attribute("max"))
            page.evaluate("window.dispatchEvent(new Event('forge-suspend'))")
            visible('[data-lifecycle="suspended"]')
            page.evaluate("window.dispatchEvent(new Event('forge-restore'))")
            visible('[data-lifecycle="running"]')
            assert scrub.input_value() == selected
            assert "percentage points" in page.locator(".ew-reference strong").inner_text()
        page.get_by_label("Time range").select_option("120000")
        select("astral")
        assert page.get_by_label("Time range").input_value() == "120000"
        select("emberwild")
        rendered()
        if args.hosted:
            assert page.get_by_label("Time range").input_value() == "120000"
            button("Clear reference").click()
        button("Workshop").click()
        capture("workshop", 1100)
        assert page.locator(".native").get_attribute("data-manuscript") == "bench"
        if args.hosted:
            assert button("Season").evaluate(
                "b => getComputedStyle(b).color === 'rgb(255, 244, 205)'"
            )
            button("Sound").click()
            sound = page.get_by_label("Enable woodland audio")
            sound.check()
            page.get_by_role("slider", name=re.compile("^Ambience")).wait_for()
            sound.uncheck()
        button("Sanctuary").click()
        page.emulate_media(reduced_motion="reduce")
        visible('[data-lifecycle="on demand"]')
        capture("still")
        for name, hour, season, rain in [
            ("midday", "Midday", "Green", False),
            ("sunset", "Sunset", "Green", False),
            ("rain", "Sunset", "Autumn", True),
            ("autumn", "Dawn", "Autumn", False),
            ("night", "Night", "Green", False),
            ("winter", "Midday", "Winter", False),
        ]:
            button("Workshop").click()
            page.locator(".ew-shop select").nth(0).select_option(hour)
            page.locator(".ew-shop select").nth(1).select_option(season)
            page.get_by_label("Simulated rain").set_checked(rain)
            button("Sanctuary").click()
            capture(name, 500)
        for quality in ["Eco", "Immersive", "Showcase", "Gaming"]:
            page.get_by_label("Quality", exact=True).select_option(quality)
            page.wait_for_function(
                "p=>document.querySelector('.native').dataset.profile===p", arg=quality
            )
            rendered()
            capture(quality.lower())
            assert page.locator(".ew-canvas canvas").get_attribute("data-surface") == (
                "relief" if quality in {"Immersive", "Showcase"} else "grain"
            )
            resources()
            if args.hosted and quality == "Immersive":
                # Compare the same synthetic processor, lighting and camera.
                # Ignore the timestamp and shell when measuring edge contrast.
                page.evaluate("window.steady = 41")
                page.wait_for_function("n => window.seq >= n + 2", arg=page.evaluate("window.seq"))
                page.evaluate("window.dispatchEvent(new Event('forge-restore'))")
                picker = page.get_by_label("Inspect artifact", exact=True)
                target = page.locator(".ew-canvas canvas")
                picker.select_option("busy")
                capture("focus-direct", 1600)
                assert target.get_attribute("data-optics") == "direct"
                original = target.screenshot()
                page.keyboard.press("Escape")

                def depth(key):
                    button("Workshop").click()
                    button("Optics").click()
                    page.locator(".ew-shop summary").click()
                    slider = page.get_by_role("slider", name=re.compile("^Depth of field"))
                    slider.press(key)
                    assert slider.input_value() == ("100" if key == "End" else "0")
                    button("Sanctuary").click()

                depth("End")
                picker.select_option("busy")
                visible('.ew-canvas canvas[data-optics="study"]')
                capture("focus-study", 650)
                assert picker.input_value() == "busy"
                focused = target.screenshot()
                edges = page.evaluate("""async images => {
                    const result = [];
                    for (const src of images) {
                        const image = new Image();
                        image.src = "data:image/png;base64," + src;
                        await image.decode();
                        const c = document.createElement("canvas");
                        const w = c.width = image.width, h = c.height = image.height;
                        const ctx = c.getContext("2d");
                        ctx.drawImage(image, 0, 0);
                        const pix = ctx.getImageData(0, 0, w, h).data;
                        function energy(x0,y0,x1,y1) {
                            let sum = 0, count = 0;
                            for (let y=Math.floor(y0*h); y<y1*h; y++)
                                for (let x=Math.floor(x0*w); x<x1*w; x++) {
                                    const i=(y*w+x)*4+1;
                                    sum += Math.abs(pix[i]-pix[i+4])+Math.abs(pix[i]-pix[i+4*w]);
                                    count++;
                                }
                            return sum / count;
                        }
                        result.push({ stone: energy(.21,.39,.4,.6),
                                      woods: energy(.14,.16,.86,.31) });
                    }
                    return result;
                }""", [base64.b64encode(png).decode("ascii") for png in (original, focused)])
                print("Study edge contrast", json.dumps(edges), flush=True)
                assert edges[1]["stone"] > 0.85 * edges[0]["stone"] > 0
                assert 0 < edges[1]["woods"] < edges[0]["woods"]
                page.evaluate("window.dispatchEvent(new Event('forge-blur'))")
                visible('.ew-canvas canvas[data-optics="direct"]')
                assert picker.input_value() == "busy"
                assert page.locator(".native").get_attribute("data-visible") == "true"
                page.evaluate("window.dispatchEvent(new Event('forge-restore'))")
                visible('.ew-canvas canvas[data-optics="study"]')
                print("Visible blur released the lens and focus restored it", flush=True)
                page.keyboard.press("Escape")
                visible('.ew-canvas canvas[data-optics="direct"]')
                depth("Home")
                page.evaluate("delete window.steady")
        preference = "localStorage.getItem('astral.universes.v1')"
        if args.hosted:
            before = page.evaluate(preference)
            saved = json.loads(before or "{}")
            expected = dict(universe="emberwild", profile="Gaming", hour="Midday", season="Winter")
            selection = {k: saved.get(k) for k in expected}
            print("Synthetic choice before reload", selection, flush=True)
            assert selection == expected, selection
        page.reload()
        try:
            if args.hosted:
                boot = page.evaluate("window.ewAtBoot")
                print("Synthetic choice at boot", boot, flush=True)
                assert boot == {"raw": before}, boot
            visible('.native[data-universe="emberwild"][data-profile="Gaming"]')
            visible(".status .on")
            rendered()
            if args.hosted:
                assert page.evaluate(preference) == before
                print("Synthetic preferences identical through restart", flush=True)
        except Exception:
            if args.hosted:
                page.screenshot(path=out / "restart-failure.jpg", quality=90)
                print("Synthetic restart state", page.evaluate("""() => ({
                    state: document.querySelector('.native')?.dataset,
                    canvas: document.querySelector('.ew-canvas canvas')?.dataset,
                    settings: localStorage.getItem("astral.universes.v1"),
                    text: document.body.innerText.slice(0, 300)
                })"""), errors, flush=True)
            raise
        assert page.get_by_label("Quality", exact=True).input_value() == "Gaming"
        if args.hosted:
            # Keep receiving fresh publications. Only a change to the visible
            # values should redraw this still, unselected Sanctuary.
            canvas = page.locator(".ew-canvas canvas")
            page.evaluate("window.steady = 32")
            page.wait_for_function("n => window.seq >= n + 3", arg=page.evaluate("window.seq"))
            page.wait_for_timeout(800)
            still_frame = canvas.get_attribute("data-frame")
            page.wait_for_function("n => window.seq >= n + 2", arg=page.evaluate("window.seq"))
            assert canvas.get_attribute("data-frame") == still_frame
            page.evaluate("window.steady = 68")
            page.wait_for_function(
                "f => document.querySelector('.ew-canvas canvas').dataset.frame !== f",
                arg=still_frame,
            )
            page.evaluate("delete window.steady")
            # The Workshop doesn't display CPU or GPU dials. Publications
            # continue in Gaming while the bench remains fixed.
            button("Workshop").click()
            visible('.native[data-manuscript="bench"]')
            page.wait_for_function("n => window.seq >= n + 2", arg=page.evaluate("window.seq"))
            before = int(page.locator(".native").get_attribute("data-publication"))
            held = canvas.get_attribute("data-frame")
            page.wait_for_function(
                """n => Number(document.querySelector('.native').dataset.publication) >= n + 2""",
                arg=before,
            )
            assert canvas.get_attribute("data-frame") == held
            print("Still Workshop held through two new publications", flush=True)
            button("Sanctuary").click()
            page.wait_for_function(
                "f => document.querySelector('.ew-canvas canvas').dataset.frame !== f",
                arg=held,
            )
            cdp = ctx.new_cdp_session(page)
            cdp.send(
                "Emulation.setDeviceMetricsOverride",
                dict(width=1280, height=800, deviceScaleFactor=1.25, mobile=False),
            )
            assert page.evaluate("devicePixelRatio") == 1.25
            capture("scale125", 750)
            cdp.send("Emulation.clearDeviceMetricsOverride")
            cdp.detach()
        for width in [1100, 680]:
            page.set_viewport_size({"width": width, "height": 700})
            capture("width" + str(width))
        button("Workshop").click()
        capture("narrow-bench", 750)
        button("Sanctuary").click()
        page.set_viewport_size(size)
        # A foreground timer may keep polling the simulated native snapshot
        # when document.hidden is false. Neither a failure nor a minimized
        # reply may wake the canvas, replace its sample or advance the count.
        page.evaluate("""() => {
            const ipc=window.__TAURI_INTERNALS__, original=ipc.invoke;
            window.holdStats={failed:0, minimized:0};
            ipc.invoke=async (method,args)=>{
                if(method==="snapshot" && window.minimized && !holdStats.failed) {
                    holdStats.failed++;
                    throw Error("Simulated interrupted IPC");
                }
                const result=await original(method,args);
                if(method==="snapshot" && result.minimized) holdStats.minimized++;
                return result;
            };
            window.stopHold=()=>{
                ipc.invoke=original;
                delete window.holdStats;
                delete window.stopHold;
            };
            dispatchEvent(new Event("forge-suspend"));
        }""")
        visible('[data-lifecycle="suspended"]', timeout=3000)
        shell = page.locator(".native")
        seq = int(shell.get_attribute("data-publication"))
        canvas = page.locator(".ew-canvas canvas")
        frozen = canvas.get_attribute("data-frame")
        page.wait_for_timeout(2150)
        page.wait_for_function("holdStats.failed === 1 && holdStats.minimized >= 1")
        assert canvas.get_attribute("data-frame") == frozen
        assert int(shell.get_attribute("data-publication")) == seq
        assert shell.get_attribute("data-visible") == "false"
        page.evaluate("() => {stopHold(); dispatchEvent(new Event('forge-restore'))}")
        visible('[data-lifecycle="on demand"]')
        assert int(shell.get_attribute("data-publication")) > seq
        page.evaluate("window.dispatchEvent(new Event('forge-suspend'))")
        visible('[data-lifecycle="suspended"]')
        page.evaluate("""() => {
            window.minimized=false;
            document.dispatchEvent(new Event("visibilitychange"));
        }""")
        visible('[data-lifecycle="on demand"]')
        # If the native restore notification is lost altogether, only a
        # newly requested, non-minimized snapshot may bring the view back.
        page.evaluate("window.dispatchEvent(new Event('forge-suspend'))")
        visible('[data-lifecycle="suspended"]')
        seq = int(shell.get_attribute("data-publication"))
        page.evaluate("window.minimized=false")
        visible('[data-lifecycle="on demand"]')
        assert int(shell.get_attribute("data-publication")) > seq
        assert shell.get_attribute("data-visible") == "true"
        print("Minimized failure, held reply and missed restore checks passed", flush=True)
        # Only the disposable browser fixture collects post-GC observations.
        # Release Playwright handles too, or the test retains the old canvases.
        profiler = ctx.new_cdp_session(page) if args.hosted else None
        if profiler:
            page.evaluate("""() => {
                window.retiredViews = {
                    canvas: [], gl: [], control: [], bareGl: [], empty: [],
                    grove: [], astral: [],
                };
                window.retiredCounts = () => {
                    const counts = {};
                    for (const [name, refs] of Object.entries(retiredViews)) {
                        const nodes = refs.map(r => r.deref()).filter(Boolean);
                        counts[name] = nodes.length;
                        if (nodes.some(n => n.isConnected))
                            throw Error("Retired view reattached: " + name);
                    }
                    return counts;
                };
            }""")

        def listeners(node):
            found = profiler.send("DOMDebugger.getEventListeners", dict(
                objectId=node, depth=1,
            ))["listeners"]
            return sorted(entry["type"] for entry in found)

        for cycle in range(1, 7 if args.hosted else 4):
            # Inspect one outgoing canvas. Keep all five subsequent
            # retirements in the page without exporting any DOM handles.
            inventory = profiler and cycle == 1
            old = None if profiler else page.locator(".ew-canvas canvas").element_handle()
            control = None
            group = "woodland-canvas"
            live = retired = None
            try:
                if profiler:
                    page.evaluate("""cycle => {
                        const r = retiredViews;
                        const el = document.querySelector('.ew-canvas canvas');
                        el.ewStudyCanvas = {cycle};
                        window.retiring = el;
                        r.canvas.push(new WeakRef(el));
                        r.gl.push(new WeakRef(el.getContext("webgl2")));
                        r.grove.push(new WeakRef(el.closest('.ew-view')));
                    }""", cycle)
                if inventory:
                    # A single intentionally held handle is a positive
                    # control. Release it before sampling any of the six
                    # settled remounts. The new canvas is never held.
                    control = page.wait_for_selector(".ew-canvas canvas[data-frame]")
                    node = profiler.send("Runtime.evaluate", dict(
                        expression="retiring", objectGroup=group,
                    ))["result"]["objectId"]
                    live = listeners(node)
                    assert "pointermove" in live and "webglcontextlost" in live, live
                select("astral")
                if profiler:
                    assert page.evaluate("""() => {
                        const el = window.retiring;
                        delete window.retiring;
                        return !el.isConnected && el.dataset.lifecycle === "released";
                    }""")
                else:
                    assert old.evaluate(
                        "el=>!el.isConnected && el.dataset.lifecycle==='released'"
                    )
                if inventory:
                    retired = listeners(node)
                    assert not retired, retired
            finally:
                if old:
                    old.dispose()
                if inventory:
                    try:
                        profiler.send("Runtime.releaseObjectGroup", dict(objectGroup=group))
                        if control:
                            profiler.send("HeapProfiler.collectGarbage")
                            held = page.evaluate("retiredCounts()")
                            print("WOODLAND_HELD", json.dumps(held), flush=True)
                            assert held["canvas"] == 1
                    finally:
                        if control:
                            control.dispose()
            assert page.locator(".ew-canvas canvas").count() == 0
            if profiler:
                # Match context creation, a single clear, loss and removal
                # without Three, renderer events, observers or a React render.
                page.evaluate("""cycle => {
                    const empty = document.createElement("canvas");
                    retiredViews.empty.push(new WeakRef(empty));
                    const c = document.createElement("canvas");
                    c.width = c.height = 2;
                    c.ewStudyControl = {cycle};
                    c.hidden = true;
                    document.body.append(c);
                    const gl = c.getContext("webgl2", {
                        alpha: true, antialias: false, powerPreference: "low-power",
                    });
                    gl.clear(gl.COLOR_BUFFER_BIT);
                    retiredViews.control.push(new WeakRef(c));
                    retiredViews.bareGl.push(new WeakRef(gl));
                    gl.getExtension("WEBGL_lose_context").loseContext();
                    c.remove();
                    // The positive control observes the outgoing grove while
                    // Astral is still active. Track its camera for retirement
                    // only at the switch back, before collecting either view.
                    const camera = document.querySelector(".native .camera");
                    if (!camera?.isConnected) throw Error("Missing active Astral camera");
                    retiredViews.astral.push(new WeakRef(camera));
                }""", cycle)
            select("emberwild")
            rendered()
            assert page.locator(".ew-canvas canvas").count() == 1
            resources()
            if profiler:
                page.wait_for_timeout(1550)
                profiler.send("HeapProfiler.collectGarbage")
                profiler.send("HeapProfiler.collectGarbage")
                counters = profiler.send("Memory.getDOMCounters")
                heap = profiler.send("Runtime.getHeapUsage")
                scoped = page.evaluate("""() => {
                    const walker = document.createTreeWalker(document, NodeFilter.SHOW_ALL);
                    let connected = 1;
                    while (walker.nextNode()) connected++;
                    return {connected, detached: retiredCounts()};
                }""")
                print("WOODLAND_ROOTS", json.dumps(dict(
                    cycle=cycle, activeHandlers=len(live) if inventory else None,
                    retiredHandlers=len(retired) if inventory else None, **scoped,
                )), flush=True)
                print(
                    "WOODLAND_RETENTION",
                    json.dumps(dict(cycle=cycle, **counters, **heap), allow_nan=False),
                    flush=True,
                )
        if profiler:
            if scoped["detached"]["canvas"]:
                from emberwild_lifetime import trace_retired

                # Snapshot before dereferencing again. Only the disposable
                # public page is in this context, with all data synthetic.
                page.wait_for_timeout(400)
                trace_retired(profiler, page, args)
                profiler.send("Runtime.discardConsoleEntries")
                profiler.send("HeapProfiler.collectGarbage")
                profiler.send("HeapProfiler.collectGarbage")
                print("WOODLAND_AFTER_CONSOLE", json.dumps(
                    page.evaluate("retiredCounts()")
                ), flush=True)
            # Only enforce collection for objects that have already had
            # a full additional remount. Report the most recent one too.
            survivors = page.evaluate("""() => Object.fromEntries(
                Object.entries(retiredViews).map(([key, refs]) =>
                    [key, refs.slice(0, -1).filter(ref => ref.deref()).length])
            )""")
            print("WOODLAND_OLDER", json.dumps(survivors), flush=True)
            assert not any(survivors.values()), survivors
            profiler.detach()
        page.locator(".ew-canvas canvas").evaluate(
            "el=>el.getContext('webgl2').getExtension('WEBGL_lose_context').loseContext()"
        )
        visible(".ew-failure")
        assert page.locator(".ew-index button").count()
        capture("fallback")
        if args.hosted:
            page.evaluate("window.thermal = 'warning'")
            alert.wait_for()
            retry = button("Retry woodland")
            for width, height in [(1440, 900), (640, 600)]:
                page.set_viewport_size({"width": width, "height": height})
                retry.focus()
                assert retry.evaluate("""node => {
                    const a = document.querySelector('.ew-alert').getBoundingClientRect();
                    const b = node.getBoundingClientRect();
                    const hit = (r) => document.elementFromPoint(
                        r.x + r.width / 2, r.y + r.height / 2
                    );
                    return document.activeElement === node && a.bottom <= b.top &&
                        document.querySelector('.ew-alert').contains(hit(a)) &&
                        node.contains(hit(b));
                }"""), "The warning or keyboard retry control was obscured"
            print("Warning and retry reachable at 1440 and 640", flush=True)
            retry.press("Enter")
            page.evaluate("window.thermal = null")
            alert.wait_for(state="detached")
            page.set_viewport_size(size)
        else:
            button("Retry woodland").click()
        visible(".ew-canvas canvas[data-frame]")
        button("Folio").click()
        capture("folio")
        assert not page.locator(".ew-canvas").count()
        button("Workshop").click()
        button("Optics").click()
        page.get_by_role("slider", name=re.compile("^Text scale")).press("End")
        page.get_by_label("High contrast").check()
        button("Sanctuary").click()
        page.set_viewport_size({"width": 640, "height": 600})
        capture("contrast")
        assert page.locator(".ew-contrast .ew-index button").count()
        entry = page.locator(".ew-index button").first
        entry.press("Enter")
        visible(".ew-ledger:focus")
        page.keyboard.press("Escape")
        visible(".ew-index button:focus")
        assert entry.evaluate("el => el === document.activeElement")
        entry.click()
        visible(".ew-ledger:focus")
        button("Overview").click()
        visible(".ew-index button:focus")
        assert entry.evaluate("el => el === document.activeElement")
        entry.press("Enter")
        visible(".ew-ledger:focus")
        page.locator(".ew-ledger").scroll_into_view_if_needed()
        capture("large-type")
        if args.hosted:
            # Preserve the real selection through a single failed app read.
            # The probe never rewrites or seeds the presentation key.
            prior = page.evaluate(preference)
            view = json.loads(prior)
            assert view["universe"] == "emberwild" and view["folio"] and view["contrast"]
            page.set_viewport_size(size)
            page.evaluate("window.name = 'fail-one-preference-read'")
            page.reload()
            visible('.native[data-universe="astral"] .universe > small[role="alert"]')
            assert page.evaluate("window.ewReadBlocked")
            assert page.evaluate(preference) == prior
            page.reload()
            visible('.native.ew-contrast[data-universe="emberwild"] .ew-folio .ew-index button')
            assert not page.locator(".ew-canvas").count()
            assert page.evaluate(preference) == prior
            assert not page.locator(".universe > small").count()
            print("Unreadable settings preserved and Folio restored", flush=True)
        ctx.close()
        if args.hosted:
            lighting_study(browser, out)
            if args.film:
                from emberwild_motion import motion_study

                motion_study(browser, out, fixture)
        browser.close()
        assert not errors, errors


def arguments():
    parser = argparse.ArgumentParser()
    parser.add_argument("--recording", type=Path)
    parser.add_argument("--hosted", action="store_true")
    parser.add_argument("--quick", action="store_true")
    parser.add_argument("--film", action="store_true")
    parser.add_argument("--folder", type=Path, required=True)
    args = parser.parse_args()
    if not args.folder.resolve().is_relative_to(Path("captures").resolve()):
        raise ValueError("Private capture directory required")
    return args


def main():
    args = arguments()
    if args.hosted:
        args.folder.mkdir(exist_ok=False, parents=True)
        review(args)
        return
    import pywin32_bootstrap  # noqa: F401
    from native_display import (
        DesignMonitor,
        qualification_lease,
        reserve_receipt,
        enrolled_collector,
    )

    with qualification_lease():
        monitor = DesignMonitor()
        monitor.verify()
        reserve_receipt()
        args.folder.mkdir(exist_ok=False, parents=True)
        import psutil

        cmd = [
            sys.executable,
            "-B",
            "-c",
            "import sys; sys.path.insert(0,'probe'); from emberwild_review import review,arguments; review(arguments())",
            *sys.argv[1:],
        ]
        deadline = time.monotonic() + 165
        with enrolled_collector(cmd, monitor, walkthrough=True, stderr=None) as child:
            while time.monotonic() < deadline:
                monitor.verify()
                try:
                    if child.wait(timeout=0.6):
                        raise InterruptedError("Replay incomplete")
                    return
                except (subprocess.TimeoutExpired, psutil.TimeoutExpired):
                    continue
            raise InterruptedError("Replay time limit")


if __name__ == "__main__":
    main()
