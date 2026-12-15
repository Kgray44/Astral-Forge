"""Temporary UI transport. Dedicated, offline Chromium profile, no listener."""

from sensors import reference_sensor
from machine_lease import qualification_lease
from pathlib import Path
import argparse
import os
import time
from playwright.sync_api import sync_playwright, Error

output = Path("output/playwright")


def launch(p, headed=False):
    # Do not propagate the registry key to the browser.
    env = {k: v for k, v in os.environ.items() if k.upper() != "REACTBITS_LICENSE_KEY"}
    return p.chromium.launch(
        channel="chromium",
        headless=not headed,
        env=env,
        ignore_default_args=[
            "--disable-backgrounding-occluded-windows",
            "--disable-background-timer-throttling",
            "--disable-renderer-backgrounding",
        ],
        args=["--disk-cache-size=8388608"],
        chromium_sandbox=True,
    )


def connect(page):
    page.context.new_cdp_session(page).send(
        "Emulation.setFocusEmulationEnabled", {"enabled": False}
    )
    page.goto(Path("dist/index.html").resolve().as_uri())
    page.wait_for_function('typeof window.ingest==="function"', timeout=7000)


def feed(page, sensor, seconds):
    for _ in range(seconds):
        start = time.perf_counter()
        page.evaluate("d=>window.ingest(d)", sensor.sample())
        page.wait_for_timeout(max(10, 1000 * (1 - time.perf_counter() + start)))


def run(mode):
    with qualification_lease(), reference_sensor() as sensor, sync_playwright() as p:
        browser = launch(p, mode == "open")
        capture = mode != "open"
        options = dict(viewport={"width": 1440, "height": 900}, offline=True)
        if not capture:
            options = dict(no_viewport=True, offline=True)
        if capture:
            output.mkdir(exist_ok=True, parents=True)
        if mode == "journey":
            options.update(
                record_video_dir=output, record_video_size=options["viewport"]
            )
        ctx = browser.new_context(**options)
        page = ctx.new_page()
        errors = []
        page.on("pageerror", lambda err: errors.append(str(err)))
        if capture:
            page.on(
                "console",
                lambda msg: print(msg.text[:200]) if msg.type == "error" else None,
            )
        connect(page)
        try:
            if not capture:
                try:
                    while not page.is_closed():
                        feed(page, sensor, 1)
                except Error:
                    if browser.is_connected() and not page.is_closed():
                        raise
                return
            feed(page, sensor, 5 if mode == "preview" else 16)
            print(ascii(page.locator("body").aria_snapshot()[:1500]))
            page.screenshot(path=output / "core.png", full_page=True)
            print("WebGL", page.locator(".sun canvas").count(), errors)
            if mode == "preview":
                return

            def click(name):
                page.get_by_role("button", name=name, exact=True).click(timeout=3000)
                feed(page, sensor, 2)

            click("CPU")
            click("Explore in Atlas")
            assert page.evaluate("""() => {
              const canvas=document.querySelector('.sun canvas')
              return !canvas || Math.abs(canvas.offsetWidth-document.querySelector('.sun').offsetWidth)<2
            }""")
            page.screenshot(path=output / "atlas.png", full_page=True)
            click("Thermal")
            click("Signals")
            page.screenshot(path=output / "signals.png", full_page=True)
            page.get_by_role("textbox").fill("nvml")
            assert "Board power" in page.locator(".signals").inner_text()
            assert "CPU power" not in page.locator(".signals").inner_text()
            click("System Core")
            click("Flat")
            assert page.locator(".flat button").count() == 8
            click("Spatial")
            page.emulate_media(reduced_motion="reduce")
            page.get_by_role("button", name="Memory", exact=True).focus()
            page.keyboard.press("Enter")
            feed(page, sensor, 1)
            assert "Physical memory" in page.locator("aside").inner_text()
            assert page.locator("canvas").count() == 0
            page.set_viewport_size({"width": 390, "height": 844})
            page.screenshot(path=output / "narrow.png", full_page=True)
            assert page.evaluate("document.documentElement.scrollWidth<=innerWidth")
            page.wait_for_timeout(4200)
            assert "STALE" in page.locator(".status").inner_text().upper()
            feed(page, sensor, 1)
            assert "LIVE" in page.locator(".status").inner_text().upper()
            assert not errors, errors
        finally:
            if browser.is_connected():
                ctx.close()
            if mode == "journey":
                print(page.video.path())
            if browser.is_connected():
                browser.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("mode", choices=["open", "preview", "journey"])
    run(parser.parse_args().mode)
