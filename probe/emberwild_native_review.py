"""Regular public desktop, exclusively on a disposable hosted Windows worker.

This is a visual verification run, separate from the timed trials. Save only
the app's own woodland viewport. No OS capture, inspector, catalog or traces.
"""

import hashlib
import os
from pathlib import Path
import time

from machine_lease import qualification_lease
from native_check import button, connect, finish, launch, sync_playwright


def review(page, out):
    errors = []
    page.on("pageerror", lambda _: errors.append("WebView error"))
    page.set_default_timeout(20000)
    page.wait_for_selector(".native .status .on", timeout=34000)
    page.wait_for_selector(".approachVeil", state="detached")
    button(page, "Presentation universe").click()
    page.locator('[data-universe-option="emberwild"]').click()
    page.wait_for_selector(".ew-canvas canvas[data-frame],.ew-failure")
    enable = page.locator("[data-enable-software]")
    if enable.count():
        assert page.locator(".ew-index button").count()
        assert not page.locator(".ew-canvas canvas[data-frame]").count()
        print("Verified automatic Folio. Opting into CPU rendering for this run.")
        enable.click()
        enable.wait_for(state="detached")
        page.wait_for_selector(".ew-canvas canvas[data-frame],.ew-failure")
    if page.locator(".ew-failure").count():
        assert page.locator(".ew-index button").count()
        assert (
            page.locator(".ew-failure")
            .inner_text()
            .startswith("WebGL 2 or scene resources unavailable")
        )
        print("No hosted WebGL context. Verified Folio, no woodland capture.")
        return
    stage = page.locator(".ew-view")
    cdp = page.context.new_cdp_session(page)

    def capture(name):
        page.wait_for_timeout(1550)
        assert page.locator(".native .status .on").count()
        assert page.locator(".ew-canvas canvas[data-frame]").count()
        assert not page.locator(".ew-index, .ew-ledger, dialog[open]").count()
        assert not page.get_by_label("Inspect artifact").input_value()
        # No operator content or device names in the closed selector.
        assert stage.evaluate("""el => {
          const rect = el.getBoundingClientRect();
          return rect.width > 0 && rect.width <= 1920 && rect.height > 0
            && rect.height <= 1200 && rect.bottom <= innerHeight + 1
            && !el.querySelector('input, textarea, [contenteditable]');
        }""")
        image = stage.screenshot(type="jpeg", quality=94)
        assert 8192 < len(image) < 4 * 1024**2
        (out / (name + ".jpg")).write_bytes(image)
        print(name, len(image), hashlib.sha256(image).hexdigest(), flush=True)

    assert page.get_by_label("Quality", exact=True).input_value() == "Balanced"
    initial = page.evaluate(
        "async()=> (await window.__TAURI_INTERNALS__.invoke('snapshot')).latest.seq"
    )
    for scale in (1, 1.25):
        cdp.send(
            "Emulation.setDeviceMetricsOverride",
            dict(width=1280, height=800, deviceScaleFactor=scale, mobile=False),
        )
        capture("native" if scale == 1 else "native-125")
    button(page, "Heart of the Forge").click()
    capture("native-heart")
    button(page, "Show artifacts").click()
    button(page, "Archive").click()
    capture("native-archive")
    page.get_by_label("Inspect artifact").select_option("memory")
    page.locator(".ew-ledger strong").wait_for()
    deadline = time.monotonic() + 12
    while time.monotonic() < deadline:
        if page.evaluate(
            """async start => {
            const b = (await window.__TAURI_INTERNALS__.invoke('snapshot')).latest;
            const m = b.metrics.memory, ledger = document.querySelector('.ew-ledger');
            return b.seq > start && m.value != null
              && ledger?.textContent.includes(new Date(b.utc).toISOString())
              && ledger.querySelector('strong').textContent === m.value + ' ' + m.unit;
        }""",
            initial,
        ):
            print("Regular desktop matched live memory, timestamp and units")
            break
        page.wait_for_timeout(280)
    else:
        raise AssertionError("No live memory match in regular desktop")
    assert not errors


def run():
    if (
        os.getenv("GITHUB_ACTIONS") != "true"
        or os.getenv("ASTRAL_RUNNER_KIND") != "github-hosted"
    ):
        raise RuntimeError("Disposable Windows worker required")
    folder = Path("native/target/debug")
    prefix = Path(os.environ["RUNNER_TEMP"]) / "af-regular-view"
    prefix.mkdir()
    out = Path("captures/regular")
    out.mkdir(parents=True)
    with qualification_lease(), sync_playwright() as play:
        app, port = launch(folder, prefix)
        try:
            review(connect(play, port), out)
        finally:
            finish(app)


if __name__ == "__main__":
    run()
