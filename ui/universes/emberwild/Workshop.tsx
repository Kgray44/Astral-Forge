import {
  hours,
  profiles,
  seasons,
  limits,
  cadence,
  type Change,
  type Preferences,
} from "../registry";
import { SlidersHorizontal, Sun, Leaf, Volume2 } from "lucide-react";

type Props = { p: Preferences; change: Change };
export function Quality({ p, change }: Props) {
  return (
    <label>
      Quality
      <select
        aria-label="Quality"
        value={p.profile}
        onChange={(e) =>
          change({ profile: e.target.value as Preferences["profile"] })
        }
      >
        {profiles.map((x) => (
          <option key={x}>{x}</option>
        ))}
      </select>
    </label>
  );
}
export function Workshop({
  p,
  change,
  observation,
  software,
  motion,
  folio,
}: {
  observation: () => void;
  software: boolean;
  motion: boolean;
  folio: boolean;
} & Props) {
  function range(key: keyof typeof limits, name: string, unit = "", step = 1) {
    const [min, max] = limits[key];
    return (
      <label key={key}>
        {name}
        <input
          type="range"
          min={min}
          max={max}
          step={step}
          value={p[key]}
          onChange={(e) => change({ [key]: Number(e.target.value) })}
        />
        <output>
          {p[key]}
          {unit}
        </output>
      </label>
    );
  }
  function toggle(
    key: {
      [K in keyof Preferences]: Preferences[K] extends boolean ? K : never;
    }[keyof Preferences],
    name: string,
  ) {
    return (
      <label key={key}>
        <input
          type="checkbox"
          checked={p[key]}
          onChange={(e) => change({ [key]: e.target.checked })}
        />
        {name}
      </label>
    );
  }
  return (
    <div className="ew-shop" aria-label="Workshop controls">
      <h2>Light &amp; weather</h2>
      <div className="ew-pair">
        <label>
          <Sun />
          Time
          <select
            value={p.hour}
            onChange={(e) =>
              change({ hour: e.target.value as Preferences["hour"] })
            }
          >
            {hours.map((x) => (
              <option key={x}>{x}</option>
            ))}
          </select>
        </label>
        <label>
          <Leaf />
          Season
          <select
            value={p.season}
            onChange={(e) =>
              change({ season: e.target.value as Preferences["season"] })
            }
          >
            {seasons.map((x) => (
              <option key={x}>{x}</option>
            ))}
          </select>
        </label>
      </div>
      {toggle("rain", "Simulated rain")}
      {range("light", "Light", "%", 5)}
      {range("fog", "Mist", "%", 5)}
      <h2>Rendering</h2>
      <div className="ew-pair">
        <Quality {...{ p, change }} />
        <span>
          {folio
            ? "3D off · Folio"
            : !motion || !p.animation || !cadence(p)
              ? "Updates on demand"
              : software
                ? "2 FPS · software"
                : cadence(p) + " FPS ceiling"}
        </span>
      </div>
      {toggle("animation", "Environmental motion")}
      {toggle("contrast", "High contrast")}
      {range("scale", "Text scale", "%", 5)}
      <details>
        <summary>Rendering limits</summary>
        <p>
          Quality sets the upper limits. Gaming stops continuous animation.
          Detail levels run from 0 to 3.
        </p>
        {range("cap", "Frame cap", " FPS", 5)}
        {range("resolution", "Resolution", "%", 5)}
        {range("strength", "Telemetry effects", "%", 5)}
        {toggle("dynamic", "Adaptive resolution")}
        {range("textures", "Texture detail")}
        {range("detail", "Geometry")}
        {range("plants", "Vegetation")}
        {range("particles", "Particles")}
        {toggle("water", "Moving water")}
        {toggle("reflections", "Sky reflections")}
        {toggle("occlusion", "Contact shading")}
        {toggle("shadows", "Directional shadows")}
        {range("shadowRange", "Shadow reach", " m")}
      </details>
      <h2>
        <Volume2 />
        Soundscape
      </h2>
      {toggle("sound", "Enable woodland audio")}
      {p.sound && (
        <>
          {range("ambient", "Ambience", "%")}
          {range("interaction", "Interaction", "%")}
          {toggle("resonance", "Resonance from system activity")}
        </>
      )}
      <button className="ew-open" onClick={observation}>
        <SlidersHorizontal />
        Sensors &amp; Windows diagnostics
      </button>
      <p>Startup and Astral appearance are in the header settings.</p>
    </div>
  );
}
