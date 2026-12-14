"""High DPI and explicit, isolated failure fixture. Never part of the live feed."""

from observe import connect, launch, sync_playwright, output, feed
from machine_lease import qualification_lease
from sensors import reference_sensor
import time

with qualification_lease(), reference_sensor() as sensor, sync_playwright() as play:
    browser = launch(play)
    context = browser.new_context(
        viewport=dict(width=1280, height=800), device_scale_factor=2, offline=True
    )
    page = context.new_page()
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    connect(page)
    feed(page, sensor, 3)
    output.mkdir(exist_ok=True, parents=True)
    page.screenshot(path=output / "dpi.png", full_page=True)
    assert page.evaluate(
        "devicePixelRatio===2 && document.documentElement.scrollWidth<=innerWidth"
    )
    assert page.evaluate("""() => {
      const nodes=Array.from(document.querySelectorAll('.node'),e=>e.getBoundingClientRect())
      return nodes.every((a,i)=>nodes.slice(i+1).every(b=>
        a.right<=b.left||b.right<=a.left||a.bottom<=b.top||b.bottom<=a.top))
    }""")
    for name in ["Pause motion", "Resume motion"]:
        page.get_by_role("button", name=name).click(timeout=3000)
        page.wait_for_timeout(400)
        if name.startswith("Pause"):
            assert not page.locator("canvas").count()
    page.reload()
    page.wait_for_function('typeof window.ingest==="function"')
    page.evaluate(
        """t=>{
      const banner=document.createElement('div')
      banner.innerText='TEST FIXTURE • MISSING SENSORS'
      banner.style='background:#ffca72;color:#101624;text-align:center'
      document.body.prepend(banner)
      ingest({t,age:0})
    }""",
        time.time(),
    )
    page.wait_for_timeout(500)
    assert "Unavailable" in page.locator("aside").inner_text()
    assert page.locator(".node").count() == 8
    for node in page.locator(".node").all():
        assert "N/A" in node.inner_text()
    assert not errors, errors
    print("High DPI, controls and missing sensor fixture passed")
    browser.close()
