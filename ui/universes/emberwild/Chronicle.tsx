import { useMemo, useRef, type PointerEvent, type ReactNode } from "react";
import { segments, type Metric, type Point } from "../../contract";
import {
  chapterIndex,
  comparePoint,
  recordedWarning,
  type Reference,
} from "./chapters";
import "./chronicle.css";

type Book = {
  id: string;
  referenceKey: string;
  controls: ReactNode;
  graphics: boolean;
  message?: string;
  partial: ReactNode;
  empty: ReactNode;
  points: Point[];
  index: number;
  scrub: (index: number) => void;
  reference?: Reference;
  pin: (ref?: Reference) => void;
  start: number;
  end: number;
  metric?: Metric | null;
  lane: Point[];
  excluded: number;
  values: number[];
  low: number;
  high: number;
};

const time = (t: number) => new Date(t).toLocaleTimeString();
const iso = (t: number) => new Date(t).toISOString();
const ink = (n: number) => String(+n.toPrecision(6));

// A wren, a crescent and a twisting hawthorn bough, cut as a single woodcut.
// No parts of this imprint encode measurements.
function Wren() {
  return (
    <svg viewBox="0 0 132 108" aria-hidden="true" className="ew-wren">
      <g
        fill="none"
        stroke="currentColor"
        strokeWidth="1.4"
        strokeLinecap="round"
        strokeLinejoin="round"
      >
        <path d="M79 8a36 36 0 0 0-48 45A37 37 0 1 1 79 8Z" fill="#ab732d" />
        <path d="M16 51Q14 19 44 7M39 13l-4 -5m-4 12 -5 -4m0 11 -7 -3m5 10 -8 -1M99 28l4 -6m1 14 9 -2m-8 10 6 2" />
        <path
          d="m88 12 2 7 6 2-6 2-2 8-2-8-7-2 7-2zm26 36 2 5 5 2-5 1-2 6-2-6-4-1 4-2Z"
          fill="var(--rubric)"
        />
        <path
          d="M4 100C33 77 71 94 91 79S111 78 128 64M12 96Q25 91 50 90T90 83M22 89Q10 86 8 75M76 86Q99 96 110 85"
          strokeWidth="2.6"
        />
        <g fill="var(--teal)">
          <path d="M14 85Q0 86 2 66Q15 70 14 85ZM25 89Q16 69 29 70Q34 77 25 89ZM42 92Q39 104 17 105Q23 96 42 92ZM91 91Q110 91 118 105Q98 106 91 91ZM96 77Q91 63 109 57Q109 67 96 77ZM106 76Q122 70 129 83Q115 86 106 76Z" />
          <path d="M45 43 16 31Q23 50 40 59Z" />
        </g>
        <path
          d="M42 63 21 52 50 50M57 75l3 10m-7 1q3-3 13-1M70 75l3 8m-5 2 11-2"
          strokeWidth="2"
        />
        <path
          d="M38 53Q49 47 55 32C64 12 88 19 91 40L105 44 90 45Q96 65 74 76Q53 87 38 53Z"
          fill="#b57c3c"
        />
        <path d="M91 40Q68 29 66 54T78 73Q96 63 90 45L105 44Z" fill="#d5ae70" />
        <path
          d="M70 45C60 35 43 53 25 62Q48 68 61 62Q74 55 70 45Z"
          fill="var(--teal)"
        />
        <path
          d="M34 60Q50 59 61 48M39 63Q58 60 64 52M49 64Q60 62 66 55M23 39l18 10M65 28Q73 22 81 28M63 33Q71 25 85 32M90 40l-6 2 6 3M83 50q-5 0-8-3m10 8q-7 2-11-2m9 7q-7 2-10-2m6 7q-7 3-10-1m6 6q-8 2-11-1m6 5q-8 2-11-1"
          strokeWidth="1.1"
        />
        <circle cx="79" cy="35" r="3.8" fill="currentColor" />
        <circle cx="80" cy="34" r="1.2" fill="#ffd78f" stroke="none" />
        <path
          stroke="#d4a55f"
          d="M6 74l6 9m14-7 -2 8m7 14 8-4m57 0 14 7m-12-30 6-9m8 15 11 4M39 57l18-9m-14 12 17-7m-9 9 11-5"
        />
        <g fill="var(--rubric)">
          <circle cx="11" cy="60" r="3" />
          <circle cx="18" cy="65" r="3" />
          <circle cx="113" cy="88" r="3" />
          <circle cx="120" cy="92" r="3" />
        </g>
      </g>
    </svg>
  );
}

function Flourish() {
  return (
    <svg className="ew-entwine" aria-hidden="true" viewBox="0 0 280 23">
      {[1, -1].map((direction) => (
        <g
          key={direction}
          transform={"translate(140 11) scale(" + direction + " 1)"}
          stroke="currentColor"
          strokeWidth="1.2"
          fill="none"
        >
          <path d="M7 0C25 14 57-12 66 0Q69 6 61 5Q51 1 70 0L139 1M27 3C43 12 52 2 48-3S38-5 42 0" />
          <path
            d="M18 3Q25-9 34-7Q31 1 18 3M70 0Q81-8 95-6L84 0M77 2Q83 9 104 5L93 1"
            fill="currentColor"
          />
          <circle cx="13" cy="-3" r="1.6" fill="var(--rubric)" />
        </g>
      ))}
      <path fill="var(--rubric)" d="m140 1 6 10-6 10-6-10Z" />
    </svg>
  );
}

function Plate({ book }: { book: Book }) {
  const { points, lane, metric, index, scrub, start, end, low, high, values } =
    book;
  const control = useRef<HTMLInputElement>(null);
  const current = points[index];
  const x = (p: Point) => (320 * (p.utc - start)) / (end - start);
  const y = (p: Point) => (136 * (high - p.metric!.value!)) / (high - low);
  const groups = segments(lane);
  // Preserve the time axis exactly, including gaps. A single sample is a
  // round nib mark. Each continuous run starts a fresh stroke.
  const strokes = groups
    .map((group) => {
      const path = "M" + group.map((p) => x(p) + " " + y(p)).join("L");
      return group.length === 1 ? path + "h0" : path;
    })
    .join("");
  const breaks = points
    .filter((p) => p.gap)
    .map((p) => "M" + x(p) + " -6l-4 -6h8Z")
    .join("");
  function locate(e: PointerEvent<HTMLDivElement>) {
    // CSS perspective changes the screen-space width. Take the local
    // coordinate of the ink plate, whose SVG children ignore pointer events.
    const ratio = e.nativeEvent.offsetX / e.currentTarget.clientWidth;
    const target = start + ratio * (end - start);
    let closest = 0;
    for (let i = 1; i < points.length; i++)
      if (
        Math.abs(points[i].utc - target) <
        Math.abs(points[closest].utc - target)
      )
        closest = i;
    scrub(closest);
  }
  return (
    <>
      <div className="ew-engraving">
        <div className="ew-ordinate">
          {values.length > 0 && (
            <>
              <span>{ink(high)}</span>
              <span>{ink((low + high) / 2)}</span>
              <span>{ink(low)}</span>
            </>
          )}
        </div>
        <div
          className="ew-ink-plate"
          onPointerDown={(e) => {
            if (e.button !== 0 || !e.isPrimary) return;
            e.currentTarget.setPointerCapture(e.pointerId);
            control.current?.focus({ preventScroll: true });
            locate(e);
          }}
          onPointerMove={(e) => {
            if (e.currentTarget.hasPointerCapture(e.pointerId)) locate(e);
          }}
        >
          <svg
            viewBox="0 0 320 136"
            preserveAspectRatio="none"
            role="img"
            aria-label="Time series with breaks at gaps"
          >
            <title>
              {metric?.name} · {metric?.unit} · {time(start)} – {time(end)}
            </title>
            <path
              d="M0 0H320M0 34H320M0 68H320M0 102H320M80 0V136M160 0V136M240 0V136M320 0V136"
              stroke="currentColor"
              strokeOpacity=".47"
              strokeDasharray="1 3"
              fill="none"
            />
            <path
              d="M0 -6V136H324M-4 0H4M-4 34H1M-4 68H4M-4 102H1M-4 136H0"
              stroke="currentColor"
              fill="none"
            />
            <path
              d={Array.from(
                { length: 41 },
                (_, i) => "M" + i * 8 + " 136v" + (i % 10 ? 3 : 7),
              ).join("")}
              stroke="currentColor"
              fill="none"
            />
            <path d={breaks} fill="var(--rubric)" />
            <path
              d={strokes}
              fill="none"
              stroke="var(--teal)"
              strokeWidth="2.5"
              strokeLinecap="round"
              strokeLinejoin="round"
            />
            {current && (
              <g transform={"translate(" + x(current) + " 0)"}>
                <path
                  d="M0 -3V140"
                  stroke="var(--rubric)"
                  strokeWidth="1.35"
                  strokeDasharray="3 2"
                />
                {current.metric?.value != null && (
                  <circle
                    cy={y(current)}
                    r="4.3"
                    fill="#e5c687"
                    stroke="var(--rubric)"
                    strokeWidth="2.3"
                  />
                )}
              </g>
            )}
          </svg>
          <div className="ew-hours">
            <span>{time(start)}</span>
            <span>{time(end)}</span>
          </div>
        </div>
      </div>
      <div className="ew-extrema">
        {values.length
          ? values.length + " readings"
          : "No numeric readings for this selection"}
        {values.length > 0 && (
          <>
            {" "}
            · Min {ink(Math.min(...values))} · Peak {ink(Math.max(...values))}{" "}
            {metric?.unit}
          </>
        )}
      </div>
      {current && (
        <>
          <input
            ref={control}
            type="range"
            aria-label="Inspect recorded sample"
            min={0}
            max={points.length - 1}
            value={index}
            aria-valuetext={
              iso(current.utc) +
              " · " +
              (current.metric?.value ?? "—") +
              " " +
              (current.metric?.unit ?? "") +
              " · " +
              (current.metric?.quality ?? "Missing")
            }
            onChange={(e) => scrub(+e.target.value)}
          />
          <div className="ew-reading" aria-live="polite" aria-atomic="true">
            <b>
              {current.metric?.value ?? "—"}{" "}
              <small>{current.metric?.unit}</small>
            </b>
            <span>
              {time(current.utc)} · {current.metric?.quality ?? "Missing"}
            </span>
          </div>
          <p>
            {current.metric?.source}{" "}
            {current.metric && " · " + current.metric.device}
          </p>
          <p>
            Sample {current.seq} · {iso(current.utc)}
          </p>
          {current.gap && <p role="status">Gap before this sample</p>}
        </>
      )}
    </>
  );
}

export function Chronicle(book: Book) {
  const {
    id,
    controls,
    empty,
    partial,
    message,
    graphics,
    points,
    index,
    scrub,
    reference,
    referenceKey,
    pin,
    end,
    metric,
    excluded,
  } = book;
  const { starts, events } = useMemo(
    () => chapterIndex(points, id),
    [points, id],
  );
  const current = points[index];
  const warning = recordedWarning(id, current?.metric);
  const delta =
    reference && current && comparePoint(reference, referenceKey, current);
  const gaps = points.flatMap((p, i) => (p.gap ? [i] : []));
  const nextGap = gaps.find((i) => i > index) ?? gaps[0];
  return (
    <div className="ew-spread">
      <section
        className="ew-leaf ew-register"
        tabIndex={0}
        aria-label="Chronicle index"
      >
        <div className="ew-frontispiece">
          <Wren />
          <div>
            <div className="ew-rubric">
              {graphics ? "Current Graphics session" : "Echo · History"}
            </div>
            <h2>The Chronicle</h2>
            <em>{new Date(end).toLocaleDateString()} · Local time</em>
          </div>
        </div>
        <Flourish />
        <div className="ew-charters">{controls}</div>
        {current && (
          <>
            <label>
              Chapter
              <select
                aria-label="Recorded run in this window"
                value={starts.get(current.run)}
                onChange={(e) => scrub(+e.target.value)}
              >
                {[...starts.entries()].map(([run, i], n) => (
                  <option key={i} value={i}>
                    {n + 1} · {time(points[i].utc)} · Run {run}
                  </option>
                ))}
              </select>
            </label>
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
            <div className="ew-bookmarks">
              <button
                disabled={
                  comparePoint(
                    { key: referenceKey, point: current },
                    referenceKey,
                    current,
                  ) == null
                }
                onClick={() => pin({ key: referenceKey, point: current })}
              >
                <svg viewBox="0 0 26 37" aria-hidden="true">
                  <path d="M1 1H25L24 36 13 28 2 36Z" fill="currentColor" />
                  <path
                    d="M4 1 5 30 13 24 21 30 22 1M4 6H22M13 10l4 5 -4 6 -4-6Z"
                    fill="none"
                    stroke="#ffd17b"
                    strokeWidth="1.4"
                  />
                </svg>
                {reference ? "Replace reference" : "Pin reference"}
              </button>
              {nextGap != null && (
                <button onClick={() => scrub(nextGap)}>
                  Jump to gap ({gaps.length})
                </button>
              )}
            </div>
          </>
        )}
        {reference && (
          <div className="ew-reference">
            <strong role="status">
              {delta == null
                ? "Choose a matching signal, device and quality to compare"
                : "Change from reference · " + delta}
            </strong>
            <span>
              Reference · {reference.point.metric?.name} ·{" "}
              {reference.point.metric?.value} {reference.point.metric?.unit} ·{" "}
              {reference.point.metric?.device} ·{" "}
              {reference.point.metric?.source} ·{" "}
              {reference.point.metric?.quality} · Run {reference.point.run} ·{" "}
              {iso(reference.point.utc)}
            </span>
            <button onClick={() => pin()}>Clear reference</button>
          </div>
        )}
      </section>
      <section
        className="ew-leaf ew-record"
        tabIndex={0}
        aria-label="Recorded signal"
      >
        <div className="ew-rubric">
          Echo · {new Date(end).toLocaleDateString()}
        </div>
        <h2>
          {metric?.name ?? id} <small>{metric?.unit}</small>
        </h2>
        {message && <p role="status">{message}</p>}
        {partial}
        {warning && <p role="status">Recorded warning · {warning}</p>}
        {empty ?? <Plate book={book} />}
        <Flourish />
        {current && (
          <p className="ew-marginalia">
            Touch the trace or use the slider’s arrow keys. Breaks separate
            missing readings, device changes and collection gaps.
            {!!gaps.length && " Red notches mark recorded gaps."}
          </p>
        )}
        {excluded > 0 && (
          <p role="status">
            Showing {metric?.device} · {metric?.source}. The chart excludes{" "}
            {excluded} readings from other devices or definitions. Move the
            slider to inspect them.
          </p>
        )}
      </section>
    </div>
  );
}
