"""Bounded self-profile using First Light's real feed and offline browser."""

import argparse
import json
from pathlib import Path
import sys
import time

import graphics
from observe import launch, sync_playwright


def profile(args):
    with graphics.qualification_slot(final_check=graphics.check_sensor_owners):
        graphics.reserve(512 * 1024**2)
        with graphics.first_light_sensor() as sensor:
            result = _profile_in_slot(args, sensor)
    if result is not None:
        print(json.dumps(result))


def _profile_in_slot(args, sensor):
    with sync_playwright() as play:
        browser = launch(play)
        try:
            context = browser.new_context(
                viewport={"width": 1440, "height": 900}, offline=True
            )
            page = context.new_page()
            page.set_default_timeout(7000)
            page.goto(Path("dist/index.html").resolve().as_uri())
            page.wait_for_function("typeof window.ingest === 'function'")
            page.evaluate("d=>window.ingest(d)", sensor.sample())
            page.wait_for_timeout(1000)
            session = browser.new_browser_cdp_session()
            info = session.send("SystemInfo.getProcessInfo")["processInfo"]
            gpu = [item["id"] for item in info if item["type"].lower() == "gpu"]
            if args.trace and len(gpu) != 1:
                raise RuntimeError("No unique browser GPU process")
            next_update = 0
            started = None

            def service():
                nonlocal next_update, started
                now = time.monotonic()
                if started is None:
                    page.evaluate(
                        Path(__file__).with_suffix(".js").read_text(encoding="utf8")
                    )
                    started = now
                if now >= next_update:
                    graphics.check_sensor_owners()
                    page.evaluate("d=>window.ingest(d)", sensor.sample())
                    next_update = now + args.interval_ms / 1000
                page.wait_for_timeout(10)

            if args.trace:
                args.pid = gpu[0]
                args.display = None
                args.render_adapter = None
                args.workload = "First Light 1440x900 offline Chromium"

                def stop_profile():
                    if started is not None:
                        print(json.dumps(page.evaluate("window.forgeProfile()")))

                return graphics.capture_in_slot(args, service, stop_profile)
            else:
                service()
                while time.monotonic() - started < args.seconds:
                    if (graphics.CAPTURES / "STOP").exists():
                        raise InterruptedError()
                    service()
                print(json.dumps(page.evaluate("window.forgeProfile()")))
        finally:
            browser.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--seconds", type=int, choices=range(2, 31), default=5)
    parser.add_argument(
        "--interval-ms", type=int, choices=range(250, 5001, 250), default=1000
    )
    parser.add_argument("--trace", action="store_true")
    parser.add_argument("--v2", action="store_true")
    try:
        profile(parser.parse_args())
    except BlockingIOError:
        sys.exit("Qualification slot occupied")
    except (RuntimeError, InterruptedError) as exc:
        sys.exit(str(exc) or "Cancelled")
