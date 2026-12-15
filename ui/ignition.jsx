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

export function useIgnition(data, visible, reduced, home) {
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
    if (frame && globe) frame.dataset.arrived = "true";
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

/** @type {import("react").ComponentType<{frame:HTMLCanvasElement|null,active:boolean}>} */
export const Arrival = memo(function Arrival({
  frame,
  active,
}) {
  const holder = useRef();
  useLayoutEffect(() => {
    if (!frame || !active) return;
    const el = holder.current;
    el.append(frame);
    let camera, veil;
    const remove = () => {
      veil?.remove();
      for (const name of ["keydown", "pointerdown", "resize"])
        window.removeEventListener(name, remove);
    };
    if (!frame.dataset.arrived) {
      frame.dataset.arrived = "true";
      // Cross the article clipping boundary once, without another WebGL context.
      const r = el.getBoundingClientRect();
      const x = r.left + r.width / 2 - innerWidth / 2,
        y = r.top + r.height / 2 - innerHeight / 2;
      const scale = Math.max(r.width / innerWidth, r.height / innerHeight);
      veil = document.createElement("div");
      veil.className = "approachVeil";
      veil.setAttribute("aria-hidden", "true");
      const plane = document.createElement("canvas");
      plane.width = frame.width;
      plane.height = frame.height;
      plane.getContext("2d").drawImage(frame, 0, 0);
      veil.append(plane);
      document.body.append(veil);
      const duration = 1420;
      // Reuse the existing star plate. Do not compile a second WebGL scene
      // on the first interactive frame after the approach.
      el.classList.add("arriving");
      el.addEventListener("animationend", settle);
      const land = "translate(" + x + "px," + y + "px) scale(" + scale + ")";
      plane.animate(
        [
          { transform: "none" },
          { transform: land, offset: 0.84 },
          { transform: land },
        ],
        { duration, easing: "cubic-bezier(.32,.03,.15,1)", fill: "forwards" },
      );
      camera = veil.animate(
        [
          { opacity: 1 },
          { opacity: 1, offset: 0.18 },
          { opacity: 0.91, offset: 0.48 },
          { opacity: 0 },
        ],
        { duration, fill: "forwards" },
      );
      camera.onfinish = remove;
      for (const name of ["keydown", "pointerdown", "resize"])
        window.addEventListener(name, remove, { once: true });
    }
    function settle(event) {
      if (event.animationName === "fieldLight") {
        el.classList.remove("arriving");
        el.removeEventListener("animationend", settle);
      }
    }
    return () => {
      camera?.cancel();
      el.removeEventListener("animationend", settle);
      remove();
      el.classList.remove("arriving");
      frame.remove();
    };
  }, [frame, active]);
  return (
    <div className="arrival" ref={holder}>
      {(!frame || !active) && (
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
