import type { SceneInput } from "../registry.ts";

// Immutable preferences and trace are shared between publications. Compare
// only what gets painted. Avoid retaining snapshots, histories and callbacks.
export function sameStill(a: SceneInput, b: SceneInput) {
  if (
    a.motion !== b.motion ||
    (b.preferences.depthOfField > 0 &&
      (b.selected || b.heart) &&
      a.blurred !== b.blurred) ||
    a.page !== b.page ||
    a.selected !== b.selected ||
    a.sheet !== b.sheet ||
    a.heart !== b.heart ||
    a.journal !== b.journal ||
    a.detailPage !== b.detailPage ||
    a.preferences !== b.preferences ||
    (b.page === 2 && (a.trace !== b.trace || a.channel !== b.channel)) ||
    (b.page === 3 &&
      (a.chapter?.line !== b.chapter?.line ||
        a.chapter?.name !== b.chapter?.name ||
        a.chapter?.stamp !== b.chapter?.stamp))
  )
    return false;
  const x = a.data,
    y = b.data;
  if (x === y) return true;
  // The lectern and workbench hide the relics and the Heart reflection.
  // Only the breeze can move their surrounding foliage in a still frame.
  // Chapter, weather and route changes have already been checked above.
  if (b.page === 3 || b.page === 4)
    return (x.wind ?? 0) === (y.wind ?? 0);
  if (
    x.cpu !== y.cpu ||
    x.gpu !== y.gpu ||
    x.thermal !== y.thermal ||
    x.activity !== y.activity ||
    x.wind !== y.wind ||
    x.warnings.length !== y.warnings.length ||
    x.relics.length !== y.relics.length
  )
    return false;
  return y.relics.every((r, i) => {
    const p = x.relics[i];
    if (
      r.id !== p.id ||
      r.family !== p.family ||
      r.label !== p.label ||
      r.metric.device !== p.metric.device ||
      r.metric.unit !== p.metric.unit ||
      r.metric.source !== p.metric.source ||
      r.metric.name !== p.metric.name ||
      r.reading !== p.reading ||
      r.warning !== p.warning ||
      r.quality !== p.quality ||
      r.level !== p.level ||
      r.incoming !== p.incoming ||
      r.outgoing !== p.outgoing
    )
      return false;
    if (b.page === 2)
      return p.observed === r.observed && p.metric.value === r.metric.value;
    if (r.id !== b.selected) return true;
    if (p.observed !== r.observed) return false;
    if (b.journal) return true;
    const first = (b.detailPage ?? 0) * 4;
    for (let j = first; j < first + 4; ++j) {
      const prev = p.details[j],
        next = r.details[j];
      if (
        prev?.key !== next?.key ||
        prev?.reading !== next?.reading ||
        prev?.metric.name !== next?.metric.name ||
        prev?.metric.quality !== next?.metric.quality
      )
        return false;
    }
    return true;
  });
}

// The frame before a pause, a rate change or a camera cut belongs to a
// different timing window. The first draw seeds the next window.
export function pacingWindow() {
  let cadence: number | undefined;
  const intervals: number[] = [];
  return {
    intervals,
    add(period: number, delta: number, cut: boolean) {
      const reset = cut || delta <= 0 || period !== cadence;
      cadence = period;
      if (reset) intervals.length = 0;
      else if (period > 0) {
        intervals.push(delta);
        if (intervals.length > 90) intervals.shift();
      }
      return reset;
    },
  };
}

// Due is the requested presentation slot, not the time of the last callback.
// A busy GPU keeps its slot. requestAnimationFrame retries the nonblocking
// fence once per refresh, without touching scene state or adding another draw.
export function frameClock() {
  let rate = 0;
  return {
    due: 0,
    ready(now: number) {
      return now >= this.due - 1;
    },
    busy(now: number, software: boolean) {
      if (software) this.due = now + 120;
    },
    step(now: number, period: number, delta: number, software: boolean) {
      const next = this.due + period;
      // Rebase on a new cap, resume or a missed slot. Never send a burst
      // of catch-up frames or accumulate the 1 ms callback tolerance.
      this.due =
        software || !this.due || period !== rate || next <= now + 1
          ? now + period
          : next;
      rate = period;
      // Keep a long stall from skipping the chisel stroke or the camera
      // approach. Telemetry and measured intervals retain real elapsed time.
      const limit = software ? 350 : Math.max(50, 1.25 * period);
      return Math.max(0, Math.min(delta, limit)) / 1000;
    },
  };
}
