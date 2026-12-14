import { useEffect, useMemo, useState } from "react";
import { ChevronLeft, ChevronRight, RefreshCw, X } from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { historical, type EpochPage } from "./stream.ts";
import type { History } from "../contract.ts";
import {
  nativeReading,
  pretty,
  time,
  summary,
  SECOND,
  discontinuous,
  type Reading,
  type Series,
} from "./model.ts";
import { type Session, useBeat } from "./session.ts";

const colors = [
  "#83e4ff",
  "#6ce9bd",
  "#c2a4ff",
  "#ffbf80",
  "#8ba3ff",
  "#ff91c2",
];
export function Plot({
  points,
  start,
  end,
  cursor,
  color = colors[0],
  dots = false,
  stale = Infinity,
}: {
  points: Reading[];
  start: number;
  end: number;
  cursor?: number;
  color?: string;
  dots?: boolean;
  stale?: number;
}) {
  const stats = summary(points);
  if (!stats)
    return <p className="blank">No plottable readings in this window</p>;
  const { low, high } = stats;
  const x = (us: number) => (1000 * (us - start)) / Math.max(1, end - start);
  const y = (v: number) =>
    high === low ? 50 : 91 - 82 * ((v - low) / (high - low));
  let line = "",
    marks = "",
    prior: Reading | undefined;
  for (const p of points) {
    if (p.number == null) {
      prior = undefined;
      continue;
    }
    const pos = x(p.us).toFixed(2) + " " + y(p.number).toFixed(2);
    const jump = !prior || discontinuous(prior, p, stale);
    line += (jump ? "M" : "L") + pos;
    if (dots || jump) marks += "M" + pos + "h0.01";
    prior = p;
  }
  return (
    <div className="scope">
      <svg
        viewBox="0 0 1000 100"
        preserveAspectRatio="none"
        role="img"
        aria-label={
          stats.count + " readings, minimum " + low + ", maximum " + high
        }
      >
        {!dots && (
          <path
            d={line}
            fill="none"
            stroke={color}
            strokeWidth={1.8}
            vectorEffect="non-scaling-stroke"
          />
        )}
        <path
          d={marks}
          stroke={color}
          strokeWidth={4}
          strokeLinecap="round"
          vectorEffect="non-scaling-stroke"
        />
        {cursor != null && (
          <line
            x1={x(cursor)}
            x2={x(cursor)}
            y2={100}
            stroke="white"
            opacity=".75"
            vectorEffect="non-scaling-stroke"
          />
        )}
      </svg>
      <small>{pretty(high)}</small>
      {high !== low && <small>{pretty(low)}</small>}
    </div>
  );
}
type Lane = { points: Reading[]; message?: string };
type Config = {
  keys: string[];
  span: number;
  dots: boolean;
  session: Session;
  remove: (key: string) => void;
};
export function Charts({ keys, span, dots, session, remove }: Config) {
  const book = useBeat(session);
  const [frozen, freeze] = useState<number>();
  const [cursor, setCursor] = useState<number>();
  const [history, show] = useState<Map<string, Lane>>();
  const [retrieval, setRetrieval] = useState(false);
  const duration = span * SECOND;
  const latest = book.live ? Date.now() * 1000 : book.last;
  const end = frozen ?? latest,
    start = end - duration;
  const metricKeys = useMemo(
    () => keys.map((k) => book.channels.get(k)),
    [book, keys, book.catalog],
  );
  useEffect(() => {
    if (!retrieval || frozen == null || !book.live) return;
    let cancelled = false;
    show(undefined);
    async function read() {
      const lanes = new Map<string, Lane>();
      for (const s of metricKeys) {
        if (cancelled) return;
        if (!s) continue;
        if (
          s.provider !== "Phase 1" &&
          s.provider !== "phase1.sentinel" &&
          s.provider !== "Astral Forge UI"
        ) {
          try {
            const page = await invoke<EpochPage>("echo_series", {
              provider: s.provider,
              id: s.id,
              start: Math.floor(start),
              end: Math.floor(end),
            });
            lanes.set(s.key, historical(page, s));
          } catch {
            lanes.set(s.key, {
              points: [],
              message: "Echo history unavailable",
            });
          }
          continue;
        }
        if (s.provider === "Astral Forge UI") {
          lanes.set(s.key, {
            points: [],
            message: "Available in live memory only",
          });
          continue;
        }
        try {
          const data = await invoke<History>("history", {
            id: s.id,
            start: Math.floor(start / 1000),
            end: Math.floor(end / 1000),
          });
          const points = data.points.map((p) => nativeReading(p, s));
          lanes.set(s.key, {
            points,
            message:
              data.damaged || data.truncated
                ? "Partial history · " +
                  data.damaged +
                  " damaged" +
                  (data.truncated ? " · truncated" : "")
                : undefined,
          });
        } catch {
          lanes.set(s.key, { points: [], message: "History unavailable" });
        }
      }
      if (!cancelled) show(lanes);
    }
    void read();
    return () => {
      cancelled = true;
    };
  }, [metricKeys, start, end, retrieval, book, frozen]);
  const at = cursor != null && cursor >= start && cursor <= end ? cursor : end;
  function seek(to: number) {
    freeze(Math.min(latest, to));
    setCursor(undefined);
    setRetrieval(book.live);
  }
  const stamp = (us: number) =>
    new Date(us / 1000).toLocaleString(undefined, {
      dateStyle: "short",
      timeStyle: "medium",
    }) +
    " · " +
    (Math.floor(us) % SECOND) +
    " µs";
  return (
    <div className="comparison">
      <div className="row">
        <h2>
          {!book.live
            ? "Recording"
            : retrieval
              ? "Committed history"
              : frozen
                ? "Frozen window"
                : "Live comparison"}
        </h2>
        {book.live && (
          <button
            onClick={() => {
              freeze(undefined);
              setCursor(undefined);
              setRetrieval(false);
            }}
            aria-pressed={frozen == null}
          >
            Live
          </button>
        )}
        {book.live && (
          <button onClick={() => seek(latest)}>
            <RefreshCw />
            History
          </button>
        )}
        <button
          aria-label="Earlier window"
          disabled={!book.live && start <= book.first}
          onClick={() => seek(end - duration)}
        >
          <ChevronLeft />
        </button>
        <button
          aria-label="Later window"
          disabled={end >= latest}
          onClick={() => seek(end + duration)}
        >
          <ChevronRight />
        </button>
        <small>{stamp(at)}</small>
      </div>
      {!keys.length ? (
        <p>Use the plus beside a metric in Catalog to start a comparison.</p>
      ) : (
        <>
          <div className="ticks">
            <span>{time(start)}</span>
            <span>Local time · independent scales</span>
            <span>{time(end)}</span>
          </div>
          <input
            className="scrub"
            type="range"
            aria-label="Comparison time"
            min={0}
            max={duration}
            step={1000}
            value={at - start}
            onChange={(e) => {
              freeze(end);
              setCursor(start + Number(e.target.value));
            }}
          />
          {metricKeys.map((s, i) => {
            const lane = retrieval ? history?.get(keys[i]) : undefined;
            const points = (
              retrieval ? (lane?.points ?? []) : (s?.points ?? [])
            ).filter((p) => p.us >= start && p.us <= end);
            const nearest = points.reduce<Reading | undefined>(
              (a, p) =>
                !a || Math.abs(p.us - at) < Math.abs(a.us - at) ? p : a,
              undefined,
            );
            const point =
              nearest && s && Math.abs(nearest.us - at) < s.stale
                ? nearest
                : undefined;
            return (
              <div className="lane" key={keys[i]}>
                <div className="row">
                  <strong style={{ color: colors[i] }}>
                    {s?.name ?? "Metric absent"}
                  </strong>
                  <small>
                    {s?.label} · {s?.unit} · {s?.source}
                  </small>
                  <button
                    aria-label={"Remove " + (s?.name ?? "metric")}
                    onClick={() => remove(keys[i])}
                  >
                    <X />
                  </button>
                </div>
                {lane?.message && <p role="alert">{lane.message}</p>}
                {retrieval && !history ? (
                  <p>Reading history…</p>
                ) : (
                  <>
                    <div
                      onPointerDown={(e) => {
                        const r = e.currentTarget.getBoundingClientRect();
                        freeze(end);
                        setCursor(
                          start + (duration * (e.clientX - r.left)) / r.width,
                        );
                      }}
                    >
                      <Plot
                        {...{ points, start, end, dots }}
                        cursor={at}
                        color={colors[i]}
                        stale={s?.stale}
                      />
                    </div>
                    <small>
                      Nearest sample ·{" "}
                      {point
                        ? time(point.us) +
                          " · " +
                          (point.us % SECOND) +
                          " µs" +
                          " · " +
                          point.quality +
                          " · " +
                          point.exact +
                          " " +
                          s?.unit
                        : "—"}{" "}
                      · {points.length} samples
                    </small>
                  </>
                )}
              </div>
            );
          })}
        </>
      )}
    </div>
  );
}
