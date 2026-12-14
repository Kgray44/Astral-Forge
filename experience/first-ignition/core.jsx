import { useState, useEffect, useSyncExternalStore, memo } from "react";
import { Galaxy, Heading, Light } from "motion-kit";
import {
  Cpu,
  Microchip,
  MemoryStick,
  HardDrive,
  Wind,
  Monitor,
  Activity,
  Network,
  X,
} from "lucide-react";
import { device } from "./integration.mjs";
const components = [
  ["cpu", "CPU", Cpu],
  ["gpu", "Graphics", Monitor],
  ["memory", "Memory", MemoryStick],
  ["storage", "Storage", HardDrive],
  ["igpu", "Integrated GPU", Microchip],
  ["npu", "NPU", Network],
  ["thermal", "Thermals", Activity],
  ["cooling", "Cooling", Wind],
];
const names = {
  pending: "Awaiting data",
  available: "Available",
  stale: "Stale",
  unavailable: "Unavailable",
  error: "Read error",
};
const details = {
  pending: "No sample has arrived yet.",
  available: "The source reports this capability as available.",
  stale: "The last report is out of date. Activity is suspended.",
  unavailable: "The source reports no available device.",
  error: "The source could not read this component.",
};
const Field = memo(Galaxy);
export function Core({ source, motion, simulate, returnTo }) {
  const data = useSyncExternalStore(source.subscribe, source.read);
  const [chosen, select] = useState(null);
  const [visible, show] = useState(!document.hidden);
  const [field, burst] = useState(motion);
  useEffect(() => {
    const sync = () => {
      show(!document.hidden);
      if (document.hidden) burst(false);
    };
    const key = (e) => {
      if (e.key === "Escape") select(null);
    };
    document.addEventListener("visibilitychange", sync);
    document.addEventListener("keydown", key);
    return () => {
      document.removeEventListener("visibilitychange", sync);
      document.removeEventListener("keydown", key);
    };
  }, []);
  useEffect(() => {
    const id = setTimeout(() => burst(false), 4800);
    return () => clearTimeout(id);
  }, [chosen]);
  const selected = components.find(([id]) => id === chosen);
  const entry = device(data, chosen);
  const tx = data.telemetry?.status;
  return (
    <section className="core" aria-label="System Core">
      {motion && field && visible && (
        <div className="galaxy">
          <Field />
        </div>
      )}
      <div className="heading">
        <div className="kicker">ASTRAL FORGE</div>
        <h1 aria-label="System Core">
          {motion && visible ? <Heading text="System Core" /> : "System Core"}
        </h1>
      </div>
      <div className="connections">
        <Routes data={data} chosen={chosen} />

        {components.map(([id, name, Icon], i) => {
          const state = device(data, id);
          return (
            <button
              className={"node " + state.status}
              key={id}
              style={{ "--i": i % 4, "--x": i < 4 ? "17%" : "83%" }}
              aria-pressed={id === chosen}
              onPointerMove={(e) => {
                if (!motion) return;
                const el = e.currentTarget,
                  r = el.getBoundingClientRect();
                el.style.setProperty("--mx", e.clientX - r.left + "px");
                el.style.setProperty("--my", e.clientY - r.top + "px");
              }}
              onClick={() => {
                select(id === chosen ? null : id);
                burst(motion);
              }}
            >
              <Icon size={19} />
              <span>
                {name}
                <small>{names[state.status]}</small>
              </span>
            </button>
          );
        })}
      </div>
      {selected && (
        <article className="detail" aria-live="polite">
          <button aria-label="Close details" onClick={() => select(null)}>
            <X size={16} />
          </button>
          <div className="kicker">
            {source.simulated ? "SIMULATED" : "SOURCE"} · {names[entry.status]}
          </div>
          <h2 aria-label={selected[1]}>
            {motion && visible ? (
              <Heading key={chosen} text={selected[1]} />
            ) : (
              selected[1]
            )}
          </h2>
          <p>
            {details[entry.status]}{" "}
            {entry.activity != null
              ? "Activity " + Math.round(entry.activity * 100) + "%."
              : ""}
          </p>
          {source.simulated && simulate && (
            <label>
              Simulate{" "}
              <select
                value={data[chosen].status}
                onChange={(e) => simulate(chosen, e.target.value)}
              >
                {Object.keys(names).map((k) => (
                  <option key={k} value={k}>
                    {names[k]}
                  </option>
                ))}
              </select>
            </label>
          )}
        </article>
      )}
      <div className="service">
        Telemetry · {names[tx] || "Awaiting data"}
        {source.simulated && simulate && (
          <button
            onClick={() => {
              if (tx === "available") simulate("telemetry", "stale");
              else {
                simulate("telemetry", "available");
                returnTo();
              }
            }}
          >
            {motion && visible ? (
              <Light text={tx === "available" ? "Disconnect" : "Reconnect"} />
            ) : tx === "available" ? (
              "Disconnect"
            ) : (
              "Reconnect"
            )}
          </button>
        )}
      </div>
    </section>
  );
}
export function Routes({ data, chosen }) {
  return (
    <svg viewBox="0 0 1000 600" preserveAspectRatio="none" aria-hidden="true">
      {components.map(([id], i) => {
        const status = device(data, id),
          right = i > 3,
          y = 90 + 140 * (i % 4);
        return (
          <path
            key={id}
            d={
              `M500 300 C` +
              (right ? 660 : 340) +
              " 300 " +
              (right ? 603 : 397) +
              " " +
              y +
              " " +
              (right ? 810 : 190) +
              " " +
              y
            }
            className={
              status.status === "available"
                ? id === chosen
                  ? "selected"
                  : "active"
                : ""
            }
            style={{
              strokeWidth:
                status.status === "available"
                  ? 1.1 + 3 * (status.activity ?? 0)
                  : 1,
            }}
          />
        );
      })}
    </svg>
  );
}
