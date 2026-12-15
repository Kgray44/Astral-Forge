import type { SceneInput } from "../registry.ts";

// Immutable preferences and trace are shared between publications. Compare
// only what gets painted. Avoid retaining snapshots, histories and callbacks.
export function sameStill(a: SceneInput, b: SceneInput) {
  if (
    a.motion !== b.motion ||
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
