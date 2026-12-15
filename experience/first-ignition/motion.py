"""Frame-to-frame luminance, temporal outliers and duplicate detection."""

from render import ff, out, sp, sys
import numpy as np

path = out / sys.argv[1]
fps = int(sys.argv[2])
p = sp.Popen(
    [
        ff,
        "-v",
        "error",
        "-xerror",
        "-i",
        str(path),
        "-vf",
        "scale=320:180",
        "-pix_fmt",
        "gray",
        "-f",
        "rawvideo",
        "-",
    ],
    stdout=sp.PIPE,
)
last = None
diff = []
luma = []
while frame := p.stdout.read(320 * 180):
    cur = np.frombuffer(frame, np.uint8).astype(float)
    luma.append(cur.mean())
    if last is not None:
        diff.append(np.abs(cur - last).mean())
    last = cur
assert p.wait() == 0
print(
    path.name,
    len(luma),
    "frames, mean luma range",
    round(min(luma), 2),
    round(max(luma), 2),
    "unchanged",
    sum(x == 0 for x in diff),
)
print("p50/95/99/100 delta", np.round(np.percentile(diff, [50, 95, 99, 100]), 3))
print(
    "largest motion",
    [
        (round((int(i) + 1) / fps, 3), round(float(diff[i]), 2))
        for i in np.argsort(diff)[-10:]
    ],
)
print(
    "brightest changes",
    [
        (round((int(i) + 1) / fps, 3), round(float(np.diff(luma)[i]), 2))
        for i in np.argsort(np.abs(np.diff(luma)))[-6:]
    ],
)
assert len(luma) == round(12.4 * fps)
