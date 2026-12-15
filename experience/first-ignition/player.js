import { studio } from "./renderer";
import { presentationCadence } from "./cadence.mjs";
import cloudMap from "./gas.png";
let baked;
import { modes, arrival, reveal } from "./choreography.mjs";

export function skyImage() {
  if (!baked) {
    baked = new Image();
    baked.alt = "";
    baked.className = "skyPlate";
    baked.src = cloudMap;
  }
  return baked;
}

// This clock belongs to a single presentation. No hardware dependencies.
export function play({
  mode,
  stage,
  meter,
  audio,
  onFinish,
  onAct,
  stats,
  native = false,
}) {
  const duration = modes[mode];
  const due = presentationCadence();
  let begun = false,
    elapsed = 0,
    previous = 0,
    id = 0,
    engine,
    closed = false,
    paused = false,
    suspended = false;
  const hidden = () => document.hidden || suspended;
  let frame = 0,
    lastAct = "",
    slow = 0,
    limit = native ? 1600 : 1920,
    lastPaint = 0;
  const full = mode === "First Ignition",
    wake = mode === "Awakening";
  if (full || wake) skyImage();
  const scene = stage.querySelector(".scene");
  scene.hidden = true;
  scene.width = scene.height = 1;
  const canvas = document.createElement("canvas");
  canvas.className = "movie";
  stage.querySelector(".viewport").append(canvas);
  const size = () => {
    const w = stage.clientWidth,
      h = stage.clientHeight;
    const scale = Math.min(window.devicePixelRatio || 1, limit / w, 1200 / h);
    return [
      Math.max(1, Math.round(w * scale)),
      Math.max(1, Math.round(h * scale)),
    ];
  };
  function resize() {
    if (engine) engine.resize(...size());
    if (paused && !hidden()) paint();
  }
  function release() {
    if (engine) {
      engine.dispose();
      engine = null;
    }
    canvas.width = canvas.height = 1;
    canvas.remove();
  }
  function lost(e) {
    e.preventDefault();
    if (!closed) {
      stats.fallback = true;
      release();
      finish();
    }
  }
  function paint() {
    const fraction = Math.min(1, elapsed / duration);
    if (engine) {
      // Awakening starts with the finished emblem. An orbit expansion answers the chord.
      const t = full
        ? elapsed
        : reveal + Math.max(0, (fraction - 0.24) / 0.76) * (arrival - reveal);
      engine.render(t, wake);
    }
    if (stats.sample) stats.sample(performance.now(), elapsed);
    frame++;
    stats.count = frame;
    stage.style.setProperty("--progress", fraction);
    stage.style.setProperty(
      "--entry",
      full
        ? Math.max(0, (elapsed - 12.95) / 1.35)
        : wake
          ? Math.max(0, (fraction - 0.53) / 0.47)
          : 0,
    );
    meter.value = fraction * 100;
    const act = full
      ? elapsed < 2.88
        ? "Observe"
        : elapsed < 5.08
          ? "Understand"
          : elapsed < 7.8
            ? "Refine"
            : elapsed < 9.97
              ? "Transcend"
              : elapsed < reveal
                ? "The Starforge"
                : "System Core"
      : mode;
    if (act !== lastAct) {
      lastAct = act;
      onAct(act);
    }
  }
  function stop() {
    closed = true;
    cancelAnimationFrame(id);
    audio.stop();
    canvas.removeEventListener("webglcontextlost", lost);
    window.removeEventListener("resize", resize);
    document.removeEventListener("visibilitychange", visibility);
    release();
  }
  function finish() {
    if (closed) return;
    if (engine && elapsed >= duration) {
      // Copy the actual endpoint before retiring the WebGL context.
      scene.width = canvas.width;
      scene.height = canvas.height;
      scene.getContext("2d").drawImage(canvas, 0, 0);
      scene.hidden = false;
    } else scene.hidden = true;
    stop();
    onFinish();
  }
  function tick(now) {
    id = 0;
    if (closed || hidden() || paused) return;
    const delta = previous ? now - previous : 0;
    previous = now;
    elapsed = Math.min(duration, elapsed + delta / 1000);
    if (engine && frame > 4 && limit > 960) {
      slow = delta > 22 ? slow + 1 : Math.max(0, slow - 1);
    }
    if (slow >= 10) {
      limit = Math.max(960, Math.floor(limit * 0.76));
      slow = 0;
      resize();
      stats.limit = limit;
    }
    const draw = native && engine ? due(delta) : now - lastPaint >= (engine ? 10 : 32);
    if (draw || elapsed >= duration) {
      paint();
      lastPaint = now;
    }
    if (elapsed >= duration) return finish();
    id = requestAnimationFrame(tick);
  }
  function visibility() {
    if (closed) return;
    previous = 0;
    cancelAnimationFrame(id);
    id = 0;
    stage.classList.toggle("paused", paused || hidden());
    if (paused || hidden()) audio.stop();
    else {
      if (begun) audio.seek(elapsed);
      id = requestAnimationFrame(begun ? tick : begin);
    }
  }
  function begin() {
    if (closed || hidden()) return;
    if ((full || wake) && !baked.complete) {
      id = requestAnimationFrame(begin);
      return;
    }
    if (!duration) return finish();
    begun = true;
    if (full || wake) {
      try {
        engine = studio(canvas, ...size(), false, baked, wake, native);
        stats.renderer = engine.stats;
      } catch {
        stats.fallback = true;
        return finish();
      }
    }
    stats.started = performance.now();
    paint();
    stats.firstSubmit = performance.now();
    visibility();
  }
  canvas.addEventListener("webglcontextlost", lost);
  window.addEventListener("resize", resize);
  document.addEventListener("visibilitychange", visibility);
  if (!duration) finish();
  else visibility();
  return {
    stop,
    finish,
    toggle() {
      paused = !paused;
      visibility();
      return paused;
    },
    sound() {
      if (!paused && !hidden()) audio.seek(elapsed);
    },
    suspend(value) {
      if (suspended === value) return;
      suspended = value;
      visibility();
    },
  };
}

export function soundtrack() {
  let active,
    level = 0.32,
    enabled = false,
    clip;
  function stop() {
    const old = active;
    active = null;
    if (!old) return;
    const v = old.volume,
      t = performance.now();
    const fade = () => {
      const remain = Math.max(0, 1 - (performance.now() - t) / 125);
      old.volume = v * remain;
      if (remain > 0) setTimeout(fade, 16);
      else {
        old.pause();
        old.removeAttribute("src");
        old.load();
      }
    };
    fade();
  }
  function seek(elapsed) {
    stop();
    if (
      !enabled ||
      !clip ||
      elapsed >= (clip === "First-Ignition" ? 12.4 : 1.85)
    )
      return;
    const track = (active = new Audio(clip + ".wav"));
    track.onended = () => {
      if (active === track) active = null;
    };
    track.currentTime = elapsed;
    track.volume = 0;
    track
      .play()
      .then(() => {
        const t = performance.now();
        function ramp() {
          if (active !== track) return;
          const f = Math.min(1, (performance.now() - t) / 90);
          track.volume = level * f;
          if (f < 1) setTimeout(ramp, 16);
        }
        ramp();
      })
      .catch(() => {
        if (active === track) window.dispatchEvent(new Event("soundblocked"));
      });
  }
  return {
    stop,
    seek,
    mode(name) {
      clip =
        name === "First Ignition"
          ? "First-Ignition"
          : name === "Awakening"
            ? "Awakening"
            : null;
    },
    volume(v) {
      level = v;
      if (active) active.volume = v;
    },
    enable(value) {
      enabled = value;
      if (!value) stop();
    },
  };
}
