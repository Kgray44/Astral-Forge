import {
  memo,
  useRef,
  useState,
  useLayoutEffect,
  useEffect,
  useMemo,
  useSyncExternalStore,
} from "react";
import {
  Settings2,
  Orbit,
  Sparkles,
  PanelsTopLeft,
  Box,
  RotateCcw,
  Volume2,
  VolumeX,
  Play,
  Pause,
  SkipForward,
  X,
} from "lucide-react";
import { startup, modes } from "../experience/first-ignition/choreography.mjs";
import { play, soundtrack, skyImage } from "../experience/first-ignition/player.js";
import { Heading, Light, licensed } from "ignition-kit";
import { bridge } from "./port.mjs";
import emblem from "../branding/emblem/dark.svg";
import signature from "../branding/wordmark/signature-dark.svg";
import logo from "../branding/wordmark/horizontal-dark.svg";
import colors from "../branding/color/tokens.json";

export { logo, emblem, Light, Heading };

// Reparent the decoded opening texture once. Assigning its data URL to
// a fresh React image would parse it again on the landing frame.
export const Sky = memo(function Sky() {
  const host = useRef();
  useLayoutEffect(() => {
    const plate = skyImage();
    host.current.append(plate);
    return () => plate.remove();
  }, []);
  return <div ref={host} aria-hidden="true" />;
});
export const atmosphere = {
  ...Object.fromEntries(Object.entries(colors).map(([k, v]) => ["--" + k, v])),
};
const read = (k) => {
  try {
    return localStorage.getItem("ignition." + k);
  } catch {
    return null;
  }
};
const save = (k, v) => {
  try {
    localStorage.setItem("ignition." + k, v);
  } catch {}
};
const audio = soundtrack();
const labels = {
  pending: "Discovering",
  available: "Available",
  denied: "Permission denied",
  unsupported: "Unsupported",
  unknown: "Unknown",
  unavailable: "Unavailable",
  error: "Error",
  paused: "Paused",
  stale: "Stale",
  disconnected: "Disconnected",
};
export function useSource(snapshot, state, error) {
  const boot = String(snapshot?.latest?.boot ?? "connecting");
  const port = useMemo(() => bridge(boot), [boot]);
  useLayoutEffect(() => {
    port.update(snapshot, state, !!error, performance.now());
  }, [port, snapshot, state, error]);
  return useSyncExternalStore(port.source.subscribe, port.source.read);
}
export function Inventory({ data }) {
  return (
    <dl className="inventory">
      {Object.entries(data).map(([k, v]) => (
        <div key={k}>
          <dt>{k}</dt>
          <dd data-state={v.status}>{labels[v.status]}</dd>
        </div>
      ))}
    </dl>
  );
}
function Opening({ mode, visible, finish, data, controls, sound, reduced }) {
  const stage = useRef(),
    clock = useRef(),
    meter = useRef();
  const [act, title] = useState(mode),
    [paused, pause] = useState(false);
  const cinematic = mode === "First Ignition" || mode === "Awakening";
  useLayoutEffect(() => {
    const el = stage.current;
    const stats = { mode };
    audio.mode(mode);
    const player = (clock.current = play({
      mode,
      native: true,
      stage: el,
      meter: meter.current,
      audio,
      stats,
      onAct: title,
      onFinish: () => {
        const frame = el.querySelector(".scene");
        finish(frame && !frame.hidden ? frame : null, stats);
      },
    }));
    const key = (e) => {
      if (e.key === "Escape") player.finish();
      if (e.key === " " && e.target === document.body) {
        e.preventDefault();
        pause(player.toggle());
      }
    };
    window.addEventListener("keydown", key);
    return () => {
      window.removeEventListener("keydown", key);
      player.stop();
    };
  }, [mode]);
  useLayoutEffect(() => {
    clock.current?.suspend(!visible);
  }, [visible, mode]);
  useEffect(() => {
    if (reduced && cinematic) clock.current?.finish();
  }, [reduced, cinematic]);
  useEffect(() => {
    if (sound) clock.current?.sound();
  }, [sound]);
  const status = data.telemetry?.status ?? "pending";
  const count = Object.values(data).filter(
    (v) => v.status === "available",
  ).length;
  const motion = cinematic && visible && !paused && !reduced;
  return (
    <div
      className="ignition"
      ref={stage}
      data-mode={mode}
      data-visible={visible}
      data-licensed={licensed}
    >
      <div className="viewport" />
      <canvas hidden className="scene" />
      {!cinematic && (
        <img
          className="signature"
          src={signature}
          alt="Astral Forge. Observe. Understand. Refine. Transcend."
        />
      )}
      <div className="acquisition">
        <span>
          <img src={emblem} alt="" /> First Ignition
        </span>
        <span role="status" data-state={status}>
          Sentinel · {labels[status]} · {count} ready
        </span>
      </div>
      <div className="transport">
        {controls}
        <button
          aria-label={paused ? "Resume" : "Pause"}
          onClick={() => pause(clock.current.toggle())}
        >
          {paused ? <Play /> : <Pause />}
        </button>
        <span aria-live="polite">
          {motion ? <Heading key={act} text={act} /> : act}
        </span>
        <progress max="100" ref={meter} aria-label="Presentation" />
        <button
          aria-label="Skip First Ignition"
          onClick={() => clock.current.finish()}
        >
          {motion ? <Light text="Skip" /> : "Skip"}
          <SkipForward />
        </button>
      </div>
    </div>
  );
}

function VersionChoice({ label, options, selected, select }) {
  return (
    <fieldset className="versions">
      <legend>{label}</legend>
      {options.map(([Icon, name], i) => (
        <button key={name} aria-pressed={selected === !!i}
          onClick={() => select(!!i)}>
          <Icon />
          <span>Version {i + 1}</span>
          {name}
        </button>
      ))}
    </fieldset>
  );
}

export function useIgnition(data, visible, reduced, home, observation) {
  const [globe, setGlobe] = useState(() => read("centerpiece") === "globe");
  const [depth, setDepth] = useState(() => read("depth") === "spatial");
  const [pref, setPref] = useState(() => read("preference") || "Auto");
  const [mode, setMode] = useState(() => startup(pref, read("seen"), reduced));
  const [plate, retain] = useState(
    /** @type {HTMLCanvasElement|null} */ (null),
  );
  const [report, record] = useState(
    /** @type {{mode:string,renderer?:{residual?:{geometries:number,textures:number}}}|null} */ (
      null
    ),
  );
  const [sound, enable] = useState(false),
    [volume, level] = useState(0.32);
  const dialog = useRef();
  useEffect(() => {
    const blocked = () => {
      audio.enable(false);
      enable(false);
    };
    window.addEventListener("soundblocked", blocked);
    return () => {
      window.removeEventListener("soundblocked", blocked);
      audio.stop();
    };
  }, []);
  const controls = __SCORE__ && (
    <>
      <button
        aria-label={sound ? "Mute" : "Enable sound"}
        aria-pressed={sound}
        onClick={() => {
          audio.enable(!sound);
          enable(!sound);
        }}
      >
        {sound ? <Volume2 /> : <VolumeX />}
      </button>
      <input
        aria-label="Volume"
        type="range"
        min="0"
        max="1"
        step="0.01"
        value={volume}
        onChange={(e) => {
          level(+e.target.value);
          audio.volume(+e.target.value);
        }}
      />
    </>
  );
  function finish(frame, stats) {
    save("seen", "yes");
    retain(frame);
    record(stats);
    setMode("Instant");
  }
  function launch(name) {
    dialog.current?.close();
    home();
    setMode(startup(name, false, reduced));
  }
  const opening = mode !== "Instant" && (
    <Opening {...{ mode, visible, reduced, finish, data, controls, sound }} />
  );
  const settings = (
    <div className="filmControls">
      <button
        title="Replay First Ignition"
        aria-label="Replay First Ignition"
        onClick={() => launch("First Ignition")}
      >
        <RotateCcw />
      </button>
      <button
        aria-label="Startup settings"
        title="Appearance and startup settings"
        onClick={() => dialog.current.showModal()}
      >
        <Settings2 />
      </button>
      <dialog data-tauri-drag-region="false" ref={dialog} className="startup" aria-label="Startup settings">
        <button
          aria-label="Close settings"
          onClick={() => dialog.current.close()}
        >
          <X />
        </button>
        <h2>Appearance</h2>
        <VersionChoice label="Centerpiece" selected={globe}
          options={[[Sparkles, "Starforge"], [Orbit, "Globe"]]}
          select={(on) => {
            save("centerpiece", on ? "globe" : "starforge");
            setGlobe(on);
          }} />
        <VersionChoice label="Interface depth" selected={depth}
          options={[[PanelsTopLeft, "2D"], [Box, "3D Spatial"]]}
          select={(on) => {
            save("depth", on ? "spatial" : "2d");
            setDepth(on);
          }} />
        <h3>First Ignition</h3>
        <label>
          On launch
          <select
            value={pref}
            onChange={(e) => {
              save("preference", e.target.value);
              setPref(e.target.value);
            }}
          >
            {["Auto", ...Object.keys(modes)].map((k) => (
              <option key={k}>{k}</option>
            ))}
          </select>
        </label>
        <p>
          {reduced
            ? "Windows reduced motion is active."
            : "Auto plays First Ignition once, then Awakening. Escape skips the presentation."}
        </p>
        <div className="sound">
          {controls || <p>Local score unavailable</p>}
        </div>
        <button onClick={() => launch(pref === "Auto" ? "Awakening" : pref)}>
          Preview startup <Play />
        </button>
        {observation && <button onClick={() => { dialog.current.close(); observation(); }}>
          Sensors &amp; Windows diagnostics <Settings2 />
        </button>}
        <p>Observe. Understand. Refine. Transcend.</p>
      </dialog>
    </div>
  );
  return {
    opening,
    settings,
    globe,
    depth,
    plate,
    report,
    quiet: ["Reduced motion", "Performance"].includes(report?.mode),
  };
}

/** @type {import("react").ComponentType<{frame:HTMLCanvasElement|null,active:boolean,globe:boolean,depth:boolean}>} */
export const Arrival = memo(function Arrival({ frame, active, globe, depth }) {
  const holder = useRef();
  useLayoutEffect(() => {
    if (!frame) return;
    const el = holder.current;
    const space = el.closest(".space");
    const sun = space.querySelector(".sun");
    const first = !frame.dataset.arrived;
    frame.dataset.arrived = "true";
    if (!active) return;
    if (!first || !sun) {
      if (!globe) el.append(frame);
      return () => frame.remove();
    }

    // Keep the real endpoint in place for the first paint. Peel away the
    // outer sky while its bright center travels to the selected instrument.
    const veil = document.createElement("div");
    veil.className = "approachVeil";
    veil.setAttribute("aria-hidden", "true");
    // Fly a single emblem. A stationary copy behind it produces a double
    // image as soon as the camera starts tracking the dashboard.
    veil.append(frame);
    document.body.append(veil);
    const r = (globe ? sun : el).getBoundingClientRect();
    const x = r.left + r.width / 2 - innerWidth / 2;
    const y = r.top + r.height / 2 - innerHeight / 2;
    // Match object-fit:cover at the destination, including the 3D inset.
    const ratio = frame.width / frame.height;
    const cover = globe ? r.width * 1.24 : Math.max(r.width / ratio, r.height);
    const scale = (cover * ratio / innerWidth) + "," + (cover / innerHeight);
    const duration = depth ? 1740 : 1480;
    const timing = { duration, fill: "both", easing: "cubic-bezier(.26,.04,.16,1)" };
    const travel = frame.animate([
      { transform: "none" },
      { transform: "translate(" + x + "px," + y + "px) scale(" + scale + ")" },
    ], timing);
    const light = frame.animate([
      { opacity: 1, offset: .46 },
      { opacity: globe ? 0 : 1, offset: .89 },
      { opacity: globe ? 0 : 1, offset: 1 },
    ], { duration, fill: "both" });
    const fade = veil.animate([{ backgroundColor: "#030a16" }, { backgroundColor: "transparent" }],
      { duration: duration * .66, fill: "both", easing: "ease-in-out" });
    const animations = [travel, light, fade];
    function reveal(selector, offset, from) {
      for (const node of space.querySelectorAll(selector)) {
        animations.push(node.animate([from, { opacity: 1, translate: "0 0" }], {
          duration: duration * (1 - offset),
          delay: duration * offset,
          easing: "cubic-bezier(.21,.68,.17,1)",
          fill: "backwards",
        }));
      }
    }
    reveal(".orbits", .22, { opacity: 0, translate: depth ? "0 7%" : "0 0" });
    reveal(".sun", .30, { opacity: 0, translate: depth ? "0 14%" : "0 0" });
    reveal(".node", .49, { opacity: 0, translate: depth ? "0 24px" : "0 6px" });

    // Never restart the approach on a settings change, resume or route change.
    const events = ["pointerdown", "keydown", "resize", "forge-suspend"];
    function settle() {
      if (!veil.isConnected) return;
      for (const event of events) window.removeEventListener(event, settle);
      for (const animation of animations) animation.cancel();
      veil.remove();
      if (!globe) el.append(frame);
      else frame.remove();
    }
    travel.onfinish = settle;
    for (const event of events) window.addEventListener(event, settle);
    return () => {
      settle();
      frame.remove();
    };
  }, [frame, active, globe, depth]);
  return (
    <div className="arrival" ref={holder} hidden={globe}>
      {!globe && (!frame || !active) && (
        <img
          className={__PLATE__ ? "approach" : "vector"}
          src={__PLATE__ ? "Approach.png" : emblem}
          decoding="async"
          alt=""
        />
      )}
    </div>
  );
});
