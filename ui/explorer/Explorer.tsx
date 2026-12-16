import {
  type ComponentType,
  memo,
  useEffect,
  useMemo,
  useState,
  useSyncExternalStore,
} from "react";
import {
  Activity,
  ChartSpline,
  Database,
  FolderOpen,
  Gauge,
  ListTree,
  Save,
  Trash2,
  Workflow,
} from "lucide-react";
import { Book, MAX_LANES } from "./model.ts";
import {
  Session,
  savedKey,
  loadDashboards,
  type Dashboard,
} from "./session.ts";
import { defaultKeys } from "./performance.ts";
import { Catalog } from "./Catalog";
import { Charts } from "./Charts";
import {
  Timeline,
  Providers,
  Overhead,
  Recordings,
  type Recording,
} from "./Panels";
import { Observation } from "./Observation";
import { SlidersHorizontal } from "lucide-react";
import { Directory } from "./DirectoryPane";
import "./explorer.css";

const tabs = [
  "Catalog",
  "Dashboard",
  "Timeline",
  "Providers",
  "Recordings",
  "Overhead",
  "Directory",
  "Observation",
];
const icons = [
  ListTree,
  ChartSpline,
  Activity,
  Database,
  FolderOpen,
  Gauge,
  Workflow,
  SlidersHorizontal,
];
export type ExplorerNavigation = {
  sections: readonly string[];
  active: number;
  laneCount: number;
  available: number;
  open: (index: number) => void;
};
type Props = {
  navigation?: ComponentType<ExplorerNavigation>;
  session: Session;
  visible: boolean;
  animate: boolean;
  inspect: (id: string) => void;
  observationRequest?: number;
  powerLane?: string;
};
export const Explorer = memo(function Explorer({
  navigation: Navigation,
  session,
  visible,
  animate,
  inspect,
  observationRequest,
  powerLane,
}: Props) {
  const [tab, go] = useState(powerLane ? tabs.indexOf("Dashboard") : 0),
    [files, update] = useState<Recording[]>([]);
  const [book, show] = useState(session.live);
  const [keys, pin] = useState(() => powerLane ? [powerLane, defaultKeys[0], defaultKeys[2]] : defaultKeys),
    [selected, choose] = useState(defaultKeys[0]);
  const [span, setSpan] = useState(60),
    [dots, setDots] = useState(false);
  const [saved, store] = useState(loadDashboards),
    [name, rename] = useState(""),
    [message, say] = useState("");
  const [refresh, setRefresh] = useState(session.period);
  const version = useSyncExternalStore(session.subscribe, session.catalog);
  const list = useMemo(
    () =>
      [...book.channels.values()].sort(
        (a, b) =>
          Number(a.provider === "Astral Forge UI") -
          Number(b.provider === "Astral Forge UI"),
      ),
    [book, version],
  );
  useEffect(() => {
    if (!visible) return;
    const stop = session.start();
    const end = book.live ? session.monitor.start() : undefined;
    return () => {
      stop();
      end?.();
    };
  }, [session, visible, book]);
  useEffect(
    () => () => {
      session.book = session.live;
      session.live.watch([]);
    },
    [session],
  );
  useEffect(() => {
    book.watch([...keys, selected]);
  }, [keys, selected, book]);
  function switchTo(b: Book) {
    session.book = b;
    show(b);
    go(0);
    say("");
    rename("");
    const series = b.live ? defaultKeys : [...b.channels.keys()].slice(0, 3);
    choose(series[0] ?? "");
    pin(series);
  }
  useEffect(() => {
    if (observationRequest) {
      if (!session.book.live) switchTo(session.live);
      go(tabs.indexOf("Observation"));
    }
  }, [observationRequest, session]);
  function toggle(k: string) {
    say("");
    if (keys.includes(k)) pin(keys.filter((v) => v !== k));
    else if (keys.length < MAX_LANES) pin([...keys, k]);
    else
      say(
        "Remove a metric from Dashboard before adding another. Six lanes are available.",
      );
  }
  function open(k: string) {
    choose(k);
    go(0);
  }
  function write(v: Dashboard[]) {
    try {
      const raw = JSON.stringify(v);
      if (raw.length > 131072) throw new Error();
      localStorage.setItem(savedKey, raw);
      store(v);
      say("Saved dashboard list updated");
    } catch {
      say("Local dashboard storage is unavailable or full.");
    }
  }
  function save() {
    if (!name.trim() || !keys.length)
      return say("Enter a name and add a metric first.");
    const others = saved.filter((d) => d.name !== name.trim());
    if (others.length >= 12)
      return say("Remove a saved dashboard first. Twelve slots are available.");
    write([
      ...others,
      {
        name: name.trim(),
        keys,
        span,
        dots,
        refresh,
        periods: [...book.periods],
      },
    ]);
  }
  function restore(d: Dashboard) {
    rename(d.name);
    pin(d.keys);
    setSpan(d.span);
    setDots(d.dots);
    book.periods = new Map(d.periods);
    session.period = d.refresh;
    setRefresh(d.refresh);
    say("");
  }
  const available = book.live ? tabs.length : tabs.indexOf("Overhead");
  return (
    <div className="explorer">
      {Navigation ? (
        <Navigation
          sections={tabs}
          active={tab}
          laneCount={keys.length}
          available={available}
          open={(index) => {
            go(index);
            say("");
          }}
        />
      ) : (
        <div className="workspace" role="group" aria-label="Telemetry explorer">
          {tabs.map((title, i) => {
            const Icon = icons[i];
            return (
              <button
                key={title}
                aria-pressed={tab === i}
                disabled={i >= available}
                onClick={() => {
                  go(i);
                  say("");
                }}
              >
                <Icon />
                {title}
                {i === 1 && <small>{keys.length}</small>}
              </button>
            );
          })}
        </div>
      )}
      {!book.live && (
        <div className="replaying">
          <span>
            REPLAY · {files.find((f) => f.book === book)?.name}{" "}
            {list.some(
              (s) => s.verification === "Synthetic" || s.origin === "Synthetic",
            )
              ? "· SYNTHETIC"
              : ""}{" "}
            {book.complete === false ? "· INCOMPLETE" : ""}
          </span>
          <button onClick={() => switchTo(session.live)}>Return to live</button>
        </div>
      )}
      {message && <p role="status">{message}</p>}
      <div className="surface" key={tab}>
        {tab === 0 && (
          <Catalog
            {...{
              session,
              animate,
              keys,
              selected,
              choose,
              toggle,
              list,
              inspect,
            }}
          />
        )}
        {tab === 1 && (
          <>
            <div className="row config">
              <select
                aria-label="Chart window"
                value={span}
                onChange={(e) => setSpan(+e.target.value)}
              >
                {[30, 60, 120, 300].map((n) => (
                  <option value={n} key={n}>
                    {n} s
                  </option>
                ))}
              </select>
              <select
                aria-label="Chart style"
                value={dots ? "Dots" : "Line"}
                onChange={(e) => setDots(e.target.value === "Dots")}
              >
                <option>Line</option>
                <option>Dots</option>
              </select>
              {book.live && (
                <>
                  <select
                    aria-label="Visual refresh"
                    value={refresh}
                    onChange={(e) => {
                      session.period = +e.target.value;
                      setRefresh(session.period);
                    }}
                  >
                    {[250, 500, 1000, 2000].map((n) => (
                      <option value={n} key={n}>
                        Refresh · {n} ms
                      </option>
                    ))}
                  </select>
                  <select
                    aria-label="Saved dashboards"
                    value=""
                    onChange={(e) => {
                      if (e.target.value) restore(saved[+e.target.value]);
                    }}
                  >
                    <option value="">Saved dashboards ({saved.length})</option>
                    {saved.map((d, i) => (
                      <option key={d.name} value={i}>
                        {d.name}
                      </option>
                    ))}
                  </select>
                  <input
                    aria-label="Dashboard name"
                    maxLength={40}
                    placeholder="Dashboard name"
                    value={name}
                    onChange={(e) => rename(e.target.value)}
                  />
                  <button onClick={save}>
                    <Save />
                    {saved.some((d) => d.name === name.trim())
                      ? "Update"
                      : "Save"}
                  </button>
                  {saved.some((d) => d.name === name.trim()) && (
                    <button
                      aria-label="Delete dashboard"
                      onClick={() =>
                        write(saved.filter((d) => d.name !== name.trim()))
                      }
                    >
                      <Trash2 />
                    </button>
                  )}
                </>
              )}
            </div>
            <Charts {...{ session, keys, span, dots }} remove={toggle} />
          </>
        )}
        {tab === 2 && <Timeline {...{ session, open }} />}
        {tab === 3 && <Providers {...{ session, open }} />}
        {tab === 4 && (
          <Recordings {...{ files, update, book }} load={switchTo} />
        )}
        {tab === 7 && <Observation session={session} />}
        {tab === 6 && <Directory {...{ session, visible }} />}
        {tab === 5 && <Overhead {...{ session, open }} />}
      </div>
    </div>
  );
});
