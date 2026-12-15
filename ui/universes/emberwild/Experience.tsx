import { useState, type Dispatch, type SetStateAction } from "react";
import {
  ChevronLeft,
  ChevronRight,
  List,
  Trees,
  X,
  BookOpen,
  ArrowRight,
  Settings2,
} from "lucide-react";
import { Title } from "motion-kit";
import type { GraphicsView } from "../../graphics";
import type { SceneInput, Change } from "../registry";
import { hasHistory } from "./bindings";
import { Stage, Sound, type StageState } from "./Stage";
import { Quality, Workshop } from "./Workshop";
import type { Relic } from "./types";

type Props = {
  input: SceneInput;
  stage: StageState;
  notify: Dispatch<SetStateAction<StageState>>;
  title: string;
  change: Change;
  inspect: (key: string) => void;
  observation: () => void;
  go: (page: number) => void;
  graphics?: GraphicsView;
  model?: string;
  powerLane: (key: string) => void;
};
function Ledger({
  r,
  inspect,
  go,
  graphics,
  model,
  observation,
  powerLane,
}: Pick<
  Props,
  "inspect" | "go" | "graphics" | "model" | "observation" | "powerLane"
> & { r: Relic }) {
  const graphicsDevice =
    ["gpu", "igpu", "thermal"].includes(r.family) || r.id === "gpuWatts";
  return (
    <div className="ew-ledger">
      <h2>{r.label}</h2>
      <p>
        {r.metric.name} · {r.metric.device}
      </p>
      {model && <p>{model}</p>}
      <strong>
        {r.metric.value ?? "—"} {r.metric.unit}
      </strong>
      <p>
        {r.quality} · {r.metric.source}
      </p>
      <p>
        {r.observed != null
          ? new Date(r.observed).toISOString()
          : "No observation time"}
      </p>
      {hasHistory(r.id) && (
        <button className="ew-open" onClick={() => inspect(r.id)}>
          <BookOpen />
          Open in Chronicle
        </button>
      )}
      {r.details.map((d) => (
        <div key={d.key} className="ew-line">
          <span>
            {d.metric.name}
            <small>
              {d.key} · {d.metric.quality} · {d.metric.source}
              {d.observed != null && " · " + new Date(d.observed).toISOString()}
            </small>
          </span>
          {hasHistory(d.key) ? (
            <button title="View history" onClick={() => inspect(d.key)}>
              {d.metric.value ?? "—"} {d.metric.unit}
              <ArrowRight />
            </button>
          ) : (
            <b>
              {d.metric.value ?? "—"} {d.metric.unit}
            </b>
          )}
        </div>
      ))}
      {graphicsDevice && (
        <>
          {graphics?.boards.map((board, i) => (
            <p key={i}>
              {board.label} · {board.state} · {(board.age / 1e6).toFixed(1)} s
              at last check
            </p>
          ))}
          {graphics?.power && (
            <button
              className="ew-open"
              onClick={() => powerLane(graphics.power!.key)}
            >
              NVIDIA power · {graphics.power.watts} W · Dashboard
            </button>
          )}
          <p>
            D0 indicates an awake adapter. Select Graphics for engine samples
            and NVIDIA power.
          </p>
          <button className="ew-open" onClick={observation}>
            Graphics &amp; sensors
          </button>
        </>
      )}
      <button className="ew-open" onClick={() => go(2)}>
        All signals <ArrowRight />
      </button>
    </div>
  );
}
export function Experience(props: Props) {
  const { input, stage, notify, change, title, go } = props;
  const { data, preferences: p, select, page, selected } = input;
  const [start, turn] = useState(0);
  const [details, expand] = useState(false);
  const [full, setFull] = useState(false);
  const [portrait, setPortrait] = useState(false);
  const device = data.relics.find((r) => r.id === selected);
  const shelf = 8;
  const index = device
    ? data.relics.indexOf(device)
    : Math.min(start, Math.max(0, data.relics.length - 1));
  const first = index - (index % shelf);
  const stones = data.relics.slice(first, first + shelf);
  const overview = page < 2,
    folio = p.folio || !!stage.failure,
    banner = page === 2 || page === 3;
  const heart = portrait && !device && page === 0 && !folio;
  const sceneInput = {
    ...input,
    heart,
    data: {
      ...data,
      relics: heart ? [] : overview ? stones : data.relics.slice(0, 8),
    },
    selected: overview && device ? selected : "",
  };
  const opened = overview && device && (folio || details || page === 1);
  function shift(offset: number) {
    select("");
    turn(first + offset * shelf);
  }
  return (
    <div
      className={
        "ew-view" +
        (folio ? " ew-folio" : "") +
        (banner && (!full || folio) ? " ew-banner" : "") +
        (opened || page === 4 ? " ew-with-book" : "")
      }
      data-route={page}
    >
      <div className="ew-land">
        {!p.folio && (
          <Stage input={sceneInput} status={stage} notify={notify} />
        )}
        <div className="ew-rim">
          <div>
            <span className="ew-name">
              Emberwild <i /> {String(page + 1).padStart(2, "0")}
            </span>
            <h1 key={page}>
              {input.motion && p.animation && p.profile !== "Gaming" ? (
                <Title text={title} />
              ) : (
                title
              )}
            </h1>
          </div>
          <div className="ew-choices">
            {banner && !folio && (
              <button aria-pressed={full} onClick={() => setFull((v) => !v)}>
                {full ? "Show instruments" : "Expand scene"}
              </button>
            )}
            {!p.folio && overview && <Quality {...{ p, change }} />}
            <button
              aria-pressed={p.folio}
              onClick={() => change({ folio: !p.folio })}
              title="Switch the woodland or flat view"
            >
              {p.folio ? <Trees /> : <List />}
              {p.folio ? "Woodland" : "Folio"}
            </button>
            {page !== 4 && (
              <button onClick={() => go(4)} aria-label="Open Workshop">
                <Settings2 />
              </button>
            )}
          </div>
        </div>
        <Sound input={sceneInput} />
        {!folio && stage.stats?.software && overview && (
          <span className="ew-soft">
            Software rendering · Use Folio to save CPU
          </span>
        )}
        {overview && (
          <>
            {folio && (
              <div className="ew-index">
                {stones.map((r) => (
                  <button
                    key={r.id}
                    aria-pressed={r.id === selected}
                    onClick={() => select(r.id)}
                  >
                    <span>
                      {r.label}
                      <small>
                        {r.metric.name} · {r.metric.device}
                      </small>
                    </span>
                    <span>
                      {r.reading}
                      <small>{r.quality}</small>
                    </span>
                  </button>
                ))}
              </div>
            )}
            {!data.relics.length && (
              <div className="ew-wait" role="status">
                Waiting for Sentinel measurements
              </div>
            )}
            <div className="ew-compass">
              {page === 0 && !folio && !device && (
                <button
                  aria-pressed={heart}
                  onClick={() => setPortrait(!heart)}
                >
                  {heart ? "Show artifacts" : "Heart of the Forge"}
                </button>
              )}
              {data.relics.length > shelf && (
                <button
                  aria-label="Previous artifacts"
                  disabled={!first}
                  onClick={() => shift(-1)}
                >
                  <ChevronLeft />
                </button>
              )}
              <select
                aria-label="Inspect artifact"
                value={device?.id ?? ""}
                onChange={(e) => {
                  setPortrait(false);
                  select(e.target.value);
                }}
              >
                <option value="">
                  Inspect artifact
                  {data.relics.length > shelf
                    ? " · " + (first + 1) + "–" + (first + stones.length)
                    : ""}
                </option>
                {data.relics.map((r) => (
                  <option key={r.id} value={r.id}>
                    {r.label} · {r.reading} · {r.quality} · {r.metric.device}
                  </option>
                ))}
              </select>
              {data.relics.length > shelf && (
                <button
                  aria-label="Next artifacts"
                  disabled={first + shelf >= data.relics.length}
                  onClick={() => shift(1)}
                >
                  <ChevronRight />
                </button>
              )}
              {device && (
                <>
                  {page === 0 && !folio && (
                    <button
                      aria-pressed={details}
                      onClick={() => expand((v) => !v)}
                    >
                      Details
                    </button>
                  )}
                  <button onClick={() => go(page === 0 ? 1 : 0)}>
                    {page === 0 ? "Archive" : "Sanctuary"} <ArrowRight />
                  </button>
                  <button
                    onClick={() => {
                      turn(first);
                      select("");
                    }}
                  >
                    <X />
                    Overview
                  </button>
                </>
              )}
            </div>
            {!folio && (
              <ul className="ew-sr" aria-label="Current readings">
                {data.relics.map((r) => (
                  <li key={r.id}>
                    {r.metric.name} · {r.metric.device} ·{" "}
                    {r.metric.value ?? "Unavailable"} {r.metric.unit} ·{" "}
                    {r.quality} · {r.metric.source}
                  </li>
                ))}
              </ul>
            )}
          </>
        )}
      </div>
      {page === 4 ? (
        <Workshop {...{ p, change, observation: props.observation }} />
      ) : (
        opened && <Ledger {...props} r={device} />
      )}
    </div>
  );
}
