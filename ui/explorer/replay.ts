import { requireValid as check, type Reading, type Series } from "./model.ts";
import { anchor, type Batch, type Catalog } from "./sentinel.ts";
import { historyForSession, liveClock, type EpochPage } from "./stream.ts";

// Ordered pins determine which queries to issue. Catalog updates on unrelated
// providers and fresh values from the same clock must not restart a read.
export function historyKey(
  pins: (Series | undefined)[],
  activeRun: string,
  prior: boolean,
) {
  const definitions = pins.map((s) => {
    if (!s) return null;
    if (s.provider === "Phase 1" || s.provider === "Astral Forge UI")
      return [s.key, s.provider, s.device, s.unit, s.source];
    const raw = s.raw as {
      provider_version: string;
      device: Catalog["devices"][number];
      descriptor: Catalog["metrics"][number];
    };
    return [
      s.key,
      s.provider,
      raw.provider_version,
      anchor(raw.device),
      raw.descriptor,
      prior ? null : liveClock(s, activeRun),
    ];
  });
  return JSON.stringify([activeRun, prior, definitions]);
}

export type PriorLane = {
  boot: string;
  run: string;
  last: number;
  points: Reading[];
  message?: string;
};

// Only the committed raw projection is eligible. Never infer a session from
// a timestamp, a label, an empty live subscription or the last row in a page.
export function priorLanes(page: EpochPage, series: Series, activeRun: string) {
  check(activeRun && page.truncated === false && page.epochs.length <= 64);
  const lanes = new Map<string, PriorLane>();
  const seen = new Set<string>();
  let frames = 0;
  for (const epoch of page.epochs) {
    const { catalog, batches } = epoch;
    if (!batches.length) continue;
    frames += batches.length;
    const { boot, run } = batches[0].stamp;
    check(
      frames <= 512 &&
        catalog.provider === series.provider &&
        catalog.metrics.length === 1 &&
        catalog.metrics[0].id === series.id &&
        catalog.devices.length === 1 &&
        batches.every(
          (b) =>
            b.stamp.boot === boot &&
            b.stamp.run === run &&
            b.provider === catalog.provider &&
            b.generation === catalog.generation &&
            b.samples.length === 1 &&
            b.samples[0].id === series.id,
        ),
    );
    if (run === activeRun) continue;
    // Explicitly bind one homogeneous recorded clock domain. Keep
    // the pinned definition, anchor and provider-version checks unchanged.
    const result = historyForSession(
      { epochs: [epoch], truncated: false },
      series,
      { boot, run },
    );
    const key = JSON.stringify([boot, run]);
    const lane: PriorLane = lanes.get(key) ?? { boot, run, last: 0, points: [] };
    if (result.message) lane.message = result.message;
    for (const point of result.points) {
      const id = JSON.stringify([key, catalog.generation, point.seq]);
      check(!seen.has(id), "Duplicate Echo observation");
      seen.add(id);
      const raw = point.raw as { stamp: Batch["stamp"] };
      lane.last = Math.max(lane.last, raw.stamp.utc_us);
      // Keep the generation of this observation, even across catalog changes.
      point.raw = { ...raw, generation: catalog.generation };
      lane.points.push(point);
    }
    lanes.set(key, lane);
  }
  return lanes;
}

// On demand only. Preserve the raw gap flag (distinct from a chart break),
// source precision and both receipt clocks for a local readback comparison.
export function sampleDetails(s: Series, p: Reading) {
  const source = s.raw as {
    provider_version: string;
    generation: number;
    device: Catalog["devices"][number];
    descriptor: Catalog["metrics"][number];
  };
  const raw = p.raw as {
    sample: Batch["samples"][number];
    stamp: Batch["stamp"];
    gap: boolean;
    generation?: number;
  };
  return {
    provider: s.provider,
    provider_version: source.provider_version,
    device: anchor(source.device),
    descriptor: source.descriptor,
    generation: raw.generation ?? source.generation,
    sequence: p.seq,
    stamp: raw.stamp,
    gap: raw.gap,
    sample: raw.sample,
  };
}
