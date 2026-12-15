import { useEffect, useMemo, useState } from "react";
import { ChevronLeft, ChevronRight, RefreshCw, X } from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { historical, liveClock, type EpochPage } from "./stream.ts";
import {
  historyKey,
  priorLanes,
  recordedSeries,
  sampleDetails,
  type PriorLane,
} from "./replay.ts";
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
type Lane = {
  points: Reading[];
  message?: string;
  sessions?: Map<string, PriorLane>;
};
function SampleDetails({ s, point }: { s: Series; point: Reading }) {
  const [open, setOpen] = useState(false);
  return (
    <details onToggle={(e) => setOpen(e.currentTarget.open)}>
      <summary>Sample details</summary>
      {open && <pre>{JSON.stringify(sampleDetails(s, point), null, 2)}</pre>}
    </details>
  );
}

const utcField = (us: number) => new Date(us / 1000).toISOString().slice(0, 23);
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
  const [mode, setMode] = useState<"memory" | "history" | "prior">("memory");
  const [selected, select] = useState("");
  const retrieval = book.live && mode !== "memory";
  const prior = retrieval && mode === "prior";
  const activeRun = session.stream.run;
  const duration = span * SECOND;
  const latest = book.live ? Date.now() * 1000 : book.last;
  const end = prior ? Math.max(duration, frozen ?? latest) : frozen ?? latest,
    start = end - duration;
  const metricKeys = keys.map((k) => book.channels.get(k));
  const pins = retrieval ? historyKey(metricKeys, activeRun, prior) : "";
  // Invalidate old results during render, before effects or late IPC replies
  // can put a different time window or catalog under the selected heading.
  const request = useMemo(
    () => {
      if (!retrieval) return;
      // Book retires old Series objects in place. Keep the bound sample
      // and definition stable until this window's pending replies finish.
      const snapshot = metricKeys.map((s) => s && { ...s, points: [] });
      return { start, end, metricKeys: snapshot, prior, activeRun };
    },
    [retrieval, start, end, pins, prior, activeRun],
  );
  const [result, show] = useState<{
    request: typeof request;
    lanes: Map<string, Lane>;
  }>();
  const history =
    request && result?.request === request ? result.lanes : undefined;
  useEffect(() => {
    if (!request) {
      show(undefined);
      return;
    }
    const query = request;
    let cancelled = false;
    async function read() {
      const { metricKeys, start, end, prior, activeRun } = query;
      const lanes = new Map<string, Lane>();
      for (const s of metricKeys) {
        if (cancelled) return;
        if (!s) continue;
        if (
          prior &&
          (!activeRun ||
            s.provider === "Phase 1" ||
            s.provider === "Astral Forge UI")
        ) {
          lanes.set(s.key, {
            points: [],
            message: !activeRun
              ? "Waiting for the current Sentinel session"
              : "This lane has no Echo recording",
          });
          continue;
        }
        if (s.provider !== "Phase 1" && s.provider !== "Astral Forge UI") {
          if (!prior && !liveClock(s, activeRun)) {
            lanes.set(s.key, {
              points: [],
              message: "Waiting for a sample in this session",
            });
            continue;
          }
          try {
            const page = await invoke<EpochPage>("echo_series", {
              provider: s.provider,
              id: s.id,
              start: Math.floor(start),
              end: Math.floor(end),
            });
            if (cancelled) return;
            if (!prior) lanes.set(s.key, historical(page, s, activeRun));
            else if (page.truncated) {
              lanes.set(s.key, {
                points: [],
                message: "Partial Echo result · shorten the window to replay",
              });
            } else {
              lanes.set(s.key, {
                points: [],
                sessions: priorLanes(page, s, activeRun),
              });
            }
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
      if (!cancelled) show({ request: query, lanes });
    }
    void read();
    return () => {
      cancelled = true;
    };
  }, [request]);
  const choices = useMemo(() => {
    const found = new Map<string, PriorLane>();
    history?.forEach(({ sessions }) =>
      sessions?.forEach((lane, id) => {
        if (lane.last > (found.get(id)?.last ?? -1) && lane.points.length)
          found.set(id, lane);
      }),
    );
    return [...found].sort((a, b) => b[1].last - a[1].last);
  }, [history]);
  const chosen = choices.some(([id]) => id === selected) ? selected : "";
  const at = cursor != null && cursor >= start && cursor <= end ? cursor : end;
  function seek(
    to: number,
    view: "history" | "prior" = prior ? "prior" : "history",
  ) {
    freeze(Math.max(0, Math.min(latest, to)));
    setCursor(undefined);
    setMode(book.live ? view : "memory");
    if (view !== mode) select("");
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
            : prior
              ? "Prior session replay"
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
              setMode("memory");
              select("");
            }}
            aria-pressed={frozen == null}
          >
            Live
          </button>
        )}
        {book.live && (
          <button
            onClick={() => seek(latest, "history")}
            aria-pressed={mode === "history"}
          >
            <RefreshCw />
            History
          </button>
        )}
        {book.live && (
          <button aria-pressed={prior} onClick={() => seek(end, "prior")}>
            Prior session
          </button>
        )}
        <button
          aria-label="Earlier window"
          disabled={book.live ? start <= 0 : start <= book.first}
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
      {prior && (
        <>
          <form
            className="row"
            onSubmit={(e) => {
              e.preventDefault();
              const input = e.currentTarget.elements.namedItem("until");
              if (input instanceof HTMLInputElement && input.validity.valid)
                seek(input.valueAsNumber * 1000);
            }}
          >
            <label>
              Replay window end (UTC){" "}
              <input
                key={end}
                name="until"
                type="datetime-local"
                required
                step="0.001"
                min={utcField(duration)}
                max={utcField(latest)}
                defaultValue={utcField(end)}
              />
            </label>
            <button type="submit">Find sessions</button>
          </form>
          <div className="row">
            <select
              aria-label="Prior Echo session"
              value={chosen}
              disabled={!choices.length}
              onChange={(e) => {
                const id = e.target.value;
                const lane = choices.find(([key]) => key === id)?.[1];
                select(id);
                setCursor(lane?.points.at(-1)?.us);
              }}
            >
              <option value="">Choose a prior Echo session</option>
              {choices.map(([id, lane]) => (
                <option key={id} value={id}>
                  {stamp(lane.last)} · Boot {lane.boot} · Run {lane.run}
                </option>
              ))}
            </select>
            {history && !choices.length && (
              <small role="status">
                No compatible prior session for these lanes in this window.
              </small>
            )}
          </div>
        </>
      )}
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
          {metricKeys.map((pin, i) => {
            const loaded = history?.get(keys[i]);
            const lane =
              prior && loaded?.sessions ? loaded.sessions.get(chosen) : loaded;
            const points = (
              retrieval ? (lane?.points ?? []) : (pin?.points ?? [])
            ).filter((p) => p.us >= start && p.us <= end);
            const nearest = points.reduce<Reading | undefined>(
              (a, p) =>
                !a || Math.abs(p.us - at) < Math.abs(a.us - at) ? p : a,
              undefined,
            );
            const s = prior ? (nearest && recordedSeries(nearest)) : pin;
            const point =
              nearest && s && Math.abs(nearest.us - at) < s.stale
                ? nearest
                : undefined;
            return (
              <div className="lane" key={keys[i]}>
                <div className="row">
                  <strong style={{ color: colors[i] }}>
                    {s?.name ?? pin?.name ?? "Metric absent"}
                  </strong>
                  <small>
                    {prior && !s ? (
                      "Pinned metric · no recorded point selected"
                    ) : (
                      <>
                        {prior && "Recorded identity · "}
                        {s?.label} · {s?.unit} · {s?.source}
                      </>
                    )}
                  </small>
                  <button
                    aria-label={"Remove " + (pin?.name ?? "metric")}
                    onClick={() => remove(keys[i])}
                  >
                    <X />
                  </button>
                </div>
                {lane?.message && <p role="alert">{lane.message}</p>}
                {retrieval && !history ? (
                  <p>Reading history…</p>
                ) : prior && !lane ? (
                  <p>
                    {chosen
                      ? "No readings in this session"
                      : "Select a session to replay"}
                  </p>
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
                    {point &&
                      s &&
                      book.live &&
                      mode !== "history" &&
                      s.provider !== "Phase 1" &&
                      s.provider !== "Astral Forge UI" && (
                        <SampleDetails s={s} point={point} />
                      )}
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
