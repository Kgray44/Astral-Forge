"""Render only the offline, synthetic System Core. No desktop or sensors."""
from pathlib import Path

from explorer_check import graphics_fixture, sync_playwright, transport


def verify(browser, index, center, output):
    with browser.new_context(
        offline=True, viewport={"width": 1440, "height": 900},
        reduced_motion="no-preference",
    ) as ctx:
        page = ctx.new_page()
        page.set_default_timeout(15000)
        page.on("console", lambda msg: print(msg.text[:1200]) if msg.type in ("warning", "error") else None)
        page.on("pageerror", lambda error: print(str(error)[:800]))
        page.add_init_script(transport + graphics_fixture + f"""
          localStorage.setItem('ignition.preference','Instant');
          localStorage.setItem('ignition.centerpiece','{center}');
          localStorage.setItem('ignition.depth','spatial');
        """)
        page.add_init_script("""{
          const proto = WebGL2RenderingContext.prototype;
          const draw = proto.drawArrays;
          window.orbitDraws = {deck:0, globe:0};
          proto.drawArrays = function(...args) {
            if (this.canvas.matches('.world')) window.orbitDraws.globe++;
            if (this.canvas.matches('.consoleGlass')) window.orbitDraws.deck++;
            return draw.apply(this, args);
          };
        }""")
        page.goto(index)
        deck = page.locator(".platform .consoleGlass[data-ready]")
        deck.wait_for()
        page.evaluate("document.fonts.ready")
        page.wait_for_timeout(1300)
        page.screenshot(path=output / f"{center}.png")
        if center == "starforge":
            page.locator(".barrel[data-ready]").wait_for()
        if center == "globe":
            surface = page.locator(".world[data-ready]")
            surface.wait_for()
            rect = surface.bounding_box()
            x, y = rect["x"] + rect["width"]/2, rect["y"] + rect["height"]/2
            count = page.evaluate("window.orbitDraws.deck")
            page.mouse.move(x, y)
            page.mouse.down()
            page.mouse.move(x + 85, y + 35, steps=5)
            assert page.locator(".shell[data-grabbed]").count() == 1
            page.mouse.up()
            assert not page.locator(".shell[data-grabbed]").count()
            assert page.evaluate("window.orbitDraws.deck") == count > 0
            page.set_viewport_size({"width": 1152, "height": 720})
            page.wait_for_timeout(650)
            page.screenshot(path=output / "compact.png")
            surface.evaluate("(c) => c.getContext('webgl2').getExtension('WEBGL_lose_context').loseContext()")
            surface.wait_for(state="detached")
            assert page.locator(".meridian").evaluate("el=>getComputedStyle(el).opacity==='1'")
            stopped = page.evaluate("window.orbitDraws.globe")
            page.wait_for_timeout(250)
            assert page.evaluate("window.orbitDraws.globe") == stopped > 1
        deck.evaluate("(c) => c.getContext('webgl2').getExtension('WEBGL_lose_context').loseContext()")
        deck.wait_for(state="detached")
        assert page.locator(".platform > svg").evaluate("el=>getComputedStyle(el).opacity==='1'")
        assert page.locator(".space .node").count() == 8
        print("Shader and fallback verified", center, flush=True)


if __name__ == "__main__":
    # Public bundle only. Never upload licensed plates, desktop captures or real readings.
    root = Path("dist/native")
    assert not (root / "Approach.png").exists()
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel="chrome", args=["--enable-unsafe-swiftshader"])
        try:
            for mode in ("globe", "starforge"):
                verify(browser, (root / "index.html").resolve().as_uri(), mode, Path("captures/materials"))
        finally:
            browser.close()
