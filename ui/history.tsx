import { useEffect, useState } from "react";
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
}: {
  metrics: Record<string, Metric>;
  id: string;
  select: (k: string) => void;
}) {
  const [end, seek] = useState(Date.now);
  const [span, setSpan] = useState(60000);
  const [data, set] = useState<History>();
  const [error, fail] = useState("");
  const [index, scrub] = useState(0);
  const start = end - span;
  useEffect(() => {
    let valid = true;
    set(undefined);
    fail("");
    invoke<History>("history", { id, start, end }).then(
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
  }, [start, end, id]);
  const points = data?.points ?? [];
  const current = points[index];
  const { lane, metric, excluded } = historyLane(points, index, metrics[id]);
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
          {Object.entries(metrics).map(([key, m]) => (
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
        Historical · {new Date(end).toLocaleDateString()} · Local time
      </label>
      <h2>
        {metric?.name} <small>{metric?.unit}</small>
      </h2>
      {error ? (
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
