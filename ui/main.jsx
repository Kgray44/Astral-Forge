import {
  Component,
  useEffect,
  useState,
  useMemo,
  useRef,
  useId,
  memo,
} from "react";
import { createRoot } from "react-dom/client";
import {
  Cpu,
  MemoryStick,
  HardDrive,
  Radio,
  Microchip,
  Orbit,
  ScanLine,
  Activity,
  Layers,
  ArrowUpRight,
  LayoutList,
  Thermometer,
  Waypoints,
  Pause,
  Play,
  ArrowLeft,
  CircuitBoard,
  Monitor,
  PlugZap,
  Search,
} from "lucide-react";
import { Globe, Title, Loads } from "motion-kit";
import "@fontsource-variable/space-grotesk";
import "@fontsource/ibm-plex-mono/latin-400.css";
import "./style.css";

const pdh = "Windows PDH",
  nv = "NVIDIA NVML",
  os = "Windows · psutil";
const nodes = [
  [
    "busy",
    "CPU",
    Cpu,
    "#78b8ff",
    25,
    21,
    "Processor",
    "Ryzen AI 7 350",
    "%",
    100,
    pdh,
    "Processor time",
  ],
  [
    "gpu",
    "GPU",
    CircuitBoard,
    "#5ef3ca",
    75,
    21,
    "Discrete GPU",
    "GeForce RTX 5070 Laptop",
    "%",
    100,
    nv,
    "GPU utilization",
  ],
  [
    "memory",
    "Memory",
    MemoryStick,
    "#c4a3ff",
    15,
    49,
    "Memory",
    "Physical memory",
    "%",
    100,
    os,
    "In use",
  ],
  [
    "read",
    "Storage",
    HardDrive,
    "#60e7ec",
    85,
    49,
    "Storage",
    "All disks · aggregate",
    "MiB/s",
    250,
    os,
    "Read rate",
  ],
  [
    "rx",
    "Network",
    Radio,
    "#7ecaff",
    25,
    78,
    "Network",
    "All interfaces",
    "MiB/s",
    16,
    os,
    "Receive rate",
  ],
  [
    "zone",
    "Thermal",
    Thermometer,
    "#ffb880",
    75,
    78,
    "Thermal zone",
    "ACPI zone · TZ01",
    "°C",
    100,
    pdh,
    "Zone temperature",
  ],
  [
    "npuW",
    "NPU",
    Waypoints,
    "#bca5ff",
    50,
    89,
    "Neural processor",
    "NPU compute accelerator",
    "W",
    10,
    pdh,
    "NPU meter",
  ],
  [
    "igpu",
    "iGPU",
    Microchip,
    "#94deff",
    50,
    10,
    "Integrated GPU",
    "Radeon 860M",
    "%",
    100,
    pdh,
    "Engine load",
  ],
].map(
  ([
    key,
    label,
    Icon,
    color,
    x,
    y,
    title,
    model,
    unit,
    scale,
    source,
    metric,
  ]) => ({
    key,
    label,
    Icon,
    color,
    x,
    y,
    title,
    model,
    unit,
    scale,
    source,
    metric,
  }),
);
const extra = {
  busy: [
    ["cpuW", "CPU power", "W", pdh],
    ["apuW", "APU power", "W", pdh],
    ["mhz", "Reported frequency", "MHz", pdh],
  ],
  gpu: [
    ["temp", "Temperature", "°C", nv],
    ["power", "Board power", "W", nv],
    ["graphics", "Graphics clock", "MHz", nv],
    ["vram", "VRAM used", "MiB", nv],
    ["vtotal", "VRAM total", "MiB", nv],
  ],
  memory: [
    ["free", "Available", "MiB", os],
    ["total", "Usable", "MiB", os],
  ],
  read: [["write", "Write rate", "MiB/s", os]],
  rx: [["tx", "Transmit rate", "MiB/s", os]],
  zone: [
    ["limit", "Passive limit", "%", pdh],
    ["throttle", "Throttle flags", "", pdh],
  ],
};
const notes = {
  busy: "Frequency is the Windows reported counter, not an effective core clock.",
  zone: "Zone identity is unconfirmed. CPU die and fan RPM unavailable. Cooling tray absent per owner.",
  igpu: "Energy Meter exposes a GPU channel. Adapter attribution is unverified. Engine load unavailable.",
  npuW: "Power channel only. Zero may reflect reporting limits. Engine utilization unavailable.",
  rx: "Includes virtual adapters. Router characterization deferred.",
  read: "Cached operations can affect observed rates. Drive temperatures denied.",
};
const all = [
  ...nodes.map((n) => [n.key, n.metric, n.unit, n.source]),
  ...Object.values(extra).flat(),
  ["charge", "Battery charge", "%", os],
  ["systemW", "System meter · unverified", "W", pdh],
  ["igpuW", "Unassigned GPU meter", "W", pdh],
  ["reasons", "Clock reason mask", "", nv],
  ["ceiling", "GPU maximum threshold", "°C", nv],
];
const fmt = (v, u) =>
  v == null
    ? "—"
    : v.toFixed(["MHz", "MiB", ""].includes(u) ? 0 : u === "MiB/s" ? 2 : 1);
const plots = [nodes[0], nodes[1], nodes[2], nodes[5]];
const empty = {};
function Trace({ n, samples, big = false }) {
  const id = useId();
  const high = ["%", "°C"].includes(n.unit)
    ? 100
    : Math.max(1, ...samples.map((d) => d[n.key] || 0)) * 1.1;
  const groups = [];
  let last;
  for (const d of samples) {
    if (d[n.key] == null) {
      last = null;
      continue;
    }
    if (!last || d.t - last > 2.4) groups.push([]);
    groups
      .at(-1)
      .push([300 + (d.t - samples.at(-1).t) * 10, 96 - (92 * d[n.key]) / high]);
    last = d.t;
  }
  return (
    <svg
      className="trace"
      viewBox="0 0 302 100"
      preserveAspectRatio="none"
      aria-hidden
    >
      <defs>
        <linearGradient id={id} x2="0" y2="1">
          <stop stopColor={n.color} stopOpacity=".4" />
          <stop offset="1" stopColor={n.color} stopOpacity="0" />
        </linearGradient>
      </defs>
      {groups.map((g, i) => (
        <g key={i}>
          <polygon
            points={
              g[0][0] + ",100 " + g.join(" ") + " " + g.at(-1)[0] + ",100"
            }
            fill={"url(#" + id + ")"}
          />
          <polyline
            points={g.join(" ")}
            fill="none"
            stroke={n.color}
            strokeWidth="1.65"
            vectorEffect="non-scaling-stroke"
          />
          <circle cx={g.at(-1)[0]} cy={g.at(-1)[1]} r="2.7" fill={n.color} />
        </g>
      ))}
    </svg>
  );
}

class SafeGlobe extends Component {
  state = { error: false };
  static getDerivedStateFromError() {
    return { error: true };
  }
  render() {
    return this.state.error ? null : this.props.children;
  }
}
const Sky = memo(function Sky() {
  const stars = useMemo(() => {
    let seed = 44;
    const rand = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
    return Array.from({ length: 1800 }, (_, i) => {
      const t = rand() * 6.28,
        r = rand() ** 2 * 100 + 110;
      const cloud = i > 900;
      const x = cloud ? 400 + r * Math.cos(t) : rand() * 800,
        y = cloud ? 300 + r * Math.sin(t) * 0.39 : rand() * 600;
      return (
        <circle
          key={i}
          cx={x}
          cy={y}
          r={rand() ** 4 * 1.1 + 0.24}
          opacity={rand() * 0.76}
          fill={i % 3 ? "#b1daff" : "#ad93ff"}
        />
      );
    });
  }, []);
  return (
    <svg
      className="sky"
      viewBox="0 0 800 600"
      preserveAspectRatio="xMidYMid slice"
      aria-hidden
    >
      <g transform="rotate(-17 400 300)">{stars}</g>
    </svg>
  );
});
// Composite small particles independently of the full SVG. Adjust speed in
// place to avoid restarting each path when a fresh sample arrives.
function Pulse({ m, value }) {
  const ref = useRef(),
    animation = useRef();
  useEffect(() => {
    const el = ref.current;
    const observer = new ResizeObserver(([entry]) => {
      const { width, height } = entry.contentRect;
      const x = m.x * 8 - 400,
        y = m.y * 6 - 300;
      const frames = Array.from({ length: 41 }, (_, i) => {
        const t = i / 40,
          k = t * (1 - t);
        return {
          transform:
            "translate(" +
            ((t * x - 0.68 * k * y) * width) / 800 +
            "px," +
            ((t * y + 0.44 * k * x) * height) / 600 +
            "px)",
          opacity: Math.min(1, k * 9),
        };
      });
      const a = animation.current;
      const next = el.animate(frames, { duration: 6000, iterations: Infinity });
      next.playbackRate = a?.playbackRate || 1;
      next.currentTime = a?.currentTime ?? m.x * 61;
      a?.cancel();
      animation.current = next;
    });
    observer.observe(el.parentNode);
    return () => {
      observer.disconnect();
      animation.current?.cancel();
    };
  }, [m]);
  useEffect(() => {
    const rate = 1 + 4 * Math.min(1, value / m.scale);
    const id = requestAnimationFrame(() =>
      animation.current?.updatePlaybackRate(rate),
    );
    return () => cancelAnimationFrame(id);
  }, [value, m]);
  return <div ref={ref} className="spark" style={{ color: m.color }} />;
}
function Topology({ samples, n, choose, live, flat, animate, compact, atlas }) {
  const d = live ? samples.at(-1) || empty : empty;
  return (
    <div
      className={"space " + (flat ? "flat " : "") + (atlas ? "focus" : "")}
      style={{ "--x": n.x + "%", "--y": n.y + "%", "--focus": n.color }}
    >
      {!flat && (
        <>
          <Sky />
          <svg
            className="orbits"
            viewBox="0 0 800 600"
            preserveAspectRatio="none"
            aria-hidden
          >
            {[
              [-20, 304, 155],
              [28, 307, 150],
              [0, 278, 234],
              [0, 293, 245],
              [0, 324, 267],
            ].map(([a, rx, ry], i) => (
              <ellipse
                key={i}
                cx="400"
                cy="300"
                rx={rx}
                ry={ry}
                transform={"rotate(" + a + " 400 300)"}
                strokeDasharray={["", "", "", "1 6", "2 16"][i]}
              />
            ))}
            {nodes.map((m) => {
              const x = m.x * 8,
                y = m.y * 6;
              const path =
                "M400 300 Q" +
                ((400 + x) / 2 + (300 - y) * 0.34) +
                " " +
                ((300 + y) / 2 + (x - 400) * 0.22) +
                " " +
                x +
                " " +
                y;
              return (
                <g key={m.key} style={{ stroke: m.color }}>
                  <path
                    d={path}
                    opacity={n === m ? 0.85 : 0.28}
                    strokeWidth={n === m ? 2 : 1}
                  />
                </g>
              );
            })}
          </svg>
          {animate &&
            nodes.map(
              (m) =>
                d[m.key] > 0 && <Pulse key={m.key} m={m} value={d[m.key]} />,
            )}
          <div className="sun">
            <div className="corona" />
            <div className="star" />
            {animate && (
              <SafeGlobe>
                <Globe compact={compact} />
              </SafeGlobe>
            )}
            <div className="ring" />
            <div className="ring far" />
            {atlas && (
              <div className="lens" key={n.key}>
                <n.Icon />
                <label>{n.label}</label>
                <strong>{fmt(d[n.key], n.unit)}</strong>
                <small>{d[n.key] == null ? "Unavailable" : n.unit}</small>
                <Trace n={n} samples={samples} big={false} lens />
              </div>
            )}
          </div>
        </>
      )}
      {nodes.map((m) => (
        <button
          key={m.key}
          aria-label={m.label}
          aria-pressed={m === n}
          onClick={() => choose(m)}
          className="node"
          style={{ "--c": m.color, left: m.x + "%", top: m.y + "%" }}
        >
          <i>
            <m.Icon size={19} />
          </i>
          <span>
            {m.label}
            <b>
              {fmt(d[m.key], m.unit)}{" "}
              <small>{d[m.key] != null ? m.unit : "N/A"}</small>
            </b>
          </span>
          {flat && <Trace samples={samples} n={m} />}
        </button>
      ))}
    </div>
  );
}
function Detail({ n, samples, d, atlas, open, animate }) {
  const v = d[n.key],
    values = samples.map((b) => b[n.key]).filter((a) => a != null);
  return (
    <aside style={{ "--c": n.color }}>
      <div className="kicker">
        <ScanLine /> {atlas ? "Hardware Atlas" : "Node inspector"}
        <span>0{nodes.indexOf(n) + 1} / 08</span>
      </div>
      <section key={n.key}>
        <div className="name">
          <i>
            <n.Icon />
          </i>
          <div>
            <h2>{animate ? <Title text={n.title} /> : n.title}</h2>
            <p>{n.model}</p>
          </div>
        </div>
        <label>{n.metric}</label>
        <div className="number">
          {fmt(v, n.unit)}
          <small>{v != null ? n.unit : "Unavailable"}</small>
        </div>
        <div className="graph">
          <Trace samples={samples} n={n} big />
        </div>
        <div className="ticks">
          <span>−30 s</span>
          <span>
            Peak {values.length ? fmt(Math.max(...values), n.unit) : "—"}
          </span>
          <span>Latest</span>
        </div>
        {extra[n.key]?.map(([k, label, u]) => (
          <div key={k} className="stat">
            <span>{label}</span>
            <b>
              {fmt(d[k], u)} {d[k] != null && u}
            </b>
          </div>
        ))}
        {n.key === "gpu" && d.vtotal > 0 && d.vram != null && (
          <div className="meter">
            <div style={{ width: (100 * d.vram) / d.vtotal + "%" }} />
          </div>
        )}
        {notes[n.key] && <p className="note">{notes[n.key]}</p>}
        {atlas && (
          <p className="note">
            30 s window · {values.length} readings ·{" "}
            {values.length
              ? "Mean " +
                fmt(values.reduce((a, b) => a + b) / values.length, n.unit) +
                " " +
                n.unit
              : "No data"}
          </p>
        )}
      </section>
      <div className="source">
        <Activity size={15} />
        {n.source} · {v != null ? "Measured" : "Unavailable"}
      </div>
      <button className="action" onClick={open}>
        {atlas ? "Return to core" : "Explore in Atlas"}{" "}
        {atlas ? <ArrowLeft /> : <ArrowUpRight />}
      </button>
    </aside>
  );
}

function Signals({ d, animate }) {
  const [filter, set] = useState("");
  const rows = all.filter((row) =>
    row.join(" ").toLowerCase().includes(filter.toLowerCase()),
  );
  return (
    <div className="signals">
      <div className="filter">
        <Search />
        <input
          placeholder="Search metrics or sources"
          value={filter}
          onChange={(e) => set(e.target.value)}
          aria-label="Search metrics"
        />
      </div>
      {animate &&
        [d.busy, d.gpu, d.memory].every(Number.isFinite) &&
        !filter && <Loads cpu={d.busy} gpu={d.gpu} ram={d.memory} />}
      {!rows.length && <p>No matching signals</p>}
      {rows.map(([k, label, u, s]) => (
        <div className="stat" key={k}>
          {label}
          <span>{s}</span>
          <b>{d[k] == null ? "Unavailable" : fmt(d[k], u) + " " + u}</b>
        </div>
      ))}
    </div>
  );
}
function App() {
  const [samples, setSamples] = useState([]),
    [n, select] = useState(nodes[1]),
    [page, go] = useState(0);
  const [flat, toggle] = useState(false),
    [still, pause] = useState(false),
    [visible, show] = useState(!document.hidden);
  const [reduce, motion] = useState(
    matchMedia("(prefers-reduced-motion: reduce)").matches,
  );
  const [now, tick] = useState(Date.now()),
    [compact, lower] = useState(false);
  useEffect(() => {
    window.ingest = (d) => {
      setSamples((a) => [...a.filter((x) => x.t < d.t && x.t > d.t - 30), d]);
      tick(Date.now());
    };
    const timer = setInterval(() => tick(Date.now()), 1000);
    const visibility = () => {
      show(!document.hidden && document.hasFocus());
      tick(Date.now());
    };
    document.onvisibilitychange = window.onfocus = window.onblur = visibility;
    visibility();
    const media = matchMedia("(prefers-reduced-motion: reduce)");
    media.onchange = () => motion(media.matches);
    return () => clearInterval(timer);
  }, []);
  const last = samples.at(-1),
    live = last && Math.abs(now - last.t * 1000) < 3100 && last.age < 2;
  const d = live ? last : empty,
    atlas = page === 1,
    animate = visible && !reduce && !still;
  useEffect(() => {
    if (!animate || flat || compact || page === 2) return;
    let frame,
      count = 0,
      start = performance.now();
    function assess(t) {
      count++;
      if (t - start > 4000) {
        if (count < 130) lower(true);
        return;
      }
      frame = requestAnimationFrame(assess);
    }
    frame = requestAnimationFrame(assess);
    return () => cancelAnimationFrame(frame);
  }, [animate, flat, compact, page]);
  const status = live ? "Live" : last ? "Stale" : "Waiting";
  return (
    <div className={"app " + (!animate ? "still" : "")}>
      <header>
        <div className="brand">
          <svg viewBox="0 0 44 42">
            <path
              fill="#89ecff"
              d="M22 1L1 39l11-4L22 15l6 12-10 2-3 6 23-5z"
            />
            <path fill="#a99afb" d="M27 34l16 6-4-8z" />
          </svg>
          Astral Forge
        </div>
        <nav>
          {[
            [Orbit, "System Core"],
            [Layers, "Hardware Atlas"],
            [Activity, "Signals"],
          ].map(([Icon, label], i) => (
            <button key={i} aria-pressed={page === i} onClick={() => go(i)}>
              <Icon />
              {label}
            </button>
          ))}
        </nav>
        <div className="status">
          <strong className={live ? "on" : ""}>{status}</strong>
          <span>
            {last ? new Date(last.t * 1000).toTimeString().slice(0, 8) : "—"}
          </span>
        </div>
      </header>
      <main>
        <article>
          <div className="tools">
            <div>
              <label>First Light &nbsp; / &nbsp; 0{1 + page}</label>
              <h1>{["System Core", "Hardware Atlas", "Signals"][page]}</h1>
            </div>
            {page !== 2 && (
              <div className="switch">
                {[
                  [Orbit, "Spatial"],
                  [LayoutList, "Flat"],
                ].map(([Icon, l], i) => (
                  <button
                    key={l}
                    aria-pressed={flat === !!i}
                    onClick={() => toggle(!!i)}
                  >
                    <Icon />
                    {l}
                  </button>
                ))}
              </div>
            )}
            {!reduce && (
              <button
                className="motion"
                onClick={() => pause(!still)}
                title={still ? "Resume motion" : "Pause motion"}
              >
                {still ? <Play /> : <Pause />}
              </button>
            )}
          </div>
          {page === 2 ? (
            <Signals d={d} animate={animate} />
          ) : (
            <Topology
              {...{
                samples,
                n,
                choose: select,
                live,
                flat,
                animate,
                compact,
                atlas,
              }}
            />
          )}
        </article>
        <Detail
          {...{ n, samples, d, atlas, animate }}
          open={() => go(atlas ? 0 : 1)}
        />
      </main>
      <div className="strip">
        {plots.map((m) => (
          <button
            style={{ "--c": m.color }}
            key={m.key}
            onClick={() => {
              select(m);
              go(1);
            }}
          >
            <div>
              <label>
                <m.Icon />
                {m.label}
              </label>
              <b>
                {fmt(d[m.key], m.unit)}{" "}
                <small>{d[m.key] != null && m.unit}</small>
              </b>
            </div>
            <Trace samples={samples} n={m} />
          </button>
        ))}
      </div>
      <footer>
        <span>
          <Monitor />
          AERO X16
        </span>
        <span>
          <PlugZap />
          {d.ac == null
            ? "Power unknown"
            : d.ac
              ? "AC power"
              : "Battery"} · {d.charge == null ? "—" : d.charge + "%"}
        </span>
        <span>
          <Radio />
          Sentinel · {status} · 1 Hz target
        </span>
        <span>Read only</span>
      </footer>
    </div>
  );
}
createRoot(document.getElementById("root")).render(<App />);
