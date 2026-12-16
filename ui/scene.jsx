import { Barrel, Planet } from "./materials";
import { Component, useMemo, useRef, useEffect, useId, memo } from "react";
import {
  Cpu,
  MemoryStick,
  HardDrive,
  Radio,
  Microchip,
  Thermometer,
  Waypoints,
  CircuitBoard,
} from "lucide-react";
import { Globe } from "motion-kit";
import { GlobeGrip } from "./globe";
import { Platform, berth } from "./platform";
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
// Keep First Light's original layout and metric identity for reference replay.
const nativeNodes = nodes.map((node) =>
  node.key === "zone"
    ? { ...node, key: "temp", label: "GPU temp", title: "GPU temperature",
        source: nv, model: "", metric: "GPU temperature" }
    : node,
);
const fmt = (v, u) =>
  v == null
    ? "—"
    : v.toFixed(["MHz", "MiB", ""].includes(u) ? 0 : u === "MiB/s" ? 2 : 1);
const empty = {};
/**
 * @type {import("react").ComponentType<{
 *   n: {key: string, color: string, unit: string},
 *   samples: Array<{t: number, gap?: boolean, [key: string]: number | null | boolean | undefined}>,
 *   big?: boolean, lens?: boolean
 * }>}
 */
const Trace = memo(function Trace({ n, samples, big = false }) {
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
    if (!last || d.gap || d.t - last > 2.4) groups.push([]);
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
});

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
function Pulse({ m, value, inbound = false, depth = false }) {
  const ref = useRef(),
    animation = useRef();
  useEffect(() => {
    const el = ref.current;
    const observer = new ResizeObserver(([entry]) => {
      const { width, height } = entry.contentRect;
      const point = depth ? berth(m.key) : { x: m.x * 8, y: m.y * 6 };
      const x = point.x - 400, y = point.y - (depth ? 350 : 300);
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
      const next = el.animate(inbound ? frames.reverse() : frames, {
        duration: 6000,
        iterations: Infinity,
      });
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
  }, [m, inbound, depth]);
  useEffect(() => {
    const rate = 1 + 4 * Math.min(1, value / m.scale);
    const id = requestAnimationFrame(() =>
      animation.current?.updatePlaybackRate(rate),
    );
    return () => cancelAnimationFrame(id);
  }, [value, m]);
  return <div ref={ref} className="spark" style={{ color: m.color }} />;
}
// Keep a silhouette in reduced motion, public builds and GPU fallback.
const Meridian = memo(function Meridian() {
  return (
    <svg className="meridian" aria-hidden="true" viewBox="-50 -50 100 100"
      fill="none" stroke="currentColor" strokeWidth=".34">
      <g transform="rotate(-23)">
        <circle r="42.6" />
        {[14, 27, 37].map(r => <ellipse key={r} rx={r} ry="42.6" />)}
        {[-32, -18, 0, 18, 32].map(y => (
          <ellipse key={y} cy={y} rx={Math.sqrt(42.6 ** 2 - y ** 2)} ry="5" />
        ))}
        <path d="M0 -42.6V42.6" />
        <g fill="white">
          <circle cx="27" cy="0" r=".9" />
          <circle cx="-37" cy="0" r=".75" />
          <circle cx="0" cy="-23" r=".8" />
          <circle cx="-14" cy="17" r=".65" />
        </g>
      </g>
    </svg>
  );
});

function stationStyle(key) {
  const { x, y } = berth(key);
  return {
    left: x / 8 + "%",
    top: (y - 62) / 6 + "%",
    "--size": .99 + (y - 350) / 1080,
    "--yaw": (400 - x) * .078 + "deg",
    "--pitch": (y - 350) * .038 + "deg",
  };
}

function Topology({
  samples,
  n,
  choose,
  live,
  flat,
  animate,
  compact,
  atlas,
  native = false,
  globe = false,
  depth = false,
  explore,
  environment,
  capabilities,
  children = null,
}) {
  const d = live ? samples.at(-1) || empty : empty;
  const layout = native ? nativeNodes : nodes;
  return (
    <div
      className={"space " + (flat ? "flat " : "") + (atlas ? "focus" : "")}
      style={{ "--x": n.x + "%", "--y": n.y + "%", "--focus": n.color }}
    >
      {!flat && (
        <>
          {native ? !depth && <SafeGlobe>{environment}</SafeGlobe> : <Sky />}
          {depth ? <Platform active={animate} layout={layout} selected={n} data={d} /> : <svg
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
            {layout.map((m) => {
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
                    strokeDasharray={
                      native && d[m.key] == null ? "3 9" : undefined
                    }
                    strokeWidth={
                      (n === m ? 2 : 1) +
                      (native ? Math.min(1, (d[m.key] ?? 0) / m.scale) * 2 : 0)
                    }
                  />
                </g>
              );
            })}
          </svg>}
          {animate &&
            layout.map((m) =>
              !native
                ? d[m.key] > 0 && <Pulse key={m.key} m={m} value={d[m.key]} />
                : ["read", "rx"].includes(m.key) && (
                    <Flows key={m.key} m={m} depth={depth} d={d} />
                  ),
            )}
          <div
            className={globe ? "sun shell" : "sun"}
            style={
              native
                ? { "--energy": Math.max(d.busy ?? 0, d.gpu ?? 0) / 100 }
                : undefined
            }
          >
            <div className="corona" />
            <div className="star" />
            {globe ? (
              <GlobeGrip key={String(depth)} active={animate}>
                <Meridian />
                {animate && <SafeGlobe>{depth ? <Planet compact={compact} /> : <Globe compact={compact} />}</SafeGlobe>}
              </GlobeGrip>
            ) : animate && !native && (
              <SafeGlobe><Globe compact={compact} /></SafeGlobe>
            )}
            {depth && !globe && animate && <Barrel />}
            {native && depth && <SafeGlobe>{environment}</SafeGlobe>}
            <div className="ring" />
            <div className="ring far" />
            {depth && (
              <svg viewBox="-80 -80 160 160" className="equator" aria-hidden="true">
                <g transform="rotate(-19)" fill="none" stroke="#8bddff">
                  <path d="M-67 0a67 17 0 0 0 134 0" strokeWidth="2.8" opacity=".07" />
                  <path d="M-67 0a67 17 0 0 0 134 0" strokeWidth=".48" stroke="#fff0cd" />
                  <path d="M-70 0a70 20 0 0 0 140 0" strokeWidth=".34" opacity=".68" />
                  <circle cx="-43" cy="13" r="1.1" fill="#acf1ff" />
                  <circle cx="58" cy="8.6" r=".8" fill="#acf1ff" />
                </g>
              </svg>
            )}
            {children}
            {atlas && !native && (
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
      {layout.map((m) => (
        <button
          key={m.key}
          aria-label={m.label}
          aria-pressed={m === n}
          onClick={() => choose(m)}
          onDoubleClick={explore && !atlas ? () => explore(m) : undefined}
          title={explore && !atlas ? "Double-click to open in Hardware Atlas" : undefined}
          className="node"
          data-channel={m.key}
          data-state={
            native
              ? capabilities?.[
                  {
                    busy: "cpu",
                    read: "storage",
                    rx: "network",
                    temp: "thermal",
                    npuW: "npu",
                  }[m.key] ?? m.key
                ]?.status
              : undefined
          }
          style={{
            "--c": m.color,
            ...(depth && !flat ? stationStyle(m.key) : { left: m.x + "%", top: m.y + "%" }),
            "--activity": Math.min(1, (d[m.key] ?? 0) / m.scale),
          }}
        >
          <i>
            <m.Icon size={19} />
          </i>
          <span>
            {native && m.key === "npuW"
              ? "NPU meter"
              : m.label}
            <b>
              {fmt(d[m.key], m.unit)}{" "}
              <small>
                {d[m.key] != null
                  ? m.unit
                  : "N/A"}
              </small>
            </b>
          </span>
          {flat && <Trace samples={samples} n={m} />}
        </button>
      ))}
    </div>
  );
}

function Flows({ m, d, depth }) {
  const out = m.key === "rx" ? d.tx : d.write;
  return (
    <>
      {d[m.key] > 0 && <Pulse m={m} value={d[m.key]} depth={depth} inbound />}
      {out > 0 && <Pulse m={m} value={out} depth={depth} />}
    </>
  );
}
export { nodes, nativeNodes, Topology, Trace, fmt };
