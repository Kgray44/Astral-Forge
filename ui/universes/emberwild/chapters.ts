import type { Metric, Point } from "../../contract.ts";

// Work strictly inside one bounded Echo query. A window can begin halfway
// through a run. Its first sample does not prove a session began there.
export function recordedWarning(key: string, m?: Metric | null) {
  const n = m?.value;
  return key === "throttle" &&
    m?.source === "Windows PDH" &&
    m.device.startsWith("zone.") &&
    m.unit === "mask" &&
    (m.quality === "Measured" || m.quality === "Derived") &&
    n != null &&
    Number.isSafeInteger(n) &&
    n > 0 &&
    n < 0xffffffff
    ? "Unmapped Windows zone · throttle flags " + n
    : "";
}

export function chapterIndex(points: Point[], key: string) {
  const starts = new Map<Point["run"], number>();
  const events: { index: number; description: string }[] = [];
  for (const [i, point] of points.entries()) {
    if (!starts.has(point.run)) starts.set(point.run, i);
    const before = points[i - 1],
      m = point.metric,
      old = before?.metric;
    const notes: string[] = [];
    if (before && before.run !== point.run) notes.push("Run change");
    if (point.gap) notes.push("Gap marker");
    else if (before && before.run === point.run && point.seq !== before.seq + 1)
      notes.push("Sequence break");
    if (
      m &&
      old &&
      (m.device !== old.device ||
        m.name !== old.name ||
        m.source !== old.source ||
        m.unit !== old.unit)
    )
      notes.push("Source or device change");
    if (
      before &&
      (m?.quality !== old?.quality ||
        (m?.value == null) !== (old?.value == null))
    )
      notes.push(
        m?.value == null
          ? "Reading unavailable · " + (m?.quality ?? "Missing")
          : m.quality,
      );
    const warning = recordedWarning(key, m);
    if (
      warning &&
      (warning !== recordedWarning(key, old) ||
        m?.device !== old?.device ||
        point.gap ||
        point.run !== before?.run)
    )
      notes.push(warning);
    if (notes.length) events.push({ index: i, description: notes.join(" · ") });
  }
  return { starts, events };
}

export type Reference = { key: string; point: Point };

export function comparePoint(ref: Reference, key: string, point: Point) {
  const a = ref.point.metric,
    b = point.metric;
  if (
    key !== ref.key ||
    a?.value == null ||
    b?.value == null ||
    !Number.isFinite(a.value) ||
    !Number.isFinite(b.value) ||
    a.name !== b.name ||
    a.source !== b.source ||
    a.device !== b.device ||
    a.unit !== b.unit ||
    a.quality !== b.quality ||
    !["Measured", "Derived", "Estimated"].includes(a.quality) ||
    ["mask", "Boolean"].includes(a.unit)
  )
    return null;
  const delta = b.value - a.value;
  if (!Number.isFinite(delta)) return null;
  const unit = a.unit === "%" ? "percentage points" : a.unit;
  return (delta > 0 ? "+" : "") + Number(delta.toPrecision(6)) + " " + unit;
}
