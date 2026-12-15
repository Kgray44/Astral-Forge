import {
  useEffect,
  useState,
  type CSSProperties,
  type ComponentType,
} from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import {
  Activity,
  Layers,
  Orbit,
  History,
  Pause,
  Play,
  LayoutList,
  Search,
  ScanLine,
  ArrowUpRight,
  Radio,
  PlugZap,
  type LucideIcon,
} from "lucide-react";
import { Title, Loads } from "motion-kit";
import { Archive } from "./history";
import {
  status,
  moving,
  type Batch,
  type Metric,
  type Snapshot,
} from "./contract";
import { Topology as Scene, Trace, nativeNodes as layout, fmt } from "./scene";
import "@fontsource-variable/space-grotesk";
import "@fontsource/ibm-plex-mono/latin-400.css";
import "./style.css";
import "./native.css";
import {
  useSource,
  useIgnition,
  Inventory,
  logo,
  emblem,
  Arrival,
  Light,
  atmosphere,
} from "./ignition";
import "./starforge.css";

type Node = {
  key: string;
  label: string;
  Icon: LucideIcon;
  color: string;
  title: string;
  unit: string;
};
type Frame = { t: number; gap: boolean; [id: string]: number | null | boolean };
const nodes = layout as Node[];
const Topology = Scene as ComponentType<{
  samples: Frame[];
  n: Node;
  choose: (n: Node) => void;
  live: boolean;
  flat: boolean;
  animate: boolean;
  compact: boolean;
  atlas: boolean;
  native: boolean;
  environment: React.ReactNode;
  capabilities: Record<string, { status: string; activity?: number }>;
  children: React.ReactNode;
}>;
const pages = ["System Core", "Hardware Atlas", "Signals", "History"];
const icons = [Orbit, Layers, Activity, History];
const notes: Record<string, string> = {
  busy: "Reported frequency is a Windows counter. Effective clocks and die temperature are unavailable.",
  read: "Windows physical disk numbers can change after reconnecting a drive. Rates include cached activity.",
  temp: "NVIDIA GPU sensor. CPU die temperature is unavailable. The unidentified Windows zone is listed separately in Signals.",
  rx: "Non-loopback adapters, including virtual interfaces. Arrows show receive and transmit activity.",
  npuW: "Meter only. Zero can reflect reporting limits. Neural engine utilization is unavailable.",
  igpu: "No verified engine mapping. The generic GPU power channel remains unassigned.",
};
function useFeed() {
  const [s, set] = useState<Snapshot>();
  const [elapsed, tick] = useState(0);
  const [frames, record] = useState<Frame[]>([]);
  const [error, fail] = useState("");
  const [visible, show] = useState(!document.hidden);
  const [reduce, motion] = useState(
    matchMedia("(prefers-reduced-motion: reduce)").matches,
  );
  useEffect(() => {
    let pending = false,
      received = performance.now(),
      active = true,
      minimized = false,
      prev: Batch | undefined;
    const poll = async () => {
      if (document.hidden || !active) return;
      tick(performance.now() - received);
      if (pending) return;
      pending = true;
      const requested = performance.now();
      try {
        const next = await invoke<Snapshot>("snapshot");
        if (!active) return;
        minimized = !!next.minimized;
        show(!minimized && !document.hidden);
        if (minimized || document.hidden) return;
        // Bound age conservatively. A delayed reply must never revive an old sample.
        received = requested;
        tick(performance.now() - requested);
        set(next);
        fail("");
        const b = next.latest;
        if (!b) {
          record([]);
          prev = undefined;
          return;
        }
        if (b.run === prev?.run && b.seq === prev.seq) return;
        const gap =
          b.gap ||
          prev?.run !== b.run ||
          b.seq !== prev.seq + 1 ||
          prev.metrics.gpu?.device !== b.metrics.gpu?.device;
        const frame: Frame = {
          t: b.utc / 1000,
          gap,
          ...Object.fromEntries(
            Object.entries(b.metrics).map(([k, m]) => [k, m.value]),
          ),
        };
        prev = b;
        record((a) => [
          ...a.filter((f) => f.t < frame.t && f.t > frame.t - 30),
          frame,
        ]);
      } catch {
        fail("Sentinel unavailable · retrying");
      } finally {
        pending = false;
      }
    };
    const visibility = () => {
      show(!document.hidden && !minimized);
      void poll();
    };
    const media = matchMedia("(prefers-reduced-motion: reduce)");
    media.onchange = () => motion(media.matches);
    function suspend() {
      minimized = true;
      visibility();
    }
    function restore() {
      minimized = false;
      visibility();
    }
    function diagnostics() {
      if (location.hash === "#diagnostics") {
        const panel = document.querySelector("details");
        if (panel) {
          panel.open = true;
          panel.scrollIntoView({ block: "nearest" });
        }
      }
    }
    diagnostics();
    window.addEventListener("hashchange", diagnostics);
    window.addEventListener("forge-suspend", suspend);
    window.addEventListener("forge-restore", restore);
    document.addEventListener("visibilitychange", visibility);
    const timer = setInterval(poll, 1000);
    void poll();
    return () => {
      active = false;
      clearInterval(timer);
      media.onchange = null;
      window.removeEventListener("hashchange", diagnostics);
      window.removeEventListener("forge-suspend", suspend);
      window.removeEventListener("forge-restore", restore);
      document.removeEventListener("visibilitychange", visibility);
    };
  }, []);
  return {
    s,
    frames,
    visible,
    reduce,
    error,
    state:
      error && status(s, elapsed) !== "Stale"
        ? "Disconnected"
        : status(s, elapsed),
    elapsed,
  };
}
type Metrics = Record<string, Metric>;
const channelOrder = new Intl.Collator("en", { numeric: true });
function byChannel(metrics: Metrics) {
  return Object.entries(metrics).sort(([a], [b]) => channelOrder.compare(a, b));
}
function Signals({
  metrics,
  live,
  animate,
  inspect,
}: {
  metrics: Metrics;
  live: boolean;
  animate: boolean;
  inspect: (id: string) => void;
}) {
  const [filter, search] = useState("");
  const rows = Object.entries(metrics).filter(([id, m]) =>
    [id, m.device, m.name, m.unit, m.source, m.quality]
      .join(" ")
      .toLowerCase()
      .includes(filter.toLowerCase()),
  );
  const [cpu, gpu, ram] = ["busy", "gpu", "memory"].map(
    (k) => metrics[k]?.value,
  );
  return (
    <div className="signals">
      <div className="filter">
        <Search />
        <input
          aria-label="Search metrics"
          placeholder="Search metrics, devices, sources or quality"
          value={filter}
          onChange={(e) => search(e.target.value)}
        />
      </div>
      {animate &&
        live &&
        !filter &&
        cpu != null &&
        gpu != null &&
        ram != null && <Loads {...{ cpu, gpu, ram }} />}
      {!rows.length && (
        <p>{filter ? "No matching signals" : "Waiting for Sentinel…"}</p>
      )}
      {rows.map(([k, m]) => (
        <button
          className="stat signal"
          key={k}
          onClick={() => inspect(k)}
          title="Inspect history"
        >
          <div>
            {m.name}
            <small>
              {k} · {m.device}
            </small>
          </div>
          <span>
            {m.source}
            <small>{live ? m.quality : "Last sample"}</small>
          </span>
          <b>
            {live ? (m.value ?? "—") : "—"} {m.unit}
          </b>
          <History />
        </button>
      ))}
    </div>
  );
}
function Lens({ n, m, metrics }: { n: Node; m?: Metric; metrics: Metrics }) {
  const entries = byChannel(metrics).filter(([id, v]) =>
    n.key === "busy"
      ? id.startsWith("lp.")
      : n.key === "read"
        ? id.startsWith("disk.") &&
          v.unit === "MiB/s" &&
          (m?.device === "storage" || v.device === m?.device)
        : v.device === m?.device && v.unit === "%",
  );
  return (
    <div className={"lens lens-" + n.key} key={n.key}>
      <n.Icon />
      <label>
        {m?.device.startsWith("disk.")
          ? m.device.split(".").slice(0, 2).join(" ")
          : n.label}
      </label>
      <strong>
        {fmt(m?.value, n.unit)}{" "}
        <small>{m?.value == null ? "N/A" : n.unit}</small>
      </strong>
      {n.key === "gpu" &&
      metrics.vtotal?.value &&
      metrics.vram?.value != null ? (
        <small>
          VRAM {Math.round((100 * metrics.vram.value) / metrics.vtotal.value)}%
        </small>
      ) : entries.length > 1 ? (
        <div className="matrix">
          {entries.slice(0, 32).map(([id, v]) => (
            <i
              key={id}
              style={{
                opacity:
                  v.value == null
                    ? 0
                    : 0.17 +
                      0.83 *
                        Math.min(1, v.value / (v.unit === "%" ? 100 : 250)),
              }}
            />
          ))}
        </div>
      ) : (
        <small>{m?.quality ?? "No sample"}</small>
      )}
    </div>
  );
}
function App() {
  const { s, state, visible, reduce, frames, error, elapsed } = useFeed();
  const [page, go] = useState(0),
    [n, choose] = useState(nodes[1]),
    [flat, toggle] = useState(false),
    [still, pause] = useState(false),
    [compact, lower] = useState(false);
  const [id, select] = useState("busy");
  const [drive, focusDrive] = useState("");
  const capabilities = useSource(s, state, error);
  const film = useIgnition(capabilities, visible, reduce, () => {
    go(0);
    toggle(false);
    pause(false);
  });
  const live = state === "Live",
    atlas = page === 1,
    animate =
      !film.opening &&
      live &&
      moving(visible, reduce, still || film.quiet, flat);
  const b = s?.latest,
    metrics = b?.metrics ?? {},
    rows = live ? metrics : {};
  const drives = Object.keys(metrics).filter(
    (k) => k.startsWith("disk.") && k.endsWith(".read"),
  );
  const focus =
    atlas && n.key === "read" && drives.includes(drive) ? drive : n.key;
  const m = metrics[focus],
    value = live ? m?.value : null;
  const model = (
    {
      busy: b?.cpu,
      gpu: b?.gpu,
      read:
        focus === "read"
          ? "Physical disks"
          : m?.device.split(".").slice(0, 2).join(" ") + " · " + m?.name,
      rx: "Adapters excluding loopback and filters",
      temp: b?.gpu,
      memory: "Physical memory",
      igpu: "Integrated graphics",
      npuW: "Neural processor",
    } as Record<string, string | undefined>
  )[n.key];
  const extras = Object.entries(metrics).filter(
    ([id, v]) =>
      id !== focus &&
      v.device === m?.device &&
      !id.startsWith("lp.") &&
      !["ceiling", "reasons", "die"].includes(id),
  );
  function inspect(key: string) {
    select(key);
    go(3);
  }
  useEffect(() => {
    if (!animate || page >= 2 || compact) return;
    let id = 0,
      count = 0,
      start = performance.now();
    function check(t: number) {
      count++;
      if (t - start < 4000) id = requestAnimationFrame(check);
      else if (count < 150) lower(true);
    }
    id = requestAnimationFrame(check);
    return () => cancelAnimationFrame(id);
  }, [animate, page, compact]);
  useEffect(() => {
    const back = (e: KeyboardEvent) => {
      if (
        e.key === "Escape" &&
        !film.opening &&
        !document.querySelector("dialog[open]")
      )
        go(0);
    };
    window.addEventListener("keydown", back);
    return () => window.removeEventListener("keydown", back);
  }, [!!film.opening]);
  if (film.opening) return film.opening;
  const style = { "--c": n.color } as CSSProperties;
  const observed = frames.flatMap((f) =>
    typeof f[focus] === "number" ? [f[focus] as number] : [],
  );
  return (
    <div
      className={"app native" + (animate ? "" : " still") + (compact ? " compact" : "")}
      data-render={animate && page < 2 ? "spatial" : "suspended"}
      data-visible={visible}
      style={atmosphere as CSSProperties}
      data-release={film.report?.renderer?.residual?.geometries}
      data-textures={film.report?.renderer?.residual?.textures}
    >
      <header>
        <div className="brand">
          <img className="symbol" alt="Astral Forge" src={emblem} />
          <img className="wordmark" alt="Astral Forge" src={logo} />
        </div>
        <nav aria-label="Observatory">
          {pages.map((name, i) => {
            const Icon = icons[i];
            return (
              <button
                key={name}
                aria-pressed={page === i}
                onClick={() => go(i)}
              >
                <Icon />
                {name}
              </button>
            );
          })}
        </nav>
        {film.settings}
        <div className="status">
          <strong role="status" className={live ? "on" : ""}>
            {state}
          </strong>
          <span>{b ? new Date(b.utc).toLocaleTimeString() : "—"}</span>
        </div>
      </header>
      <main>
        <article style={style}>
          <div className="tools">
            <div>
              <label>Ignite the Core &nbsp; / &nbsp; 0{page + 1}</label>
              <h1>{pages[page]}</h1>
            </div>
            {page < 2 && (
              <div className="switch">
                {["Spatial", "Flat"].map((l, i) => (
                  <button
                    key={l}
                    aria-label={l}
                    aria-pressed={flat === !!i}
                    onClick={() => toggle(!!i)}
                  >
                    {i ? <LayoutList /> : <Orbit />}
                    {l}
                  </button>
                ))}
              </div>
            )}
            {!reduce && !film.quiet && (
              <button
                className="motion"
                onClick={() => pause(!still)}
                title={still ? "Resume motion" : "Pause motion"}
                aria-label={still ? "Resume motion" : "Pause motion"}
              >
                {still ? <Play /> : <Pause />}
              </button>
            )}
          </div>
          {page === 3 ? (
            <Archive metrics={metrics} id={id} select={select} />
          ) : page === 2 ? (
            <Signals {...{ metrics, animate, live, inspect }} />
          ) : (
            <div className="camera">
              <Topology
                native
                environment={
                  <Arrival
                    frame={film.plate}
                    active={animate}
                    compact={compact}
                  />
                }
                capabilities={capabilities}
                {...{ n, choose, live, flat, animate, compact, atlas }}
                samples={frames}
              >
                {atlas && <Lens n={n} m={rows[focus]} metrics={rows} />}
              </Topology>
            </div>
          )}
        </article>
        <aside style={style}>
          <div className="kicker">
            <ScanLine />
            {atlas ? "Hardware Atlas" : "Live inspector"}
            <span>0{nodes.indexOf(n) + 1} / 08</span>
          </div>
          <section key={n.key}>
            <div className="name">
              <i>
                <n.Icon />
              </i>
              <div>
                <h2>{animate ? <Title text={n.title} /> : n.title}</h2>
                <p>{model}</p>
              </div>
            </div>
            {atlas && n.key === "read" && drives.length > 0 && (
              <div className="drives">
                {["", ...drives].map((k) => (
                  <button
                    key={k}
                    aria-pressed={focus === (k || "read")}
                    onClick={() => focusDrive(k)}
                  >
                    {k ? "Disk " + k.split(".")[1] : "All disks"}
                  </button>
                ))}
              </div>
            )}
            <label>{m?.name ?? "Awaiting signal"}</label>
            <div className="number">
              {fmt(value, n.unit)}
              <small>
                {value != null ? n.unit : live ? m?.quality : state}
              </small>
            </div>
            <div className="graph">
              <Trace n={{ ...n, key: focus }} samples={frames} />
            </div>
            <div className="ticks">
              <span>
                {observed.length
                  ? "30 s · " +
                    fmt(Math.min(...observed), n.unit) +
                    " – " +
                    fmt(Math.max(...observed), n.unit)
                  : "−30 s"}
              </span>
              <span>
                {b
                  ? ((s!.age + elapsed) / 1000).toFixed(1) + " s at last check"
                  : "Waiting"}
              </span>
            </div>
            {extras.map(([id, v]) => (
              <button key={id} className="stat" onClick={() => inspect(id)}>
                <span>{v.name}</span>
                <b>
                  {fmt(rows[id]?.value, v.unit)} {v.unit}
                </b>
              </button>
            ))}
            {n.key === "gpu" &&
            rows.vtotal?.value &&
            rows.vram?.value != null ? (
              <div className="meter">
                <div
                  style={{
                    width: (100 * rows.vram.value) / rows.vtotal.value + "%",
                  }}
                />
              </div>
            ) : null}
            {notes[n.key] && <p className="note">{notes[n.key]}</p>}
          </section>
          <div className="source">
            <Activity />
            {m?.source} · {live ? m?.quality : state}
          </div>
          <button className="action" onClick={() => go(atlas ? 0 : 1)}>
            {animate ? (
              <Light text={atlas ? "Return to core" : "Explore in Atlas"} />
            ) : atlas ? (
              "Return to core"
            ) : (
              "Explore in Atlas"
            )}
            <ArrowUpRight />
          </button>
        </aside>
      </main>
      <div className="strip">
        {atlas ? (
          <Atlas n={n} metrics={metrics} live={live} inspect={inspect} />
        ) : (
          [nodes[0], nodes[1], nodes[2], nodes[5]].map((node) => (
            <button
              style={{ "--c": node.color } as CSSProperties}
              key={node.key}
              onClick={() => {
                choose(node);
                go(1);
              }}
            >
              <div>
                <label>
                  <node.Icon />
                  {node.label}
                </label>
                <b>
                  {fmt(rows[node.key]?.value, node.unit)}{" "}
                  <small>{node.unit}</small>
                </b>
              </div>
              <Trace n={node} samples={frames} />
            </button>
          ))
        )}
      </div>
      <footer>
        <span>
          <PlugZap />
          {rows.ac?.value == null
            ? "Power unknown"
            : rows.ac.value
              ? "AC"
              : "Battery"}{" "}
          · {rows.charge?.value ?? "—"}%
        </span>
        <span>
          <Radio />
          Sentinel · {error || s?.storage || "Starting"} · {s?.saved ?? 0} saved
          · {s?.dropped ?? 0} dropped
        </span>
        <span>
          {reduce ? "Reduced motion · " : ""}Close keeps Sentinel in tray · Exit
          there
        </span>
        <details>
          <summary>Diagnostics</summary>
          <div className="diagnosticSheet">
            <Inventory data={capabilities} />
            <p>
              Schema {b?.version} · run {b?.run} · sample {b?.seq} · interval{" "}
              {b?.interval} ms
              <br />
              Last acquisition ·{" "}
              {s?.acquisition_us == null
                ? "—"
                : (s.acquisition_us / 1000).toFixed(3) + " ms elapsed"}{" "}
              ·{" "}
              {b?.interval
                ? (1000 / b.interval).toFixed(2) + " Hz"
                : "Warming up"}
              <br />
              UTC {b && new Date(b.utc).toISOString()} · uptime {b?.mono} ms
              <br />
              Estimated boot {b && new Date(b.boot).toISOString()}
              <br />
              History · {s?.days} days / {s?.mib} MiB · {s?.faults} collector
              faults
              <br />
              Tray menu to pause, resume, delete or exit. Read only.
            </p>
          </div>
        </details>
      </footer>
    </div>
  );
}
function Atlas({
  n,
  metrics,
  live,
  inspect,
}: {
  n: Node;
  metrics: Metrics;
  live: boolean;
  inspect: (k: string) => void;
}) {
  const devices = [
    ...new Set(
      Object.values(metrics)
        .map((m) => m.device)
        .filter((d) => d.startsWith("disk.")),
    ),
  ];
  const items = byChannel(metrics).filter(([k, m]) =>
    n.key === "busy"
      ? k.startsWith("lp.")
      : n.key === "read"
        ? devices.includes(m.device)
        : m.device === metrics[n.key]?.device,
  );
  return (
    <div
      className={"subsystems " + n.key}
      style={{ "--c": n.color } as CSSProperties}
    >
      {items.map(([k, m]) => (
        <button key={k} onClick={() => inspect(k)}>
          <label>
            {n.key === "read" ? "Disk " + k.split(".")[1] + " · " : ""}
            {m.name}
          </label>
          <b>
            {fmt(live ? m.value : null, m.unit)} <small>{m.unit}</small>
          </b>
          {live && m.value != null && m.unit === "%" && (
            <div className="meter">
              <div style={{ width: m.value + "%" }} />
            </div>
          )}
        </button>
      ))}
      {!items.length && <p>Device detail unavailable</p>}
    </div>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
