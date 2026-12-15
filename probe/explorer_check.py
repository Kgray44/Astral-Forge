"""Bounded offline production-UI journey. Test transport only, no hardware or external listener."""

import argparse
import json
import os
from pathlib import Path
import time

from playwright.sync_api import sync_playwright

transport = """
window.__TAURI_INTERNALS__ = {
  invoke: async (method,args) => {
    if (method==='explorer_manifest') return [];
    if (method==='history') return {damaged:0,truncated:false,points:window.historyRows
      .filter(b=>b.utc>=args.start && b.utc<=args.end).map(b=>({run:b.run,utc:b.utc,seq:b.seq,gap:b.gap,metric:b.metrics[args.id]}))};
    if (method!=='snapshot') throw Error('Unexpected command');
    if(window.minimized)return {minimized:true};
    const seq=++window.seq;
    const value=(seq*11)%100;
    const metrics={
      busy:{name:'Processor time',device:'cpu',unit:'%',value,quality:'Measured',source:'Fixture PDH'},
      gpu:{name:'GPU utilization',device:'gpu.test',unit:'%',value:100-value,quality:'Measured',source:'Fixture NVML'},
      memory:{name:'Memory in use',device:'ram',unit:'%',value:26,quality:'Derived',source:'Fixture memory'},
      die:{name:'CPU die temperature',device:'cpu',unit:'°C',value:null,quality:'Unsupported',source:'No verified adapter'},
    };
    for(let i=0;i<window.extra;i++)metrics['lp.'+i]={name:'Logical processor '+i,device:'cpu',unit:'%',value:(seq+i)%100,quality:'Measured',source:'Synthetic fixture'};
    const latest={metrics,version:1,seq,utc:Date.now(),mono:seq*1000,run:1,boot:1,gap:seq===1,interval:1000,cpu:'Synthetic CPU',gpu:'Synthetic GPU'};
    window.historyRows.push({...latest,metrics:{busy:metrics.busy,gpu:metrics.gpu,memory:metrics.memory}});
    if (window.historyRows.length>30)window.historyRows.shift();
    return {latest,age:10,paused:false,faults:0,saved:0,dropped:0,days:1,mib:16,storage:'SYNTHETIC FIXTURE'};
  }
};
window.extra=0;window.seq=0;window.historyRows=[];
"""


def measure(page, ctx, count):
    # Short, visible, synthetic hosted runs. No OS counters, hardware probes or file I/O.
    assert os.getenv("GITHUB_ACTIONS") == "true"
    cdp = ctx.new_cdp_session(page)
    cdp.send("Performance.enable")

    def counters():
        return {
            p["name"]: p["value"] for p in cdp.send("Performance.getMetrics")["metrics"]
        }

    page.wait_for_timeout(2100)
    for _ in range(3):
        before = counters()
        page.get_by_role("button", name="Overhead", exact=True).click()
        page.wait_for_timeout(1150)
        timing = page.locator("[data-cost]").evaluate_all(
            "els=>Object.fromEntries(els.map(e=>[e.dataset.cost, e.innerText]))"
        )
        after = counters()
        row = dict(
            catalog=count,
            **timing,
            wall_s=round(after["Timestamp"] - before["Timestamp"], 3),
            task_ms=round((after["TaskDuration"] - before["TaskDuration"]) * 1000, 2),
            layout_ms=round(
                (after["LayoutDuration"] - before["LayoutDuration"]) * 1000, 2
            ),
            heap_mib=round(after["JSHeapUsedSize"] / 1048576, 2),
        )
        print("Explorer timing", json.dumps(row), flush=True)
        assert len(timing) == 6
    cdp.detach()


def catalog_file(provider, count, generation=1):
    # Synthetic T1-style response stream, metadata only, no task access.
    device = dict(
        local_id="thread",
        label="Render worker",
        state="Available",
        kind="Thread",
        anchor={
            "Task": {
                "boot": "synthetic",
                "id": 42 if provider == "a" else 43,
                "creation_ticks": str(2**64 - generation),
            }
        },
    )
    metrics = [
        dict(
            id=f"load-{i:04d}",
            name=f"Thread load {i}",
            original_id=f"counter/{i}",
            device="thread",
            taxonomy="Utilization",
            semantics="Instantaneous",
            unit="%",
            original_unit="%",
            kind="Gauge",
            description="Synthetic thread activity",
            source="Synthetic trace",
            state="Unsupported" if i == 1 else "Available",
            cadence=dict(
                min_us=10, default_us=1000000, max_us=2000000, stale_us=3000000
            ),
            verification="Synthetic",
            **{"class": "Synthetic"},
        )
        for i in range(count)
    ]
    catalog = dict(
        provider=provider,
        provider_version="1",
        generation=generation,
        devices=[device],
        modes=["Poll"],
        dependencies={},
        privileges={},
        conflicts=[],
        metrics=metrics,
    )
    raw = (
        json.dumps({"version": 1, "body": {"Ok": {"Catalog": catalog}}})
        + '\n{"version":1,"body":{"Ok":"Idle"}}'
    )
    return dict(
        name=provider + ".jsonl", mimeType="application/json", buffer=raw.encode()
    )


def verify_ring_lighting(browser, index):
    # Headless fixture only. Remove the independently moving fog and raised
    # UI from the comparison without changing the deck's paint or transform.
    for center, scale in [("starforge", 1), ("globe", 1.25)]:
        with browser.new_context(
            offline=True, viewport={"width": 1192, "height": 768},
            device_scale_factor=scale, reduced_motion="no-preference",
        ) as ctx:
            page = ctx.new_page()
            page.set_default_timeout(7000)
            page.add_init_script(transport + f"""
              localStorage.setItem('ignition.preference','Instant');
              localStorage.setItem('ignition.centerpiece','{center}');
              localStorage.setItem('ignition.depth','spatial');
            """)
            page.goto(index)
            page.wait_for_selector('.native[data-render="spatial"] .platform')
            assert bool(page.locator(".sun.shell").count()) == (center == "globe")
            page.evaluate("document.fonts.ready")
            page.add_style_tag(content="""
                body * { visibility: hidden !important; }
                .platform, .platform * { visibility: visible !important; }
            """)
            deck = page.locator(".platform")
            page.wait_for_timeout(1000)
            # A screenshot of an empty or clipped element is not evidence.
            bounds = deck.bounding_box()
            assert bounds["width"] > 500 and bounds["height"] > 300
            assert deck.locator(".uplight").count() == 8
            assert deck.locator(".projector").is_visible()
            ref = deck.screenshot()
            assert len(ref) > 20000
            seq = page.evaluate("window.seq")
            for x, y in [(80, 130), (1100, 640), (590, 400)]:
                page.mouse.move(x, y, steps=4)
                page.wait_for_function(
                    """x => Math.abs(parseFloat(document.querySelector('.sun')
                        .style.getPropertyValue('--pan')) - (2*x/innerWidth-1)) < .002""",
                    arg=x,
                )
                for delay in (55, 450):
                    page.wait_for_timeout(delay)
                    assert deck.screenshot() == ref, (center, scale, x, y, delay)
            assert page.evaluate("window.seq") > seq
            print("Stable ring pixels across six pointer frames", center, scale, flush=True)


def run(args):
    out = Path("output/playwright") / ("t9-" + str(time.time_ns()))
    out.mkdir(parents=True)
    print(out, flush=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(
            channel="msedge" if args.hosted else "chromium",
            headless=True,
            chromium_sandbox=True,
            env={
                k: v
                for k, v in os.environ.items()
                if k.upper() != "REACTBITS_LICENSE_KEY"
            },
            args=["--disk-cache-size=8388608"],
        )
        if args.hosted:
            verify_ring_lighting(browser, Path("dist/native/index.html").resolve().as_uri())
        viewport = {"width": 1440, "height": 900}
        video = (
            dict(record_video_dir=str(out), record_video_size=viewport)
            if args.video
            else {}
        )
        ctx = browser.new_context(
            offline=True, viewport=viewport, reduced_motion="reduce", **video
        )
        page = ctx.new_page()
        page.set_default_timeout(7000)
        errors = []
        page.on("pageerror", lambda e: errors.append(str(e)))
        page.add_init_script(transport)
        page.goto(Path("dist/native/index.html").resolve().as_uri())
        page.wait_for_selector(".native")
        print(ascii(page.locator("header").aria_snapshot()[:540]))

        def button(text):
            return page.get_by_role("button", name=text, exact=True).first

        def click(text):
            button(text).click()

        def capture(name):
            page.wait_for_timeout(450)
            assert page.evaluate("document.documentElement.scrollWidth<=innerWidth"), (
                name
            )
            assert not errors, errors
            page.screenshot(path=out / (name + ".png"))

        try:
            button("Signals").focus()
            page.keyboard.press("Enter")
            page.wait_for_selector(".signal")
            search = page.get_by_label("Search metrics")
            search.fill("die")
            page.wait_for_function("document.querySelectorAll('.signal').length===1")
            assert "Unsupported" in page.locator(".signal").inner_text()
            click("Clear")
            assert page.locator("canvas").count() == 0
            click("Hardware")
            page.locator(".hardware .entry").filter(has_text="CPU").click()
            page.locator(".hardware .entry").filter(has_text="Synthetic CPU").click()
            page.locator(".hardware .entry").filter(has_text="Temperature").click()
            assert page.locator(".pick").count() == 1
            assert "Unsupported" in page.locator(".signal").inner_text()
            click("Clear")
            page.get_by_label("Domain", exact=True).select_option("GPU")
            assert page.locator(".pick").count() == 1
            click("Clear")
            page.locator(".pick").first.press("End")
            assert page.locator(".pick").last.get_attribute("aria-pressed") == "true"
            page.locator(".pick").last.press("Home")
            page.emulate_media(reduced_motion="no-preference")
            page.wait_for_timeout(1900)
            capture("catalog")
            if args.hosted:
                # Exercise the same accessible selector used on the AERO.
                from native_check import dashboard

                dashboard(page).click()
            else:
                page.locator(".workspace button").nth(1).click()
            page.get_by_label("Dashboard name").fill("Bench")
            click("Save")
            page.get_by_label("Chart style").select_option("Dots")
            page.get_by_label("Saved dashboards").select_option("0")
            assert page.get_by_label("Chart style").input_value() == "Line"
            page.locator(".comparison").get_by_role("button", name="History").click()
            page.wait_for_selector(".lane svg[role=img]")
            page.get_by_label("Comparison time").press("ArrowLeft")
            capture("comparison")
            click("Providers")
            page.get_by_label("Dashboard sampling").select_option("5")
            click("Timeline")
            assert "Unsupported" in page.locator(".split").inner_text()
            click("Overhead")
            page.wait_for_timeout(1100)
            capture("overhead")
            if args.hosted:
                measure(page, ctx, 10)
            click("Catalog")
            page.evaluate("window.extra=6000")
            page.wait_for_function(
                "document.querySelector('.hierarchy').textContent.includes('6,010')"
            )
            assert page.locator(".metric-row").count() <= 24
            search.fill("processor 5999")
            page.wait_for_function("document.querySelectorAll('.pick').length===1")
            page.wait_for_function(
                "document.querySelector('.instrument h2').textContent.includes('5999')"
            )
            click("Clear")
            page.wait_for_function("document.querySelectorAll('.pick').length>1")
            page.locator(".pick").first.press("End")
            page.wait_for_function(
                "document.querySelector('.pick[data-index=\"6009\"]')===document.activeElement"
            )
            page.locator(".pick").filter(has_text="Logical processor 5999").click()
            capture("large")
            if args.hosted:
                click("Overhead")
                measure(page, ctx, 6010)
                click("Catalog")
            page.evaluate("window.extra=0")
            click("Directory")
            click("Local catalogs")
            picker = page.get_by_label("Catalog files")
            picker.set_input_files([catalog_file("a", 4096), catalog_file("b", 4100)])
            page.wait_for_selector('.directory[data-total="8196"]')
            assert page.locator(".directory .pick").count() <= 24
            click("Last directory page")
            page.wait_for_selector('.directory[data-page="64"]')
            page.locator(".directory .pick").first.press("End")
            page.keyboard.press("Enter")
            page.wait_for_selector(".directory .instrument details")
            assert "4099" in page.locator(".directory h2").inner_text()
            page.locator(".directory summary").click()
            assert "18446744073709551615" in page.locator(".directory pre").inner_text()
            page.locator(".directory summary").click()
            click("First directory page")
            page.wait_for_selector('.directory[data-page="0"]')
            capture("directory")
            page.get_by_label("Search directory").fill("load-0001")
            page.wait_for_selector('.directory[data-count="2"]')
            assert "Unsupported" in page.locator(".directory .pick").first.inner_text()
            click("Clear")
            click("Topology")
            page.locator(".directory .pick").filter(has_text="Thread").first.click()
            page.wait_for_function(
                'document.querySelector(".directory select").value==="device"'
            )
            page.locator(".directory .pick").filter(
                has_text="Render worker"
            ).last.click()
            page.locator(".directory .pick").filter(
                has_text="Utilization"
            ).first.click()
            page.wait_for_selector('.directory[data-count="4100"]')
            picker.set_input_files(catalog_file("b", 2, 2))
            page.wait_for_selector('.directory[data-total="4098"]')
            assert "Selection retired" in page.locator(".directory").inner_text()
            click("Clear")
            page.wait_for_selector('.directory[data-count="4098"]')
            picker.set_input_files(catalog_file("b", 5))
            page.wait_for_selector('.directory [role="alert"]')
            assert page.locator(".directory").get_attribute("data-total") == "4098"
            click("Discard")
            click("Catalog")
            page.set_viewport_size(dict(width=640, height=700))
            capture("narrow")
            cdp = ctx.new_cdp_session(page)
            cdp.send(
                "Emulation.setDeviceMetricsOverride",
                dict(width=1100, height=760, deviceScaleFactor=2, mobile=False),
            )
            capture("dpi")
            cdp.send("Emulation.clearDeviceMetricsOverride")
            page.set_viewport_size(viewport)
            page.evaluate(
                "window.minimized=true;window.dispatchEvent(new Event('forge-suspend'))"
            )
            page.wait_for_timeout(250)
            n = page.evaluate("window.seq")
            page.wait_for_timeout(1100)
            assert page.evaluate("window.seq") == n
            page.evaluate(
                "window.minimized=false;window.dispatchEvent(new Event('forge-restore'))"
            )
            page.wait_for_function("n=>window.seq>n", arg=n)
            for label, path in [
                ("lab", args.lab),
                ("native", args.native),
                ("tape", args.tape),
            ]:
                if not path:
                    continue
                click("Recordings")
                page.get_by_label("Open recording").set_input_files(path)
                page.wait_for_selector(".record")
                if label == "lab":
                    page.wait_for_selector("tbody tr")
                    capture("benchmark")
                click("Explore recording")
                page.wait_for_selector(".replaying")
                capture(label)
                click("Return to live")
                click("Recordings")
                click("Close file")
            assert not errors, errors
            print("Journey passed", browser.version)
        except Exception:
            print(ascii(page.locator("body").inner_text()[:1100]), ascii(errors))
            page.screenshot(path=out / "failure.png")
            raise
        finally:
            ctx.close()
            browser.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    for flag in ("lab", "native", "tape"):
        parser.add_argument("--" + flag, type=Path)
    parser.add_argument("--video", action="store_true")
    parser.add_argument("--hosted", action="store_true")
    run(parser.parse_args())
