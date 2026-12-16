import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type Dispatch,
  type SetStateAction,
} from "react";
import {
  ChevronLeft,
  ChevronRight,
  List,
  Trees,
  X,
  BookOpen,
  ArrowRight,
  BatteryCharging,
  Cpu,
  HardDrive,
  Network,
  MemoryStick,
  Fan,
  Thermometer,
  CircuitBoard,
  Microchip,
  Zap,
  Monitor,
  Gem,
} from "lucide-react";
import { Title } from "motion-kit";
import type { GraphicsView } from "../../graphics";
import type { SceneInput, Change } from "../registry";
import { hasHistory, instrumentCaption } from "./bindings";
import { Stage, type StageState } from "./Stage";
import { Quality, Workshop } from "./Workshop";
import type { Relic } from "./types";

const emblems = {
  cpu: Cpu,
  gpu: Monitor,
  igpu: CircuitBoard,
  memory: MemoryStick,
  storage: HardDrive,
  network: Network,
  npu: Microchip,
  thermal: Thermometer,
  battery: BatteryCharging,
  cooling: Fan,
  power: Zap,
  other: Gem,
};
function Entry({ r }: { r: Relic }) {
  const Icon = emblems[r.family];
  return (
    <>
      <i aria-hidden="true">
        <Icon />
      </i>
      <span>
        <b>{r.label}</b>
        <small>
          {r.metric.name} · {r.metric.device}
        </small>
      </span>
      <span>
        <b>{r.reading}</b>
        <small>{r.quality}</small>
      </span>
    </>
  );
}

type Props = {
  input: SceneInput;
  stage: StageState;
  notify: Dispatch<SetStateAction<StageState>>;
  title: string;
  study: boolean;
  unfold: (open: boolean) => void;
  register: () => void;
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
  register,
  graphics,
  model,
  observation,
  powerLane,
  detailPage,
  turn,
}: { detailPage: number; turn: (i: number) => void } & Pick<
  Props,
  "inspect" | "register" | "graphics" | "model" | "observation" | "powerLane"
> & { r: Relic }) {
  const graphicsDevice =
    ["gpu", "igpu", "thermal"].includes(r.family) || r.id === "gpuWatts";
  return (
    <div
      className="ew-ledger"
      role="region"
      aria-label="Field journal"
      tabIndex={0}
    >
      <h2>❧ {r.label}</h2>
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
      {r.details.length > 4 && (
        <div className="ew-pages">
          <button
            aria-label="Previous set"
            disabled={!detailPage}
            onClick={() => turn(detailPage - 1)}
          >
            <ChevronLeft />
          </button>{" "}
          Leaf {detailPage + 1} of {Math.ceil(r.details.length / 4)}{" "}
          <button
            aria-label="Next set"
            disabled={detailPage * 4 + 4 >= r.details.length}
            onClick={() => turn(detailPage + 1)}
          >
            <ChevronRight />
          </button>
        </div>
      )}
      {r.details.slice(detailPage * 4, detailPage * 4 + 4).map((d) => (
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
      <button className="ew-open" onClick={register}>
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
  const [closed, closeBook] = useState(false);
  const [channel, tune] = useState("busy");
  const [leaf, turnLeaf] = useState(0);
  const folio = p.folio || !!stage.failure;
  const full = !folio && (page === 2 ? !props.study : closed);
  const setFull = (value: boolean) =>
    page === 2 ? props.unfold(!value) : closeBook(value);
  useEffect(() => {
    closeBook(false);
    turnLeaf(0);
    setPortrait(false);
    expand(false);
  }, [selected, page]);
  useEffect(() => {
    const leave = (e: KeyboardEvent) => {
      if (
        e.key === "Escape" &&
        !e.defaultPrevented &&
        !document.querySelector("dialog[open], footer details[open]")
      ) {
        closeBook(false);
        setPortrait(false);
        expand(false);
      }
    };
    window.addEventListener("keydown", leave);
    return () => window.removeEventListener("keydown", leave);
  }, []);
  const [portrait, setPortrait] = useState(false);
  const device = data.relics.find((r) => r.id === selected);
  const root = useRef<HTMLDivElement>(null);
  const origin = useRef<{ id: string; page: number } | null>(null);
  const inspected = device?.id;
  // The Folio replaces its index with the field journal. Keep keyboard
  // focus on that path without moving it on every sensor publication.
  useLayoutEffect(() => {
    const from = origin.current;
    const view = root.current;
    if (!view || !from) return;
    if (!folio || from.page !== page) {
      origin.current = null;
      return;
    }
    if (inspected) {
      if (inspected === from.id)
        view.querySelector<HTMLElement>(".ew-ledger")?.focus();
      return;
    }
    origin.current = null;
    const entries = view.querySelectorAll<HTMLButtonElement>(".ew-index button");
    const entry = Array.from(entries).find((b) => b.dataset.relic === from.id);
    const picker = view.querySelector<HTMLSelectElement>(".ew-shelf select");
    (entry ?? picker)?.focus();
  }, [folio, inspected, page]);
  const shelf = 8;
  const index = device
    ? data.relics.indexOf(device)
    : Math.min(start, Math.max(0, data.relics.length - 1));
  const first = index - (index % shelf);
  const stones = data.relics.slice(first, first + shelf);
  const overview = page < 2,
    banner = page === 2 || page === 3;
  const heart = portrait && !device && page === 0 && !folio;
  const channels =
    page === 2
      ? data.relics.filter(
          (r) => input.trace?.some((f) => r.id in f) || r.id === "busy",
        )
      : [];
  const opened = overview && device && (folio || details || page === 1);
  const detailPage = Math.min(
    leaf,
    Math.max(0, Math.ceil((device?.details.length ?? 0) / 4) - 1),
  );
  const sheet: SceneInput["sheet"] = opened
    ? "ledger"
    : page === 4 && !full
      ? "bench"
      : page === 3 && !full
        ? "book"
        : page === 2 && !full
          ? "scroll"
          : undefined;
  const operate = () => {
    if (page === 0 && !device) setPortrait(!portrait);
    else if (page === 4)
      change({
        hour:
          (
            {
              Dawn: "Midday",
              Midday: "Sunset",
              Sunset: "Night",
              Night: "Dawn",
            } as Record<string, "Dawn" | "Midday" | "Sunset" | "Night">
          )[p.hour] ?? "Dawn",
      });
    else if (page === 2 || page === 3) setFull(!full);
  };
  const sceneInput: SceneInput = {
    journal: !!opened,
    detailPage,
    sheet,
    channel,
    operate,
    ...input,
    heart,
    data: {
      ...data,
      relics: heart
        ? []
        : overview
          ? stones
          : page === 2
            ? data.relics.filter((r) => r.id === channel)
            : data.relics.slice(0, 8),
    },
    selected: overview && device ? selected : "",
  };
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
      ref={root}
      data-route={page}
      data-sheet={sheet ?? "none"}
      data-folio={folio}
      data-study={banner && !full}
    >
      <div className="ew-land">
        <Stage input={sceneInput} status={stage} notify={notify} />
        <div className="ew-rim">
          <div className="ew-heading" data-tauri-drag-region="deep">
            <span className="ew-name">
              Astral Forge · Emberwild <i /> {String(page + 1).padStart(2, "0")}
            </span>
            <h1 key={page}>
              {input.motion && p.animation && p.profile !== "Gaming" ? (
                <Title text={title} />
              ) : (
                title
              )}
            </h1>
            <svg
              aria-hidden="true"
              className="ew-sprig"
              viewBox="0 0 244 26"
              fill="none"
            >
              <path
                d="M2 5Q48 18 105 9T196 12Q218 19 241 8M143 7Q167 10 180 21M51 11Q78 11 87 22"
                stroke="#e0bd74"
              />
              <path
                fill="#9ca957"
                d="M17 9Q5 14 1 22Q19 22 24 10M47 11Q43 0 28 2Q33 12 47 11M57 11Q41 11 33 21Q47 24 57 11M77 16Q76 24 91 25Q85 14 77 16M156 7Q170 7 181 0Q163 -2 156 7M180 20Q164 23 157 11Q172 10 180 20M199 13Q206 0 222 4Q216 15 199 13M210 15Q220 25 235 20Q225 13 210 15"
              />
              <path
                d="M35 20L56 11M163 13L176 19M201 13L216 6M153 7L175 2"
                stroke="#efe8a0"
              />
              <path
                fill="#fad895"
                d="M120 5l4 5-4 6-4-6zm12 3 2 2-2 2-2-2zm-24 0 2 2-2 2-2-2z"
              />
            </svg>
          </div>
          <div className="ew-choices">
            {(banner || page === 4) && !(page === 2 && full) && !folio && (
              <button aria-pressed={!full} onClick={() => setFull(!full)}>
                {page === 4
                  ? full
                    ? "Open almanac"
                    : "View bench"
                  : page === 2
                    ? full
                      ? "Unroll register"
                      : "Roll up register"
                    : full
                      ? "Read Chronicle"
                      : "Close Chronicle"}
              </button>
            )}
            {!folio && overview && <Quality {...{ p, change }} />}
            <button
              aria-pressed={p.folio}
              onClick={() => change({ folio: !p.folio })}
              title="Switch between woodland and field guide"
            >
              {p.folio ? <Trees /> : <List />}
              {p.folio ? "Woodland" : "Folio"}
            </button>
          </div>
        </div>
        {page === 2 && full && (
          <div className="ew-compass ew-flow">
            <label>
              Live water clock{" "}
              <select
                aria-label="River channel"
                aria-describedby="ew-clock-reading"
                value={channel}
                onChange={(e) => tune(e.target.value)}
              >
                {!channels.some((r) => r.id === channel) && (
                  <option value={channel} disabled>
                    {channel} · unavailable
                  </option>
                )}
                {channels.map((r) => (
                  <option key={r.id} value={r.id}>
                    {instrumentCaption(r, r.id === channel)}
                  </option>
                ))}
              </select>
              <span className="ew-sr" id="ew-clock-reading">
                {channels.find((r) => r.id === channel)?.reading}
              </span>
            </label>
            <button onClick={() => props.unfold(true)}>
              Unroll register <ArrowRight />
            </button>
          </div>
        )}
        {!folio && stage.stats?.software && overview && (
          <span className="ew-soft">
            Software rendering · Use Folio to save CPU
          </span>
        )}
        {overview && (
          <>
            {folio && !device && (
              <div className="ew-index">
                {stones.map((r) => (
                  <button
                    key={r.id}
                    aria-pressed={r.id === selected}
                    data-relic={r.id}
                    onClick={() => {
                      origin.current = { id: r.id, page };
                      select(r.id);
                    }}
                  >
                    <Entry r={r} />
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
              <span className="ew-shelf">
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
                      {instrumentCaption(r, !folio && r.id === device?.id)}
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
              </span>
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
      {page === 4 && !full ? (
        <Workshop
          {...{
            p,
            change,
            observation: props.observation,
            folio,
            motion: input.motion,
            software: !!stage.stats?.software,
          }}
        />
      ) : (
        opened && (
          <Ledger
            {...props}
            r={device}
            detailPage={detailPage}
            turn={turnLeaf}
          />
        )
      )}
    </div>
  );
}
