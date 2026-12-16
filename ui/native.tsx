import {
  useEffect,
  useCallback,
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
  ScanLine,
  ArrowUpRight,
  Radio,
  PlugZap,
  type LucideIcon,
} from "lucide-react";
import { Title, ParticleBar } from "motion-kit";
import { WindowControls } from "./window";
import { Explorer } from "./explorer/Explorer";
import { graphicsView, type GraphicsView } from "./graphics";
import { Session } from "./explorer/session";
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
  Sky,
} from "./ignition";
import "./starforge.css";
import "./appearance.css";
import "./finish.css";
import { useParallax } from "./parallax";
import { Gallery, usePresentation } from "./universes/Gallery";
import { Diagnostics } from "./universes/Diagnostics";
import { Windrose } from "./universes/emberwild/Windrose";
import { RiverIndex } from "./universes/emberwild/RiverIndex";
import { Experience } from "./universes/emberwild/Experience";
import { initial } from "./universes/emberwild/Stage";
import { bind, identity } from "./universes/emberwild/bindings";
import {
  universes,
  routes,
  type Universe,
  type SceneInput,
} from "./universes/registry";
import "./universes/worlds.css";
import "./universes/emberwild/identity.css";
import "./universes/emberwild/keepsakes.css";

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
const sceneKeys = new Set([...nodes.map((n) => n.key), "write", "tx"]);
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
  globe: boolean;
  depth: boolean;
  explore: (n: Node) => void;
  environment: React.ReactNode;
  capabilities: Record<string, { status: string; activity?: number }>;
  children: React.ReactNode;
}>;
const pages = routes.slice(0, 4).map((key) => universes.astral.pages[key]);
const icons = [Orbit, Layers, Activity, History];
const notes: Record<string, string> = {
  busy: "Reported frequency is a Windows counter. Effective clocks and die temperature are unavailable.",
  read: "Windows physical disk numbers can change after reconnecting a drive. Rates include cached activity.",
  temp: "Graphics checks NVIDIA temperature alongside watts. Windows node temperatures can take over a minute.",
  rx: "Network rates exclude loopback and filter copies. Virtual adapters remain included. Arrows show receive and transmit activity.",
  npuW: "Meter only. Zero can reflect reporting limits. Neural engine utilization is unavailable.",
};
function useFeed(session: Session) {
  const [s, set] = useState<Snapshot>();
  const [graphics, project] = useState<GraphicsView>();
  const [elapsed, tick] = useState(0);
  const [publication, published] = useState({ count: 0, transit: 0 });
  const [frames, record] = useState<Frame[]>([]);
  const [error, fail] = useState("");
  const [visible, show] = useState(!document.hidden);
  const [blurred, blur] = useState(false);
  const [reduce, motion] = useState(
    matchMedia("(prefers-reduced-motion: reduce)").matches,
  );
  useEffect(() => {
    let pending = false,
      received = performance.now(),
      active = true,
      suspended = false,
      generation = 0,
      wakeAfterPending = false,
      minimized = false,
      prev: Batch | undefined;
    const poll = async () => {
      if (document.hidden || suspended || !active) return;
      tick(performance.now() - received);
      if (pending) return;
      pending = true;
      const ticket = generation,
        requested = performance.now();
      const current = () =>
        active && ticket === generation && !suspended && !document.hidden;
      try {
        const next = await invoke<Snapshot>("snapshot");
        if (!current()) return;
        minimized = !!next.minimized;
        if (minimized) {
          show(false);
          return;
        }
        // Native age excludes the time waiting on IPC.
        const transit = performance.now() - requested;
        session.ingest({ ...next, age: next.age + Math.ceil(transit) });
        // The projection is view-only. Keep the original snapshot and its
        // History keys intact, including the inactive NVML metrics.
        let view: GraphicsView | undefined;
        if (
          session.overview &&
          session.book.live &&
          next.observation &&
          !next.paused
        ) {
          await session.pull();
          if (!current()) return;
          if (session.overview && session.book.live && !session.pending)
            view = graphicsView(
              session.live,
              session.stream,
              performance.now(),
            );
        }
        // Do not refresh the displayed sample's clock while another
        // projection is pending. Charge the full round trip to its batch.
        received = requested;
        tick(performance.now() - requested);
        // Wake rendering with the replacement publication, never with the
        // suspended batch. A genuinely stale replacement stays stale.
        published(({ count }) => ({
          count: count + 1,
          transit: Math.ceil(transit),
        }));
        show(true);
        project(view);
        set(next);
        fail("");
        const b =
          next.latest && view
            ? {
                ...next.latest,
                metrics: { ...next.latest.metrics, ...view.gauges },
              }
            : next.latest;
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
          prev.metrics.gpu?.device !== b.metrics.gpu?.device ||
          prev.metrics.igpu?.device !== b.metrics.igpu?.device ||
          prev.metrics.temp?.device !== b.metrics.temp?.device ||
          prev.metrics.temp?.source !== b.metrics.temp?.source;
        // The scene never reads the full catalog. Keep its 30-second buffer small.
        const frame: Frame = { t: b.utc / 1000, gap };
        for (const k in b.metrics) {
          const disk = k.startsWith("disk.") && k.endsWith(".read");
          if (disk && prev?.metrics[k]?.device !== b.metrics[k].device)
            frame.gap = true;
          if (sceneKeys.has(k) || disk) frame[k] = b.metrics[k].value;
        }
        prev = b;
        record((a) => [
          ...a.filter((f) => f.t < frame.t && f.t > frame.t - 30),
          frame,
        ]);
      } catch {
        if (!current()) return;
        if (!minimized) show(true);
        session.fail("Sentinel unavailable");
        fail("Sentinel unavailable · retrying");
      } finally {
        pending = false;
        if (wakeAfterPending) {
          wakeAfterPending = false;
          void poll();
        }
      }
    };
    const visibility = () => {
      if (document.hidden || suspended) {
        // Also invalidate a response still in transit if the window is
        // restored before it resolves. Coalesce any number of wake events.
        generation++;
        wakeAfterPending = false;
        show(false);
      } else if (pending) {
        tick(performance.now() - received);
        wakeAfterPending = true;
      } else void poll();
    };
    const media = matchMedia("(prefers-reduced-motion: reduce)");
    media.onchange = () => motion(media.matches);
    function suspend() {
      suspended = true;
      visibility();
    }
    function resumeView(unfocused: boolean) {
      blur(unfocused);
      // Ordinary resizes also deliver a native visibility update. They
      // must never accelerate the shared snapshot or projection cadence.
      if (!suspended && !minimized) return;
      suspended = false;
      minimized = false;
      visibility();
    }
    function restore() {
      resumeView(false);
    }
    function loseFocus() {
      // A visible second monitor and the open tray menu still need
      // live numbers and control state, even with ambient motion stopped.
      resumeView(true);
    }
    function documentVisibility() {
      // Showing a hidden HWND can restore WebView visibility without a
      // resize or a new Focused(true). Confirm it with a native snapshot.
      if (!document.hidden) suspended = false;
      visibility();
    }
    function diagnostics() {
      if (location.hash === "#diagnostics") {
        const panel =
          document.querySelector<HTMLDetailsElement>("footer details");
        if (panel) {
          panel.open = true;
          panel.scrollIntoView({ block: "nearest" });
        }
      }
    }
    diagnostics();
    window.addEventListener("hashchange", diagnostics);
    window.addEventListener("forge-suspend", suspend);
    window.addEventListener("forge-blur", loseFocus);
    window.addEventListener("forge-restore", restore);
    document.addEventListener("visibilitychange", documentVisibility);
    const timer = setInterval(poll, 1000);
    void poll();
    return () => {
      active = false;
      clearInterval(timer);
      media.onchange = null;
      window.removeEventListener("hashchange", diagnostics);
      window.removeEventListener("forge-suspend", suspend);
      window.removeEventListener("forge-blur", loseFocus);
      window.removeEventListener("forge-restore", restore);
      document.removeEventListener("visibilitychange", documentVisibility);
    };
  }, [session]);
  return {
    s,
    graphics,
    frames,
    visible,
    blurred,
    reduce,
    error,
    state:
      error && status(s, elapsed) !== "Stale"
        ? "Disconnected"
        : status(s, elapsed),
    elapsed,
    publication,
  };
}
type Metrics = Record<string, Metric>;
const channelOrder = new Intl.Collator("en", { numeric: true });
function byChannel(metrics: Metrics) {
  return Object.entries(metrics).sort(([a], [b]) => channelOrder.compare(a, b));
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
function Usage({
  metric,
  node,
  animate,
}: {
  metric?: Metric;
  node: Node;
  animate: boolean;
}) {
  const value = metric?.value;
  if (
    metric?.unit !== "%" ||
    value == null ||
    !Number.isFinite(value) ||
    value < 0 ||
    value > 100 ||
    !["Measured", "Derived"].includes(metric.quality)
  )
    return null;
  return (
    <div className="usage" aria-hidden="true" data-meter={node.key}>
      {animate ? (
        <ParticleBar value={value} color={node.color} />
      ) : (
        <div className="stillBar">
          <div style={{ height: value + "%" }} />
        </div>
      )}
    </div>
  );
}

function App() {
  const [session] = useState(() => new Session());
  const {
    s,
    state,
    visible,
    blurred,
    reduce,
    frames: history,
    error,
    elapsed,
    publication,
    graphics,
  } = useFeed(session);
  const [page, go] = useState(0),
    [n, choose] = useState(nodes[1]),
    [still, pause] = useState(false),
    [compact, lower] = useState(false);
  const { p, change, failure } = usePresentation();
  const wild = p.universe === "emberwild",
    flat = !wild && p.flat;
  const toggle = (flat: boolean) => change({ flat });
  const [stage, notify] = useState(initial);
  const [selection, remember] = useState({ id: "", identity: "", at: 0 });
  const [astralPick, pickAstral] = useState(false);
  function focusRelic(id: string, metric?: Metric) {
    remember({
      id,
      at: performance.now(),
      identity: metric ? identity(metric) : "",
    });
  }
  const selected = selection.id;
  const [transition, recordTransition] = useState<number | null>(null);
  const [study, unfold] = useState(false);
  const [singleLeaf, narrow] = useState(
    () => innerWidth < 880 || innerHeight < 570,
  );
  useEffect(() => {
    const size = () => narrow(innerWidth < 880 || innerHeight < 570);
    window.addEventListener("resize", size);
    return () => window.removeEventListener("resize", size);
  }, []);
  const [chapter, annotate] = useState<SceneInput["chapter"]>();
  const [id, select] = useState("busy");
  const [drive, setDrive] = useState({ key: "", device: "" });
  function focusDrive(key: string) {
    setDrive({ key, device: metrics[key]?.device ?? "" });
  }
  const [request, openSettings] = useState(0);
  const [powerLane, setPowerLane] = useState<string>();
  function observation() {
    unfold(true);
    setPowerLane(undefined);
    openSettings((v) => v + 1);
    go(2);
  }
  function register() {
    openSettings(0);
    setPowerLane(undefined);
    unfold(true);
    go(2);
  }
  const capabilities = useSource(s, state, error);
  const film = useIgnition(
    capabilities,
    visible,
    reduce,
    () => {
      go(0);
      pause(false);
    },
    observation,
  );
  const live = state === "Live",
    atlas = page === 1,
    animate =
      !film.opening &&
      !blurred &&
      live &&
      (!wild || (p.animation && p.profile !== "Gaming")) &&
      moving(visible, reduce, still || film.quiet, flat);
  const gpuFocus = ["gpu", "igpu", "temp"].includes(n.key);
  const graphicsMode = s?.observation?.profile === "Graphics";
  const overview =
    visible &&
    !film.opening &&
    (page !== 2 || wild) &&
    (graphicsMode ||
      gpuFocus ||
      (wild &&
        ["Engineering", "Forensic", "Custom"].includes(
          s?.observation?.profile ?? "",
        )));
  useEffect(
    () => (overview ? session.watchOverview() : undefined),
    [overview, session],
  );
  const [, refresh] = useState(0);
  const now = performance.now();
  const gpu =
    overview && live && session.book.live && graphics
      ? now < graphics.expires
        ? graphics
        : graphicsView(session.live, session.stream, now)
      : undefined;
  useEffect(() => {
    if (!gpu || !Number.isFinite(gpu.expires)) return;
    const timer = setTimeout(
      () => refresh((n) => n + 1),
      Math.max(0, Math.ceil(gpu.expires - performance.now())),
    );
    return () => clearTimeout(timer);
  }, [gpu]);
  const power = gpu?.power;
  const reason = !live ? state : (gpu?.powerStatus ?? "Waiting for NVML");
  const b = s?.latest,
    metrics: Metrics = { ...b?.metrics, ...gpu?.gauges },
    rows = live ? metrics : {};
  // Expiry can fall between two Core ticks. Clear the visible node then,
  // without rewriting the historical values already drawn in the graph.
  const frames =
    graphicsMode && history.length
      ? [
          ...history.slice(0, -1),
          {
            ...history[history.length - 1],
            gpu: rows.gpu?.value ?? null,
            igpu: rows.igpu?.value ?? null,
            temp: rows.temp?.value ?? null,
          },
        ]
      : history;
  if (graphicsMode) {
    for (const key of ["gpu", "igpu", "temp"]) {
      if (gpu?.gauges[key]) continue;
      const isTemp = key === "temp";
      metrics[key] = {
        name: isTemp ? "GPU temperature" : "Busiest engine",
        device: gpu?.devices[isTemp ? "gpu" : key] ?? "pending." + key,
        source: isTemp ? "Graphics" : "Windows DXCore",
        value: null,
        unit: isTemp ? "°C" : "%",
        quality: "Missing",
      };
    }
  }
  const drives = !atlas
    ? []
    : Object.keys(metrics).filter(
        (k) => k.startsWith("disk.") && k.endsWith(".read"),
      );
  const focus =
    atlas &&
    n.key === "read" &&
    drives.includes(drive.key) &&
    metrics[drive.key].device === drive.device
      ? drive.key
      : n.key;
  const m = metrics[focus],
    value = live ? m?.value : null;
  const model = (
    {
      busy: b?.cpu,
      gpu:
        gpu?.labels.gpu ??
        (graphicsMode ? "Waiting for adapter counters" : b?.gpu),
      read:
        focus === "read"
          ? "Physical disks"
          : m?.device.split(".").slice(0, 2).join(" ") + " · " + m?.name,
      rx: "Adapters excluding loopback and filters",
      temp:
        gpu?.labels.temp ??
        (graphicsMode ? "Waiting for a driver report" : "NVML inactive"),
      memory: "Physical memory",
      igpu: gpu?.labels.igpu ?? "Integrated graphics",
      npuW: "Neural processor",
    } as Record<string, string | undefined>
  )[n.key];
  const extras =
    page === 2 || (gpuFocus && !graphicsMode && value == null)
      ? []
      : Object.entries(metrics).filter(
          ([id, v]) =>
            id !== focus &&
            v.device === m?.device &&
            !id.startsWith("lp.") &&
            !["ceiling", "reasons", "die"].includes(id),
        );
  const inspect = useCallback((key: string) => {
    select(key);
    go(3);
  }, []);
  useEffect(() => {
    if (wild || !animate || page >= 2 || compact) return;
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
  }, [animate, page, compact, wild]);
  useEffect(() => {
    const back = (e: KeyboardEvent) => {
      if (
        e.key === "Escape" &&
        !e.defaultPrevented &&
        !film.opening &&
        !document.querySelector("dialog[open]")
      ) {
        const notes = document.querySelector<HTMLDetailsElement>(
          "footer details[open]",
        );
        if (wild && notes) notes.open = false;
        else if (wild && page === 2 && study) unfold(false);
        else if (wild && selected && page < 2) focusRelic("");
        else go(0);
      }
    };
    window.addEventListener("keydown", back);
    return () => window.removeEventListener("keydown", back);
  }, [!!film.opening, wild, selected, page, study]);
  useParallax(!wild && film.depth && animate && !flat && page < 2);
  function explore(node: Node) {
    pickAstral(true);
    choose(node);
    focusDrive("");
    go(1);
  }
  if (film.opening)
    return (
      <>
        {film.opening}
        <WindowControls opening />
      </>
    );
  const style = { "--c": wild ? "#f7cc85" : n.color } as CSSProperties;
  const manifest = universes[p.universe];
  function switchTo(universe: Universe) {
    if (universe === p.universe) return;
    if (page === 2 && universe === "emberwild") unfold(true);
    const at = performance.now();
    if (page === 4) go(0);
    if (universe === "emberwild" && (astralPick || (!selected && page === 1))) {
      focusRelic(focus, metrics[focus]);
    }
    pickAstral(false);
    change({ universe });
    requestAnimationFrame(() => recordTransition(performance.now() - at));
  }
  function selectArtifact(key: string) {
    focusRelic(key, data?.relics.find((r) => r.id === key)?.metric);
    const disk = key.startsWith("disk.");
    const node = nodes.find(
      (node) =>
        node.key ===
        (disk
          ? "read"
          : key === "gpuWatts"
            ? "gpu"
            : key === "cpuW"
              ? "busy"
              : key),
    );
    if (node) {
      choose(node);
      focusDrive(disk ? key : "");
    }
  }
  const data = wild
    ? bind(metrics, state, b?.utc ?? null, gpu, session, b)
    : null;
  const picked = data?.relics.find((r) => r.id === selected)?.metric;
  const sameDevice =
    picked && (!selection.identity || selection.identity === identity(picked));
  const motion = visible && !blurred && !reduce && !still && !film.quiet;
  const title = manifest.pages[routes[page]];
  const observed = frames.flatMap((f) =>
    typeof f[focus] === "number" ? [f[focus] as number] : [],
  );
  return (
    <div
      className={
        "app native " +
        (wild
          ? "emberwild " +
            (singleLeaf ? "ew-leaf-only " : "") +
            (p.contrast ? "ew-contrast " : "")
          : film.depth
            ? "spatial-ui "
            : "") +
        (page === 2 ? "explorer-page " : "") +
        (compact ? "compact " : "") +
        (animate ? "" : "still")
      }
      data-render={
        wild
          ? visible && stage.stats
            ? "woodland"
            : "suspended"
          : animate && page < 2
            ? "spatial"
            : "suspended"
      }
      data-universe={p.universe}
      data-wild-page={wild ? page : undefined}
      data-profile={p.profile}
      data-visible={visible}
      data-publication={publication.count}
      data-transit-ms={publication.transit}
      data-displayed-age-ms={s?.latest ? Math.ceil(s.age + elapsed) : undefined}
      style={{ ...atmosphere, "--ew-scale": p.scale / 100 } as CSSProperties}
      data-release={film.report?.renderer?.residual?.geometries}
      data-textures={film.report?.renderer?.residual?.textures}
    >
      <header data-tauri-drag-region="deep">
        <div className="brand">
          <img
            draggable={false}
            className="symbol"
            alt="Astral Forge"
            src={emblem}
          />
          <img
            draggable={false}
            className="wordmark"
            alt="Astral Forge"
            src={logo}
          />
        </div>
        <Gallery p={p} choose={switchTo} saveError={failure} />
        {wild ? (
          <Windrose
            page={page}
            travel={(i) => {
              setPowerLane(undefined);
              openSettings(0);
              unfold(false);
              if (i === 3 && graphicsMode && gpuFocus) select(n.key);
              go(i);
            }}
          />
        ) : (
          <nav aria-label="Observatory">
            {pages.map((name, i) => {
              const Icon = icons[i];
              return (
                <button
                  key={name}
                  aria-pressed={page === i}
                  onClick={() => {
                    openSettings(0);
                    setPowerLane(undefined);
                    if (i === 3 && graphicsMode && gpuFocus) select(n.key);
                    go(i);
                  }}
                >
                  <Icon />
                  {wild
                    ? ["Sanctuary", "Archive", "River", "Chronicle"][i]
                    : name}
                </button>
              );
            })}
          </nav>
        )}
        {wild && !reduce && !film.quiet && (
          <button
            className="ew-pause"
            aria-label={still ? "Resume motion" : "Pause motion"}
            onClick={() => pause(!still)}
          >
            {still ? <Play /> : <Pause />}
          </button>
        )}

        {wild && (
          <div className="ew-lamp" data-tauri-drag-region="false">
            <button
              aria-label="Open Workshop almanac"
              title="Workshop · light, motion and sound"
              onClick={() => {
                openSettings(0);
                setPowerLane(undefined);
                go(4);
              }}
            />
          </div>
        )}
        {film.settings}
        <div className="status">
          <strong role="status" className={live ? "on" : ""}>
            {page === 2 ? "Collector · " : ""}
            {state}
          </strong>
          <span>{b ? new Date(b.utc).toLocaleTimeString() : "—"}</span>
        </div>
        <WindowControls />
      </header>
      {!wild && film.depth && (
        <div aria-hidden="true" className="canopy">
          <Sky />
        </div>
      )}
      <main className={page === 2 ? "exploring" : undefined}>
        <article style={style}>
          {!wild && !film.depth && <Sky />}
          {data && (
            <Experience
              input={{
                page,
                trace: frames,
                data,
                visible,
                blurred,
                motion,
                selected: sameDevice ? selected : "",
                selectedAt: selection.at,
                select: selectArtifact,
                preferences: p,
                chapter,
              }}
              {...{ stage, notify, change, title, go, inspect, observation }}
              study={study}
              unfold={unfold}
              register={register}
              graphics={gpu}
              model={selected === focus ? model : undefined}
              powerLane={(key) => {
                unfold(true);
                openSettings(0);
                setPowerLane(key);
                go(2);
              }}
            />
          )}
          {data && data.warnings.length > 0 && (
            <div className="ew-alert" role="alert">
              {data.warnings.join(" · ")}
            </div>
          )}
          <div className="tools" hidden={wild}>
            <div>
              <label>Ignite the Core &nbsp; / &nbsp; 0{page + 1}</label>
              <h1>{page === 2 ? "Telemetry Explorer" : pages[page]}</h1>
            </div>
            {!wild && page < 2 && (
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
            {!wild && !reduce && !film.quiet && (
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
            <Archive
              metrics={metrics}
              id={id}
              select={select}
              graphicsMode={graphicsMode}
              lanes={gpu?.archive}
              activeRun={session.stream.run}
              annotate={annotate}
              chronicle={wild}
            />
          ) : page === 2 ? (
            <Explorer
              navigation={wild ? RiverIndex : undefined}
              powerLane={powerLane}
              observationRequest={request}
              visible={
                visible && (!wild || study || p.folio || !!stage.failure)
              }
              {...{ session, animate, inspect }}
            />
          ) : wild ? null : (
            <div className="camera">
              <Topology
                native
                globe={film.globe}
                depth={film.depth}
                explore={explore}
                environment={
                  <Arrival
                    frame={film.plate}
                    globe={film.globe}
                    depth={film.depth}
                    active={animate}
                  />
                }
                capabilities={capabilities}
                choose={(node) => {
                  choose(node);
                  pickAstral(true);
                }}
                {...{ n, live, flat, animate, compact, atlas }}
                samples={frames}
              >
                {atlas && <Lens n={n} m={rows[focus]} metrics={rows} />}
              </Topology>
            </div>
          )}
        </article>
        {!wild && page !== 2 && (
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
                      onClick={() => {
                        focusDrive(k);
                        pickAstral(true);
                      }}
                    >
                      {k ? "Disk " + k.split(".")[1] : "All disks"}
                    </button>
                  ))}
                </div>
              )}
              <label>{m?.name ?? "Awaiting signal"}</label>
              <div className="number">
                {atlas && (
                  <Usage metric={rows[focus]} node={n} animate={animate} />
                )}
                {fmt(value, n.unit)}
                <small>
                  {value != null ? n.unit : live ? m?.quality : state}
                </small>
              </div>
              {graphicsMode && (n.key === "gpu" || n.key === "temp") && (
                <button
                  className="boardWatts"
                  disabled={!power}
                  title={
                    power
                      ? "Open NVIDIA power in Dashboard · " +
                        power.driver +
                        " · " +
                        new Date(power.observed / 1000).toLocaleTimeString()
                      : reason
                  }
                  onClick={() => {
                    if (!power) return;
                    openSettings(0);
                    setPowerLane(power.key);
                    go(2);
                  }}
                >
                  <PlugZap size={18} />
                  <span>
                    NVIDIA power
                    <small>
                      {power
                        ? "NVML · " + (power.age / 1e6).toFixed(1) + " s ago"
                        : reason}
                    </small>
                  </span>
                  {power && (
                    <b>
                      {power.watts.toFixed(2)} <small>W</small>
                    </b>
                  )}
                </button>
              )}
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
                  {gpu?.ages[focus] != null
                    ? (gpu.ages[focus] / 1e6).toFixed(1) + " s at last check"
                    : b
                      ? ((s!.age + elapsed) / 1000).toFixed(1) +
                        " s at last check"
                      : "Waiting"}
                </span>
              </div>
              {n.key === "gpu" && power?.temperature && (
                <button
                  className="stat"
                  onClick={() => inspect("temp")}
                  title={
                    "NVIDIA NVML · " +
                    new Date(
                      power.temperature.observed / 1000,
                    ).toLocaleTimeString()
                  }
                >
                  <span>NVIDIA GPU · NVML</span>
                  <b>{power.temperature.value} °C</b>
                </button>
              )}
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
              {gpuFocus && s?.observation && (
                <div className="gpu-access">
                  {gpu?.boards.map((board, i) => (
                    <div key={i} className="stat">
                      <span>{board.label}</span>
                      <b title="Most recent Windows device power state">
                        {board.state} · {(board.age / 1e6).toFixed(1)} s
                      </b>
                    </div>
                  ))}
                  <p className="note">
                    {graphicsMode
                      ? "Windows power state · D0 means awake. Engine usage needs consecutive awake samples."
                      : "D0 means awake. Choose Graphics and apply for GPU usage and NVIDIA power."}
                  </p>
                  <button onClick={observation}>
                    Graphics &amp; sensors <ArrowUpRight size={15} />
                  </button>
                </div>
              )}
              {notes[n.key] && !(n.key === "temp" && gpu?.gauges.temp) && (
                <p className="note">{notes[n.key]}</p>
              )}
            </section>
            <div className="source">
              <Activity />
              {m?.source} · {live ? m?.quality : state}
            </div>
            <button
              className="action"
              onClick={() => {
                go(atlas ? 0 : 1);
              }}
            >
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
        )}
      </main>
      {!wild && page !== 2 && (
        <div className="strip">
          {atlas ? (
            <Atlas n={n} metrics={metrics} live={live} inspect={inspect} />
          ) : (
            [nodes[0], nodes[1], nodes[2], nodes[5]].map((node) => (
              <button
                style={{ "--c": node.color } as CSSProperties}
                key={node.key}
                onClick={() => explore(node)}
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
                  {node.key === "gpu" && power && (
                    <span className="stripWatts">
                      {power.watts.toFixed(2)} W
                    </span>
                  )}
                </div>
                <Usage metric={rows[node.key]} node={node} animate={animate} />
                <Trace n={node} samples={frames} />
              </button>
            ))
          )}
        </div>
      )}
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
          <summary title="Diagnostics">Diagnostics</summary>
          <div className="diagnosticSheet">
            {wild && (
              <p>
                {rows.ac?.value == null
                  ? "Power unknown"
                  : rows.ac.value
                    ? "AC"
                    : "Battery"}{" "}
                · {rows.charge?.value ?? "—"}%<br />
                Sentinel · {error || s?.storage || "Starting"} · {s?.saved ?? 0}{" "}
                saved · {s?.dropped ?? 0} dropped
                <br />
                {reduce ? "Reduced motion · " : ""}Close keeps Sentinel in tray
                · Exit there
              </p>
            )}
            <Diagnostics {...{ stage, p, transition }} />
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
