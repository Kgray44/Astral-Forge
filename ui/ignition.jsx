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
  RotateCcw,
  Volume2,
  VolumeX,
  Play,
  Pause,
  SkipForward,
  X,
} from "lucide-react";
import { startup, modes } from "../experience/first-ignition/choreography.mjs";
import { play, soundtrack } from "../experience/first-ignition/player.js";
import { Galaxy, Heading, Light, licensed } from "ignition-kit";
import { bridge } from "./port.mjs";
import emblem from "../branding/emblem/dark.svg";
import signature from "../branding/wordmark/signature-dark.svg";
import logo from "../branding/wordmark/horizontal-dark.svg";
import sky from "../experience/first-ignition/gas.png";
import colors from "../branding/color/tokens.json";

export { logo, emblem, Light, Heading };
export const atmosphere = {
  "--gas": 'url("' + sky + '")',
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

export function useIgnition(data, visible, reduced, home) {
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
        title="Startup settings"
        onClick={() => dialog.current.showModal()}
      >
        <Settings2 />
      </button>
      <dialog ref={dialog} className="startup" aria-label="Startup settings">
        <button
          aria-label="Close settings"
          onClick={() => dialog.current.close()}
        >
          <X />
        </button>
        <h2>First Ignition</h2>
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
    plate,
    report,
    quiet:
      ["Reduced motion", "Performance"].includes(report?.mode) ||
      (pref === "Instant" && !report),
  };
}

const Field = memo(Galaxy);
/** @type {import("react").ComponentType<{frame:HTMLCanvasElement|null,active:boolean,compact:boolean}>} */
export const Arrival = memo(function Arrival({
  frame,
  active,
  compact,
}) {
  const holder = useRef(),
    [burst, setBurst] = useState(false);
  const delay = useRef(0);
  useLayoutEffect(() => {
    if (!frame || !active) return;
    const el = holder.current;
    el.append(frame);
    let camera, veil;
    const remove = () => veil?.remove();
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
      delay.current = performance.now() + duration;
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
    return () => {
      camera?.cancel();
      remove();
      for (const name of ["keydown", "pointerdown", "resize"])
        window.removeEventListener(name, remove);
      frame.remove();
    };
  }, [frame, active]);
  useEffect(() => {
    // Only a completed handoff gets a burst. Changing Atlas targets must
    // never allocate another field or restart the effect.
    if (!active || compact || !licensed || !frame || !delay.current) {
      setBurst(false);
      return;
    }
    const wait = Math.max(0, delay.current - performance.now());
    const start = setTimeout(() => {
      delay.current = 0;
      setBurst(true);
    }, wait);
    const end = setTimeout(() => setBurst(false), wait + 2100);
    return () => {
      clearTimeout(start);
      clearTimeout(end);
    };
  }, [active, compact, frame]);
  return (
    <>
      <div className="arrival" ref={holder}>
        {(!frame || !active) && (
          <img
            className={__PLATE__ ? "approach" : "vector"}
            src={__PLATE__ ? "Approach.png" : emblem}
            alt=""
          />
        )}
      </div>
      {active && burst && !compact && (
        <div className="orbitalField">
          <Field />
        </div>
      )}
    </>
  );
});
