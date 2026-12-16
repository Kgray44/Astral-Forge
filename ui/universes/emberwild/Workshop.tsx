import { useState } from "react";
import {
  hours,
  profiles,
  seasons,
  limits,
  cadence,
  softwareCap,
  type Change,
  type Preferences,
} from "../registry";
import {
  SlidersHorizontal,
  Sun,
  Leaf,
  Volume2,
  ScanEye,
  Music2,
} from "lucide-react";

type Props = { p: Preferences; change: Change };
export function Quality({ p, change }: Props) {
  return (
    <label>
      <span>Quality</span>
      <select
        aria-label="Quality"
        title="Rendering quality"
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
  const [chapter, open] = useState(0);
  const subjects = [
    { label: "Season", title: "The almanac", emblem: Sun },
    { label: "Optics", title: "The looking glass", emblem: ScanEye },
    { label: "Sound", title: "Woodland music", emblem: Music2 },
  ];
  return (
    <div
      className="ew-shop"
      role="region"
      aria-label="Workshop controls"
      tabIndex={0}
    >
      <div className="ew-workleaf" key={chapter}>
        <h2>{subjects[chapter].title}</h2>
        {chapter === 0 && (
          <>
            <svg
              className="ew-day"
              aria-hidden="true"
              viewBox="0 0 350 88"
              stroke="currentColor"
              fill="none"
            >
              <path
                d="M26 75Q171 -56 324 75M22 75H328M142 83H208"
                strokeDasharray="2 4"
              />
              <path d="M2 74Q80 63 120 71T214 71T348 73 M148 74a27 27 0 0154 0M152 74a23 23 0 0146 0" />
              {Array.from({ length: 21 }, (_, i) => (
                <path
                  key={i}
                  transform={"rotate(" + (i * 8.5 - 85) + " 175 74)"}
                  d={i % 2 ? "M175 44v-6" : "M175 44v-13"}
                />
              ))}
              <path
                d="M175 74l-5-22 5-30 5 30Z"
                transform={
                  "rotate(" +
                  ([-62, 0, 62, 89][hours.indexOf(p.hour)] ?? 0) +
                  " 175 74)"
                }
                fill="#923914"
              />
              <circle cx="175" cy="74" r="5" fill="#bd782b" />
              <path
                d="M22 71l15-30 14 30m-9 1 17-42 21 40m-13 1 15-34 19 34m158 0 18-35 14 35m-9 1 19-45 21 44"
                fill="#214634"
                stroke="none"
              />
            </svg>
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
            {!folio && (
              <p>Turn the brass dial in the grove to change the hour.</p>
            )}
          </>
        )}
        {chapter === 1 && (
          <>
            <div className="ew-pair">
              <Quality {...{ p, change }} />
              <span>
                {folio
                  ? "3D off · Folio"
                  : !motion || !p.animation || !cadence(p)
                    ? "Updates on demand"
                    : software
                      ? softwareCap(p) + " FPS · software"
                      : cadence(p) + " FPS ceiling"}
              </span>
            </div>
            {toggle("animation", "Environmental motion")}
            {toggle("contrast", "High contrast")}
            {range("scale", "Text scale", "%", 5)}
            <details>
              <summary>Rendering limits</summary>
              <p>
                Quality sets the upper limits. Gaming stops continuous
                animation.
                {software &&
                  " Software 3D also limits vegetation, geometry and particles."}
                Detail levels run from 0 to 3.
              </p>
              {range("cap", "Frame cap", " FPS", 5)}
              {range("resolution", "Resolution", "%", 5)}
              {range("exposure", "Film exposure", "%", 5)}
              {range("depthOfField", "Depth of field", "%", 5)}
              <p>
                Depth of field softens the woods behind the Heart and inspected
                stones in Immersive or Showcase. High contrast keeps every
                distance sharp. Requires an HDR buffer.
                {software && " Turn off environmental motion for software 3D."}
              </p>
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
          </>
        )}
        {chapter === 2 && (
          <>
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
          </>
        )}
        <button className="ew-open" onClick={observation}>
          <SlidersHorizontal />
          Sensors &amp; Windows diagnostics
        </button>
      </div>
      <div className="ew-bindings" role="group" aria-label="Almanac bookmarks">
        {subjects.map(({ label, emblem: Icon }, i) => (
          <button
            key={label}
            aria-label={label}
            aria-pressed={chapter === i}
            onClick={() => open(i)}
          >
            <Icon aria-hidden="true" />
            {label}
          </button>
        ))}
      </div>
    </div>
  );
}
