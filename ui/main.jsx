import { useState, useEffect } from "react";
import { createRoot } from "react-dom/client";
import {
  Radio,
  Orbit,
  ScanLine,
  Activity,
  Layers,
  ArrowUpRight,
  LayoutList,
  Pause,
  Play,
  ArrowLeft,
  Monitor,
  PlugZap,
  Search,
} from "lucide-react";
import { Title, Loads } from "motion-kit";
import "@fontsource-variable/space-grotesk";
import "@fontsource/ibm-plex-mono/latin-400.css";
import "./style.css";

import { nodes, Topology, Trace, fmt } from "./scene";
const pdh = "Windows PDH",
  nv = "NVIDIA NVML",
  os = "Windows · psutil";
const extra = {
  busy: [
    ["cpuW", "CPU power", "W", pdh],
    ["apuW", "APU power", "W", pdh],
    ["mhz", "Reported frequency", "MHz", pdh],
  ],
  gpu: [
    ["temp", "Temperature", "Â°C", nv],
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
  ["systemW", "System meter Â· unverified", "W", pdh],
  ["igpuW", "Unassigned GPU meter", "W", pdh],
  ["reasons", "Clock reason mask", "", nv],
  ["ceiling", "GPU maximum threshold", "Â°C", nv],
];
const plots = [nodes[0], nodes[1], nodes[2], nodes[5]];
const empty = {};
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
          <span>âˆ’30 s</span>
          <span>
            Peak {values.length ? fmt(Math.max(...values), n.unit) : "â€”"}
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
            30 s window Â· {values.length} readings Â·{" "}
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
        {n.source} Â· {v != null ? "Measured" : "Unavailable"}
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
            {last ? new Date(last.t * 1000).toTimeString().slice(0, 8) : "â€”"}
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
              : "Battery"} Â· {d.charge == null ? "â€”" : d.charge + "%"}
        </span>
        <span>
          <Radio />
          Sentinel Â· {status} Â· 1 Hz target
        </span>
        <span>Read only</span>
      </footer>
    </div>
  );
}
createRoot(document.getElementById("root")).render(<App />);
