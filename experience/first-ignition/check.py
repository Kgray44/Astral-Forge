"""Offscreen preview acceptance. Does not attach to any desktop window or device."""

from render import available, reserve, sync_playwright, here, flags, out


def until(page, expression):
    for i in range(160):
        if page.evaluate(expression):
            return
        page.wait_for_timeout(75)
    raise TimeoutError(expression)


def ready(page):
    page.wait_for_selector(".core", timeout=25000)


def shots(page, name):
    page.screenshot(path=out / (name + ".png"))


def test():
    available()
    reserve()
    with sync_playwright() as p:
        b = p.chromium.launch(channel="chromium", headless=True, args=flags)
        page = b.new_page(viewport={"width": 1440, "height": 810})
        page.set_default_timeout(5000)
        errors = []
        page.on("pageerror", lambda err: errors.append(str(err)))
        page.on(
            "console",
            lambda msg: errors.append(msg.text[:350]) if msg.type == "error" else None,
        )
        page.goto((here / "dist/index.html").as_uri())
        until(page, "window.presentation?.count>3")
        print(page.locator("body").aria_snapshot(), flush=True)
        page.get_by_label("Pause").click()
        count = page.evaluate("presentation.count")
        page.wait_for_timeout(250)
        assert page.evaluate("presentation.count") == count
        page.get_by_label("Resume").click()
        until(page, "presentation.count>65")
        shots(page, "Movie")
        page.get_by_role("button", name="Skip").click()
        ready(page)
        page.wait_for_timeout(1150)
        print(
            page.locator("body").aria_snapshot(),
            page.evaluate("presentation"),
            flush=True,
        )
        shots(page, "Skip")
        assert page.locator("canvas.movie").count() == 0
        page.get_by_role("button", name="Graphics Available", exact=True).click()
        page.locator("article select").select_option("unavailable")
        assert "Unavailable" in page.locator("button.node").nth(1).inner_text()
        page.get_by_label("Close details").click()
        page.get_by_role("button", name="Disconnect").click()
        assert "Stale" in page.locator("button.node").first.inner_text()
        page.get_by_text("Reconnect", exact=True).first.click()
        ready(page)
        assert "Unavailable" in page.locator("button.node").nth(1).inner_text()
        page.get_by_role("button", name="Replay First Ignition").click()
        until(page, "presentation.count>2")
        page.keyboard.press("Escape")
        ready(page)
        assert "Unavailable" in page.locator("button.node").nth(1).inner_text()
        for mode in ["Awakening", "Performance", "Reduced motion", "Instant"]:
            page.get_by_label("Startup settings").click()
            page.locator("aside select").select_option(label=mode)
            page.get_by_text("Preview startup").click()
            ready(page)
            assert page.evaluate("presentation.mode") == mode
            print(page.evaluate("presentation"), flush=True)
        page.set_viewport_size({"width": 390, "height": 844})
        shots(page, "Pocket")
        page.emulate_media(reduced_motion="reduce")
        until(page, 'presentation.mode==="Instant" || !!presentation.finished')
        page.wait_for_timeout(600)
        assert page.locator(".movie,.galaxy").count() == 0
        page.reload()
        ready(page)
        assert page.evaluate("presentation.mode") == "Instant"
        assert not errors, errors
        b.close()
        print("Preview journeys passed")


if __name__ == "__main__":
    test()
