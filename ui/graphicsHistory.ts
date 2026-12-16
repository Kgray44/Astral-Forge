import type { History, Metric } from "./contract.ts";
import { historical, liveClock, type EpochPage } from "./explorer/stream.ts";
import type { GraphicsLane } from "./graphics.ts";

type HistoryWindow = {
  id: string;
  start: number;
  end: number;
  // Core history can include several runs. Graphics must match the live clock.
  run?: string;
  key?: string;
};

export type CommittedWindow = HistoryWindow & {
  data: History & { message?: string };
  index: number;
};

// Keep one immutable Echo result and its cursor. Losing the live projection
// may leave that result readable, but cannot authorize another query.
export function retainedWindow(
  saved: CommittedWindow | undefined,
  target: HistoryWindow,
) {
  if (!saved || saved.id !== target.id || saved.start !== target.start ||
      saved.end !== target.end || saved.run !== target.run) return;
  if (target.run === undefined)
    return saved.key === undefined && target.key === undefined ? saved : undefined;
  if (!target.run || !saved.key || (target.key != null && saved.key !== target.key)) return;
  return saved;
}

// The short Core names are display aliases. Echo stores these samples under
// their original provider, descriptor and clock domain, including gaps.
export function graphicsQuery(lane: GraphicsLane | undefined, run: string) {
  if (!lane) return;
  const series = { ...lane.series };
  const clock = liveClock(series, run);
  if (!clock) return;
  const { divisor } = lane;
  // Coverage describes only the latest engine sample. This Echo query does
  // not include the companion completeness channel for historical samples.
  const metric = lane.metric.source === "Windows DXCore"
    ? { ...lane.metric, name: lane.metric.name.replace(/ · partial coverage$/, "") }
    : lane.metric;
  const identity = series.raw as {provider_version:string; descriptor:unknown};
  // One-shot providers reconnect each visit. Generations change even when
  // the stored descriptor, device and subscription are identical.
  return {
    key: JSON.stringify([clock, series.key, series.canonical, identity.provider_version,
      identity.descriptor, divisor, metric.device, metric.name, metric.unit,
      metric.source, metric.quality]),
    provider: series.provider, id: series.id,
    project(page: EpochPage): History & {message?: string} {
      const {points, message} = historical(page, series, run);
      return {
        damaged: 0, truncated: page.truncated, message,
        points: points.map(p => {
          const valid = p.quality === "Good" && p.number != null && Number.isFinite(p.number) &&
            p.number >= 0 && (metric.unit !== "°C" || (p.number > 0 && p.number / divisor <= 150)) &&
            (metric.unit !== "W" || (p.number > 0 && p.number < 0xffffffff)) &&
            (metric.unit !== "%" || p.number <= 100);
          const quality: Metric["quality"] = valid ? metric.quality :
            p.quality === "Unsupported" || p.quality === "Denied" ||
            p.quality === "Stale" || p.quality === "Reset" ? p.quality : "Missing";
          return {utc:p.us / 1000, run:p.run, seq:p.seq, gap:p.gap,
            metric:{...metric, quality, value:valid ? p.number! / divisor : null}};
        }),
      };
    },
  };
}
