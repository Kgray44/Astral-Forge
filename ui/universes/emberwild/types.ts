import type { Metric } from "../../contract.ts";

export type Family =
  | "cpu"
  | "gpu"
  | "igpu"
  | "memory"
  | "storage"
  | "network"
  | "npu"
  | "thermal"
  | "battery"
  | "cooling"
  | "power"
  | "other";
export type Relic = {
  id: string;
  family: Family;
  label: string;
  reading: string;
  quality: string;
  metric: Metric;
  observed: number | null; // UTC ms
  details: {
    observed?: number | null;
    key: string;
    metric: Metric;
    reading: string;
  }[];
  level: number | null;
  incoming: number | null;
  outgoing: number | null; // normalized artistic targets
  warning?: string;
};
export type Binding = {
  relics: Relic[];
  activity: number | null;
  cpu: number | null;
  gpu: number | null;
  thermal: number | null;
  wind: number | null;
  warnings: string[];
};
export type Budget = {
  software?: boolean; // detected at mount, never stored as a preference
  tier: number; // 0 eco, 1 balanced, 2 immersive, 3 showcase
  detail: number;
  plants: number;
  particles: number;
  textures: number; // integer 0 through 3
  shadows: boolean;
  water: boolean;
  reflections: boolean;
  occlusion: boolean;
};
export type Weather = {
  sun: number;
  warmth: number;
  west: number; // canopy light travel, dawn (0) to sunset (1)
  rain: number;
  autumn: number;
  snow: number;
  fog: number; // 0..1
  light: number; // 0.5..1.5
};
export type Frame = {
  blurred?: boolean;
  journal?: boolean;
  heart?: boolean;
  detailPage?: number;
  time: number;
  dt: number; // accumulated animation seconds and delta
  motion: boolean;
  page: number; // 0 Sanctuary, 1 Archive, 2 River, 3 Chronicle, 4 Workshop
  selected: string; // "" for overview
  aspect: number;
  weather: Weather;
  data: Binding;
  intensity: number; // effect gain 0..1
};
