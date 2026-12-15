import { useEffect, useMemo, useState } from "react";
import {
  chapterIndex,
  comparePoint,
  recordedWarning,
  type Reference,
} from "./universes/emberwild/chapters";
import { graphicsQuery } from "./graphicsHistory";
import type { GraphicsLane } from "./graphics";
import type { EpochPage } from "./explorer/stream";
import { invoke } from "@tauri-apps/api/core";
import { ChevronLeft, ChevronRight, RefreshCw } from "lucide-react";
import {
  historyLane,
  segments,
  type Metric,
  type History,
  type Point,
} from "./contract";

const time = (t: number) => new Date(t).toLocaleTimeString();
export function Archive({
  metrics,
  id,
  select,
  graphicsMode,
  lanes,
  activeRun,
  annotate,
  chronicle = false,
}: {
  chronicle?: boolean;
  annotate?: (entry?: { name: string; line: string; stamp: string }) => void;
  graphicsMode: boolean;
  lanes?: Record<string, GraphicsLane>;
  activeRun: string;
  metrics: Record<string, Metric>;
  id: string;
  select: (k: string) => void;
}) {
  const [end, seek] = useState(Date.now);
  const [span, setSpan] = useState(60000);
  const [data, set] = useState<History & { message?: string }>();
  const query = graphicsMode
    ? graphicsQuery(lanes?.[id], activeRun)
    : undefined;
  const graphics =
    graphicsMode &&
    (!!query ||
      /^(gpu|igpu|gpuWatts|temp|kmtTemp|vram|shared|committed|graphics|memoryClock|vtotal|integrated\..+)$/.test(
        id,
      ));
  const options = { ...metrics };
  if (graphicsMode) {
    for (const [key, m] of Object.entries(options))
      if (m.source === "NVIDIA NVML" && !lanes?.[key]) delete options[key];
  }
  if (lanes?.gpuWatts) options.gpuWatts = lanes.gpuWatts.metric;
  const [error, fail] = useState("");
  const [index, scrub] = useState(0);
  const [reference, pin] = useState<Reference>();
  const start = end - span;
  useEffect(() => {
    let valid = true;
    set(undefined);
    fail("");
    if (graphics && !query) return;
    const request = query
      ? invoke<EpochPage>("echo_series", {
          provider: query.provider,
          id: query.id,
          start: start * 1000,
          end: end * 1000,
        }).then(query.project)
      : invoke<History>("history", { id, start, end });
    request.then(
      (h) => {
        if (valid) {
          set(h);
          scrub(Math.max(0, h.points.length - 1));
        }
      },
      (e) => {
        if (valid) fail(String(e));
      },
    );
    return () => {
      valid = false;
    };
  }, [start, end, id, graphics, query?.key]);
  const points = data?.points ?? [];
  const current = points[index];
  useEffect(() => {
    annotate?.(
      current
        ? {
            name: current.metric?.name ?? id,
            line:
              current.metric?.value != null
                ? current.metric.value +
                  " " +
                  current.metric.unit +
                  " · " +
                  current.metric.quality
                : (current.metric?.quality ?? "Missing"),
            stamp: new Date(current.utc).toISOString(),
          }
        : undefined,
    );
    return () => annotate?.();
  }, [annotate, current]);
  const { lane, metric, excluded } = historyLane(points, index, options[id]);
  const values = lane.flatMap((p) =>
    p.metric?.value == null ? [] : [p.metric.value],
  );
  const high = Math.max(1, ...values),
    low = Math.min(0, ...values);
  const x = (p: Point) => 6 + (988 * (p.utc - start)) / span;
  const y = (p: Point) =>
    212 - (198 * ((p.metric?.value ?? 0) - low)) / (high - low);
  const local = new Date(end - new Date(end).getTimezoneOffset() * 60000)
    .toISOString()
    .slice(0, 16);
  return (
    <div className="signals archive">
      <div className="options">
        <select
          aria-label="Historical signal"
          value={id}
          onChange={(e) => select(e.target.value)}
        >
          {!options[id] && <option value={id}>{id} · waiting</option>}
          {Object.entries(options).map(([key, m]) => (
            <option key={key} value={key}>
              {m.name} · {m.device}
            </option>
          ))}
        </select>
        <select
          aria-label="Time range"
          value={span}
          onChange={(e) => setSpan(+e.target.value)}
        >
          {[30, 60, 120, 300].map((s) => (
            <option key={s} value={s * 1000}>
              {s < 60 ? s + " seconds" : s / 60 + " min"}
            </option>
          ))}
        </select>
        <button aria-label="Previous range" onClick={() => seek(end - span)}>
          <ChevronLeft />
        </button>
        <input
          type="datetime-local"
          aria-label="Range ending at local time"
          value={local}
          onChange={(e) => {
            const t = Date.parse(e.target.value);
            if (Number.isFinite(t) && t > span) seek(Math.min(Date.now(), t));
          }}
        />
        <button
          aria-label="Next range"
          onClick={() => seek(Math.min(Date.now(), end + span))}
        >
          <ChevronRight />
        </button>
        <button onClick={() => seek(Date.now())}>
          <RefreshCw />
          Latest
        </button>
      </div>
      <label>
        {graphics ? "Current Graphics session" : "Historical"} ·{" "}
        {new Date(end).toLocaleDateString()} · Local time
      </label>
      <h2>
        {metric?.name} <small>{metric?.unit}</small>
      </h2>
      {data?.message && <p role="status">{data.message}</p>}
      {graphics && !query ? (
        <p>Waiting for a current Graphics reading to identify the device.</p>
      ) : error ? (
        <p role="alert">{error}</p>
      ) : !data ? (
        <p>Reading local history…</p>
      ) : !points.length ? (
        <p>
          No committed samples in this window. Choose an earlier range or
          refresh after five seconds.
        </p>
      ) : (
        <>
          <div className="graph">
            <svg
              viewBox="0 0 1000 220"
              preserveAspectRatio="none"
              className="trace"
              aria-label="Time series with breaks at gaps"
            >
              {segments(lane).map((group, i) => (
                <g key={i}>
                  <polyline
                    points={group.map((p) => [x(p), y(p)].join(",")).join(" ")}
                    stroke="var(--ice)"
                    strokeWidth="2"
                    fill="none"
                  />
                  {group.length === 1 && (
                    <circle
                      cx={x(group[0])}
                      cy={y(group[0])}
                      r={4}
                      fill="white"
                    />
                  )}
                </g>
              ))}
              {current && (
                <line
                  x1={x(current)}
                  x2={x(current)}
                  y2={220}
                  stroke={chronicle ? "#ffbb57" : "#bca5ff"}
                  strokeWidth={2}
                />
              )}
            </svg>
          </div>
          <div className="ticks">
            <span>{time(start)}</span>
            <span>
              {values.length} readings · min{" "}
              {values.length ? Math.min(...values).toFixed(3) : "—"} · peak{" "}
              {values.length
                ? high === 1
                  ? Math.max(...values).toFixed(3)
                  : high.toFixed(3)
                : "—"}
            </span>
            <span>{time(end)}</span>
          </div>
          <input
            aria-label="Inspect recorded sample"
            type="range"
            min="0"
            max={points.length - 1}
            value={index}
            onChange={(e) => scrub(+e.target.value)}
          />
          {chronicle && current && (
            <Chapters {...{ id, points, index, scrub, reference, pin }} />
          )}
          {current && (
            <div className="stat">
              <span>
                {time(current.utc)} · {current.metric?.quality ?? "Missing"} ·{" "}
                {current.metric?.source}
              </span>
              <b>
                {current.metric?.value ?? "—"} {current.metric?.unit}
              </b>
            </div>
          )}
          <p>
            Arrows step through recorded samples. Breaks mark missing readings,
            device changes or collection gaps.
          </p>
          {excluded > 0 && (
            <p role="status">
              Showing {metric?.device} · {metric?.source}. The chart excludes{" "}
              {excluded} readings from other devices or definitions. Move the
              slider to inspect them.
            </p>
          )}
          {(data.damaged > 0 || data.truncated) && (
            <p role="alert">
              Partial history · {data.damaged} damaged batches ·{" "}
              {data.truncated ? "query limit reached" : ""}
            </p>
          )}
        </>
      )}
    </div>
  );
}

// Each jump uses an actual committed point in the active Echo window.
// Keep the complete time axis and the gap boundaries in the shared chart.
function Chapters({
  id,
  reference,
  pin,
  points,
  index,
  scrub,
}: {
  id: string;
  reference?: Reference;
  pin: (ref?: Reference) => void;
  points: Point[];
  index: number;
  scrub: (i: number) => void;
}) {
  const current = points[index];
  const { starts, events } = useMemo(
    () => chapterIndex(points, id),
    [points, id],
  );
  const warning = recordedWarning(id, current.metric);
  const delta = reference && comparePoint(reference, id, current);
  const ordered = [...starts.entries()];
  const start = starts.get(current.run)!;
  const gaps = points.flatMap((p, i) => (p.gap ? [i] : []));
  const nextGap = gaps.find((i) => i > index) ?? gaps[0];
  return (
    <div className="ew-chapters">
      <label>
        Chapter
        <select
          aria-label="Recorded run in this window"
          value={start}
          onChange={(e) => scrub(+e.target.value)}
        >
          {ordered.map(([run, i], n) => (
            <option key={i} value={i}>
              {n + 1} · {time(points[i].utc)} · Run {run}
            </option>
          ))}
        </select>
      </label>
      <span>
        Sample {current.seq} · {new Date(current.utc).toISOString()}
      </span>
      {nextGap != null && (
        <button onClick={() => scrub(nextGap)}>
          Jump to gap ({gaps.length})
        </button>
      )}
      {current.gap && <span role="status">Gap before this sample</span>}
      {events.length > 0 && (
        <label>
          Events
          <select
            aria-label="Recorded changes in this window"
            value=""
            onChange={(e) => {
              if (e.target.value) scrub(+e.target.value);
            }}
          >
            <option disabled value="">
              Jump to a change ({events.length})
            </option>
            {events.map(({ index: i, description }) => (
              <option key={i} value={i}>
                {time(points[i].utc)} · {description}
              </option>
            ))}
          </select>
        </label>
      )}
      {warning && <span role="status">Recorded warning · {warning}</span>}
      <button
        disabled={
          comparePoint({ key: id, point: current }, id, current) == null
        }
        onClick={() => pin({ key: id, point: current })}
      >
        {reference ? "Replace reference" : "Pin reference"}
      </button>
      {reference && (
        <div className="ew-reference">
          <span>
            Reference · {reference.point.metric?.name} ·{" "}
            {reference.point.metric?.device} · {reference.point.metric?.source}{" "}
            · {reference.point.metric?.quality} · Run {reference.point.run} ·{" "}
            {new Date(reference.point.utc).toISOString()} ·{" "}
            {reference.point.metric?.value} {reference.point.metric?.unit}
          </span>
          <strong role="status">
            {delta == null
              ? "Choose a matching signal, device and quality to compare"
              : "Change from reference · " + delta}
          </strong>
          <button onClick={() => pin()}>Clear reference</button>
        </div>
      )}
    </div>
  );
}
