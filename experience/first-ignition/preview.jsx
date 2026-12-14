import React, { useState, useRef, useEffect, useLayoutEffect } from "react";
import {
  Volume2,
  VolumeX,
  RotateCcw,
  SkipForward,
  Play,
  Pause,
  Settings2,
} from "lucide-react";
import { licensed, Light, Heading } from "motion-kit";
import { modes, startup } from "./choreography.mjs";
import { play, soundtrack } from "./player";
import { Core, Routes } from "./core";
import emblem from "../../branding/emblem/dark.svg";
import signature from "../../branding/wordmark/signature-dark.svg";
import "@fontsource-variable/space-grotesk/index.css";
import "@fontsource/ibm-plex-mono/latin-400.css";
import "./preview.css";
const reduced = matchMedia("(prefers-reduced-motion: reduce)");
const read = (key) => {
  try {
    return localStorage.getItem("ignition." + key);
  } catch {
    return null;
  }
};
const save = (key, v) => {
  try {
    localStorage.setItem("ignition." + key, v);
  } catch {}
};
const audio = soundtrack();

export function Ignition({ source, set, onArrival, onStats }) {
  const initial = startup(read("preference"), read("seen"), reduced.matches);
  const [run, start] = useState({ mode: initial, id: 1 });
  const [done, finish] = useState(initial === "Instant");
  const [paused, pause] = useState(false),
    [sound, mute] = useState(false),
    [volume, level] = useState(0.32);
  const [settings, configure] = useState(false),
    [pref, prefer] = useState(read("preference") || "Auto");
  const [act, title] = useState("First Ignition"),
    [low, reduce] = useState(reduced.matches);
  const stage = useRef(),
    clock = useRef(),
    meter = useRef();
  const { mode } = run;
  const simple = [
    "Performance",
    "Reduced motion",
    "Reconnection",
    "Instant",
  ].includes(mode);
  function launch(name) {
    clock.current?.stop();
    pause(false);
    finish(false);
    configure(false);
    title(name);
    start((old) => ({
      mode: startup(name, false, reduced.matches),
      id: old.id + 1,
    }));
  }
  function toggle() {
    if (!done && clock.current) pause(clock.current.toggle());
  }
  useEffect(() => {
    const motion = () => {
      reduce(reduced.matches);
      if (reduced.matches) launch("Reduced motion");
    };
    const blocked = () => {
      mute(false);
      audio.enable(false);
    };
    reduced.addEventListener("change", motion);
    window.addEventListener("soundblocked", blocked);
    return () => {
      reduced.removeEventListener("change", motion);
      window.removeEventListener("soundblocked", blocked);
    };
  }, []);
  useLayoutEffect(() => {
    const stats = { mode, licensed, requested: performance.now() };
    onStats?.(stats);
    audio.mode(mode);
    const player = (clock.current = play({
      mode,
      stage: stage.current,
      meter: meter.current,
      stats,
      audio,
      onAct: title,
      onFinish: () => {
        save("seen", "yes");
        finish(true);
        stats.finished = performance.now();
        onArrival?.({ source, mode });
      },
    }));
    const key = (e) => {
      if (e.key === "Escape") {
        configure(false);
        player.finish();
      } else if (e.key === " " && e.target === document.body) {
        e.preventDefault();
        toggle();
      }
    };
    document.addEventListener("keydown", key);
    return () => {
      document.removeEventListener("keydown", key);
      player.stop();
    };
  }, [run]);
  const motion = !simple && !low;
  return (
    <main
      ref={stage}
      data-mode={mode}
      className={(done ? "arrived " : "") + (motion ? "motion" : "quiet")}
    >
      <div className="viewport" />
      {!done && motion && (
        <div className="connections entry">
          <Routes data={{}} />
        </div>
      )}
      <canvas hidden className="scene" />
      <div className="fallback">
        <img src={emblem} alt="The Starforge" />
      </div>
      {!done && simple && (
        <div className="still">
          <img
            src={mode === "Reconnection" ? emblem : signature}
            alt="Astral Forge"
          />
        </div>
      )}
      {done && (
        <Core
          source={source}
          motion={motion}
          simulate={set}
          returnTo={() => launch("Reconnection")}
        />
      )}
      <header>
        {!done && (
          <span className="brand">
            <img src={emblem} alt="" />
            FIRST IGNITION
          </span>
        )}
        <div className="badge">
          {source.simulated ? "Simulated events" : "Initialization"}
        </div>
        <button
          aria-label="Startup settings"
          aria-expanded={settings}
          onClick={() => configure(!settings)}
        >
          <Settings2 size={18} />
        </button>
      </header>
      {settings && (
        <aside>
          <h2>Startup</h2>
          <label>
            On launch
            <select
              value={pref}
              onChange={(e) => {
                prefer(e.target.value);
                save("preference", e.target.value);
              }}
            >
              <option>Auto</option>
              {Object.keys(modes).map((m) => (
                <option key={m}>{m}</option>
              ))}
            </select>
          </label>
          <p>
            {low
              ? "System reduced motion is active."
              : pref === "Auto"
                ? "First Ignition once, then Awakening."
                : "Saved for this preview."}
          </p>
          <button onClick={() => launch(pref === "Auto" ? "Awakening" : pref)}>
            Preview startup <Play size={14} />
          </button>
        </aside>
      )}
      <footer>
        <button
          aria-label={sound ? "Mute" : "Enable sound"}
          aria-pressed={sound}
          onClick={() => {
            audio.enable(!sound);
            mute(!sound);
            if (!sound && !done) clock.current.sound();
          }}
        >
          {sound ? <Volume2 size={18} /> : <VolumeX size={18} />}
        </button>
        <input
          aria-label="Volume"
          type="range"
          min="0"
          max="1"
          step=".01"
          value={volume}
          onChange={(e) => {
            level(+e.target.value);
            audio.volume(+e.target.value);
          }}
        />
        {!done ? (
          <>
            <button aria-label={paused ? "Resume" : "Pause"} onClick={toggle}>
              {paused ? <Play size={16} /> : <Pause size={16} />}
            </button>
            <span className="act" aria-live="polite">
              {motion ? <Heading key={act} text={act} /> : act}
            </span>
            <progress
              ref={meter}
              max="100"
              value="0"
              aria-label="Presentation"
            />
            <button className="skip" onClick={() => clock.current.finish()}>
              {motion ? <Light text="Skip" /> : "Skip"}{" "}
              <SkipForward size={14} />
            </button>
          </>
        ) : (
          <button className="replay" onClick={() => launch("First Ignition")}>
            <RotateCcw size={16} />
            {motion ? (
              <Light text="Replay First Ignition" />
            ) : (
              "Replay First Ignition"
            )}
          </button>
        )}
      </footer>
    </main>
  );
}
