import { useEffect, useState } from "react";
import type { Reference } from "./universes/emberwild/chapters";
import { Chronicle } from "./universes/emberwild/Chronicle";
import { graphicsQuery, retainedWindow, type CommittedWindow } from "./graphicsHistory";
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
  const [saved, set] = useState<CommittedWindow>();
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
  const [reference, pin] = useState<Reference>();
  const start = end - span;
  const run = graphics ? activeRun : undefined;
  const target = { id, start, end, run, key: query?.key };
  const result = retainedWindow(saved, target);
  const data = result?.data;
  const index = result?.index ?? 0;
  const scrub = (index: number) => {
    if (result) set({ ...result, index });
  };
  const waiting = graphics && !query;
  const retained = waiting && !!data;
  const recorded = data?.points[index]?.metric;
  if (retained && recorded) options[id] = recorded;
  const message = [
    retained && "Recorded Graphics window only. The live reading is unavailable.",
    data?.message,
  ].filter(Boolean).join(" ");
  useEffect(() => {
    if (result) return;
    fail("");
    // Never restore an older adapter after observing a replacement, even
    // if the new projection disappears before its Echo request completes.
    if (run !== "") set(undefined);
    if (waiting) return;
    let valid = true;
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
          set({ ...target, data: h, index: Math.max(0, h.points.length - 1) });
        }
      },
      (e) => {
        if (valid) fail(String(e));
      },
    );
    return () => {
      valid = false;
    };
  }, [start, end, id, run, query?.key, waiting, !!result]);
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
  // Both presentations operate on this single query and selection. Keep
  // controls, bookmarks and the cursor here when changing the book's form.
  const controls = (
    <>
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
    </>
  );
  const empty =
    waiting && !data ? (
      <p>Waiting for a current Graphics reading to identify the device.</p>
    ) : !data && error ? (
      <p role="alert">{error}</p>
    ) : !data ? (
      <p>Reading local history…</p>
    ) : !points.length ? (
      <p>
        No committed samples in this window. Choose an earlier range or refresh
        after five seconds.
      </p>
    ) : null;
  const partial = data && (data.damaged > 0 || data.truncated) && (
    <p role="alert">
      Partial history · {data.damaged} damaged batches ·{" "}
      {data.truncated ? "query limit reached" : ""}
    </p>
  );
  if (chronicle) {
    return (
      <div className="signals archive ew-codex">
        <Chronicle
          {...{
            controls,
            empty,
            partial,
            id,
            referenceKey: result?.key ? JSON.stringify([id, result.key]) : id,
            graphics,
            start,
            end,
            points,
            index,
            scrub,
            reference,
            pin,
            metric,
            lane,
            excluded,
            values,
            low,
            high,
          }}
          message={message}
        />
      </div>
    );
  }
  return (
    <div className="signals archive">
      <div className="options">{controls}</div>
      <label>
        {graphics ? "Current Graphics session" : "Historical"} ·{" "}
        {new Date(end).toLocaleDateString()} · Local time
      </label>
      <h2>
        {metric?.name} <small>{metric?.unit}</small>
      </h2>
      {message && <p role="status">{message}</p>}
      {empty ?? (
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
                  stroke="#bca5ff"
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
          {partial}
        </>
      )}
    </div>
  );
}
