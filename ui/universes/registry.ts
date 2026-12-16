import type { Budget, Weather, Binding } from "./emberwild/types.ts";

export type Universe = "astral" | "emberwild";
export type Route = "core" | "atlas" | "signals" | "history" | "settings";
export const routes: Route[] = [
  "core",
  "atlas",
  "signals",
  "history",
  "settings",
];
export type Manifest = {
  name: string;
  description: string;
  pages: Record<Route, string>;
  modes: readonly [string, string];
  optional: string[];
  required: string[];
  assets: string[];
  fallback: string;
  camera: string;
  interaction: string;
  accessibility: string;
  settings: string;
  diagnostics: string;
};
export const universes: Record<Universe, Manifest> = {
  astral: {
    name: "Astral",
    description:
      "An orbital observatory with precision instruments and a live inspector.",
    pages: {
      core: "System Core",
      atlas: "Hardware Atlas",
      signals: "Signals",
      history: "History",
      settings: "Appearance",
    },
    modes: ["Spatial", "Flat"],
    required: ["DOM"],
    optional: ["WebGL2", "motion-kit"],
    assets: ["ion", "stars", "veil", "First Ignition"],
    fallback: "Flat",
    camera: "Orbital",
    interaction: "Node focus",
    accessibility: "Flat and reduced motion",
    settings: "Appearance and startup",
    diagnostics: "Signals · Overhead",
  },
  emberwild: {
    name: "Emberwild",
    description:
      "A woodland sanctuary of carved stone, copper and living fire.",
    pages: {
      core: "The Sanctuary",
      atlas: "The Ancient Archive",
      signals: "The River of Time",
      history: "The Chronicle",
      settings: "The Artificer’s Workshop",
    },
    modes: ["Woodland", "Folio"],
    required: ["DOM"],
    optional: ["WebGL2", "Web Audio"],
    assets: ["Grove", "Broken seal", "Inscriptions", "Lectern and astrolabe"],
    fallback: "Folio",
    camera: "Guided inspection",
    interaction: "Ray selection and device index",
    accessibility: "Folio, high contrast and reduced motion",
    settings: "Workshop",
    diagnostics: "Presentation and Signals · Overhead",
  },
};
export const profiles = [
  "Eco",
  "Balanced",
  "Immersive",
  "Showcase",
  "Gaming",
] as const;
export const hours = [
  "Dawn",
  "Midday",
  "Sunset",
  "Night",
  "Local time",
  "Cycle",
] as const;
export const seasons = ["Green", "Autumn", "Winter"] as const;
export const defaults = {
  universe: "astral" as Universe,
  flat: false,
  folio: false,
  profile: "Balanced" as (typeof profiles)[number],
  hour: "Dawn" as (typeof hours)[number],
  season: "Green" as (typeof seasons)[number],
  rain: false,
  light: 100,
  exposure: 100,
  depthOfField: 0,
  fog: 55,
  strength: 75,
  dynamic: true,
  resolution: 100,
  cap: 60,
  animation: true,
  shadows: true,
  shadowRange: 14,
  water: true,
  reflections: true,
  occlusion: true,
  plants: 3,
  particles: 3,
  textures: 3,
  detail: 3,
  sound: false,
  ambient: 25,
  interaction: 30,
  resonance: false,
  contrast: false,
  scale: 100,
};
export type Preferences = typeof defaults;
export type Change = (fields: Partial<Preferences>) => void;
const enums = {
  universe: Object.keys(universes),
  profile: profiles,
  hour: hours,
  season: seasons,
};
export const limits = {
  light: [50, 150],
  exposure: [70, 130],
  depthOfField: [0, 100],
  fog: [0, 100],
  strength: [0, 100],
  resolution: [50, 125],
  cap: [10, 120],
  shadowRange: [6, 24],
  plants: [0, 3],
  particles: [0, 3],
  textures: [0, 3],
  detail: [0, 3],
  ambient: [0, 100],
  interaction: [0, 100],
  scale: [100, 150],
} as const;
export function parsePreferences(raw: string | null): Preferences {
  const next = { ...defaults };
  try {
    const data = JSON.parse(raw ?? "{}");
    for (const key of Object.keys(defaults) as (keyof Preferences)[]) {
      const value = data[key];
      if (typeof value !== typeof defaults[key]) continue;
      if (
        key in enums &&
        !(enums[key as keyof typeof enums] as readonly string[]).includes(value)
      )
        continue;
      if (typeof value === "number") {
        const [min, max] = limits[key as keyof typeof limits];
        if (!Number.isInteger(value) || value < min || value > max) continue;
      }
      Object.assign(next, { [key]: value });
    }
  } catch {
    return { ...defaults };
  }
  return next;
}
export const storageKey = "astral.universes.v1";
// The store belongs to a single presentation session. Loading never writes.
// If storage was unreadable, keep edits temporary until a fresh session can
// see the previous settings. A write failure can recover on the next edit.
export function presentationSettings(
  storage: () => Pick<Storage, "getItem" | "setItem"> = () => localStorage,
) {
  let p = { ...defaults };
  let unreadable = false;
  try {
    p = parsePreferences(storage().getItem(storageKey));
  } catch {
    unreadable = true;
  }
  return {
    initial: { p, failure: unreadable },
    update(fields: Partial<Preferences>) {
      p = { ...p, ...fields };
      if (unreadable) return { p, failure: true };
      try {
        storage().setItem(storageKey, JSON.stringify(p));
        return { p, failure: false };
      } catch {
        return { p, failure: true };
      }
    },
  };
}
export function budget(p: Preferences): Budget {
  const tier = Math.min(3, profiles.indexOf(p.profile));
  const level = p.profile === "Gaming" ? 0 : tier;
  return {
    tier: level,
    detail: Math.min(p.detail, level),
    plants: Math.min(p.plants, level),
    textures: Math.min(p.textures, level),
    particles: Math.min(p.particles, level),
    shadows: p.shadows && level > 0,
    water: p.water,
    reflections: p.reflections && level > 0,
    occlusion: p.occlusion,
  };
}
export function cadence(p: Preferences) {
  return Math.min(p.cap, [15, 30, 60, 120, 0][profiles.indexOf(p.profile)]);
}
// Software 3D is a session opt-in. On the heavier profiles, retain the
// inscription resolution and surface maps, but bound scene assembly and
// leave CPU time for fresh IPC and the collector between submissions.
export function softwareBudget(b: Budget): Budget {
  return {
    ...b,
    software: true,
    detail: Math.min(b.detail, b.tier === 3 ? 2 : 1),
    plants: Math.min(b.plants, 1),
    particles: Math.min(b.particles, 1),
    shadows: false,
    reflections: false,
  };
}
export function softwareCap(p: Preferences) {
  return p.profile === "Immersive" || p.profile === "Showcase" ? 1 : 2;
}
// Gaming schedules no autonomous frames. Its input and sample redraws
// still respect the same hardware ceiling as the continuous profiles.
export function minimumInterval(
  p: Preferences,
  software: boolean,
  settled = false,
) {
  // Let software adapters finish camera moves at the interactive ceiling.
  // Once settled, spend at most one draw per second on ambient motion.
  const limit = software ? (settled ? 1 : softwareCap(p)) : 120;
  return 1000 / Math.min(cadence(p) || 10, limit);
}
export function bufferScale(
  p: Preferences,
  tier: number,
  software: boolean,
  width: number,
  height: number,
  dpr: number,
  adapt: number,
) {
  const pixels = software
    ? [270000, 390000, 405000, 440000][tier]
    : [850000, 1700000, 3200000, 5300000][tier];
  const requested =
    (Math.min(
      Math.max(dpr, [1, 1, 1.12, 1.35][tier]),
      [1, 1.25, 1.6, 2][tier],
    ) *
      p.resolution) /
    100;
  const base = Math.min(
    requested,
    Math.sqrt(pixels / (width * height)),
    4096 / Math.max(width, height),
  );
  return base * (p.dynamic ? Math.max(0.6, Math.min(1, adapt)) : 1);
}
export function atmosphere(
  p: Preferences,
  localHour: number,
  seconds: number,
): Weather {
  const presets = [
    [0.62, 0.86, 0],
    [1, 0.12, 0.5],
    [0.41, 1, 1],
    [0, 0, 0.4],
  ] as const;
  const phase =
    p.hour === "Local time"
      ? (localHour / 6 + 3) % 4
      : p.hour === "Cycle"
        ? (seconds / 180) % 4
        : hours.indexOf(p.hour);
  const at = Math.floor(phase),
    f = phase - at;
  const blend = (i: 0 | 1 | 2) =>
    presets[at][i] + (presets[(at + 1) % 4][i] - presets[at][i]) * f;
  return {
    sun: blend(0),
    warmth: blend(1),
    west: blend(2),
    rain: +p.rain,
    autumn: +(p.season === "Autumn"),
    snow: +(p.season === "Winter"),
    light: p.light / 100,
    fog: p.fog / 100,
  };
}
export type SceneInput = {
  journal?: boolean;
  detailPage?: number;
  sheet?: "book" | "scroll" | "ledger" | "bench";
  trace?: { t: number; gap: boolean; [id: string]: number | boolean | null }[];
  channel?: string;
  operate?: () => void;
  blurred?: boolean;
  heart?: boolean;
  page: number;
  data: Binding;
  selected: string;
  selectedAt?: number;
  preferences: Preferences;
  visible: boolean;
  motion: boolean;
  select: (id: string) => void;
  chapter?: { name: string; line: string; stamp: string };
};
export type SceneStats = {
  software: boolean;
  frames: number;
  pacingSamples: number;
  lensMiB: number;
  lensUnavailable: boolean;
  frameMs: number;
  p95: number;
  submitMs: number;
  calls: number;
  triangles: number;
  culledFaces: number;
  visibilityBytes: number;
  geometries: number;
  textures: number;
  programs: number;
  particles: number;
  textureMiB: number;
  geometryMiB: number;
  scale: number;
  initMs: number;
  selectionMs: number | null;
  gpuMs: number | null;
};
export type SceneHandle = {
  update: (input: SceneInput) => void;
  dispose: () => void;
};
export type Mount = (
  canvas: HTMLCanvasElement,
  input: SceneInput,
  b: Budget,
  report: (s: SceneStats) => void,
  fail: (reason: string) => void,
) => SceneHandle;
