"""A real-time UI reference recording of the private standalone build."""

from render import out, here, flags, sync_playwright, reserve, available, sp, ff
from check import ready

reserve()
available()
with sync_playwright() as p:
    b = p.chromium.launch(
        channel="chromium", headless=True, args=flags + ["--mute-audio"]
    )
    size = {"width": 1440, "height": 810}
    ctx = b.new_context(
        viewport=size, record_video_dir=out / "captures", record_video_size=size
    )
    page = ctx.new_page()
    clip = page.video
    page.goto((here / "dist/index.html").as_uri())
    ready(page)
    page.wait_for_timeout(1650)
    page.get_by_role("button", name="CPU Available").click()
    page.wait_for_timeout(950)
    page.locator("article select").select_option("stale")
    page.wait_for_timeout(900)
    page.get_by_label("Close details").click()
    page.wait_for_timeout(550)
    ctx.close()
    b.close()
    sp.run(
        [
            ff,
            "-v",
            "error",
            "-y",
            "-i",
            str(clip.path()),
            "-c:v",
            "h264_nvenc",
            "-cq",
            "16",
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
            str(out / "Walkthrough.mp4"),
        ],
        check=True,
    )
