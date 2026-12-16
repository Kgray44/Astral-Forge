export type Quality =
  | "Measured"
  | "Derived"
  | "Estimated"
  | "Unsupported"
  | "Denied"
  | "Missing"
  | "Reset"
  | "Stale";
export interface Metric {
  name: string;
  device: string;
  unit: string;
  source: string;
  quality: Quality;
  value: number | null;
}
export interface Batch {
  utc: number;
  mono: number;
  boot: number;
  run: number;
  seq: number;
  interval: number;
  gap: boolean;
  version: number;
  cpu: string;
  gpu: string;
  metrics: Record<string, Metric>;
}
export interface Selection {
  version: number;
  profile: string;
  adaptive: boolean;
  custom_seconds: number;
  sensors: boolean;
}
export interface Snapshot {
  observation?: Selection;
  policy?: {
    core_seconds: number;
    sources: string[];
    series: number;
    flush: number;
    diagnostics: string[];
    retention: string;
  };
  minimized?: boolean;
  paused: boolean;
  age: number;
  latest: Batch | null;
  storage: string;
  faults: number;
  acquisition_us?: number | null;
  saved: number;
  dropped: number;
  losses?: {
    queue_full: number;
    writer_closed: number;
    append_failed: number;
    failed_ticks: number;
  };
  days: number;
  mib: number;
}
export interface Point {
  utc: number;
  run: number | string;
  seq: number;
  gap: boolean;
  metric?: Metric | null;
}
export interface History {
  points: Point[];
  damaged: number;
  truncated: boolean;
}
export function status(s: Snapshot | undefined, elapsed: number) {
  if (!s) return "Waiting";
  if (s.paused) return "Paused";
  if (s.observation?.profile === "Dormant") return "Dormant";
  if (!s.latest) return "Waiting";
  if (s.latest.version !== 1) return "Incompatible";
  return elapsed + s.age >= Math.max(3100, (s.policy?.core_seconds ?? 1) * 2000)
    ? "Stale"
    : "Live";
}
// Windows can leave document.hidden false while the scene is suspended.
// Keep evaluating freshness, but avoid changing the age text every second.
export function sampleLabel(
  visible: boolean,
  s: Snapshot | undefined,
  elapsed: number,
  graphicsAgeUs?: number,
) {
  if (!visible) {
    if (!s?.latest) return "Waiting";
    const stamp = new Date(s.latest.utc).toISOString().slice(11, 19);
    return "Core " + stamp + " UTC";
  }
  if (graphicsAgeUs != null)
    return (graphicsAgeUs / 1e6).toFixed(1) + " s at last check";
  if (!s?.latest) return "Waiting";
  return ((s.age + elapsed) / 1000).toFixed(1) + " s at last check";
}
export function moving(
  visible: boolean,
  reduce: boolean,
  paused: boolean,
  flat: boolean,
) {
  return visible && !reduce && !paused && !flat;
}
// A legacy key can be reused for a different counter or device. Keep
// every sample reachable with the scrubber but draw only one definition.
export function historyLane(points: Point[], index: number, fallback?: Metric) {
  const metric = points[index]?.metric ?? fallback;
  let excluded = 0;
  const lane = points.map((p) => {
    const m = p.metric;
    if (!m) return p;
    if (
      metric &&
      m.device === metric.device &&
      m.unit === metric.unit &&
      m.source === metric.source &&
      m.name === metric.name
    )
      return p;
    excluded++;
    return { ...p, gap: true, metric: null };
  });
  return { lane, metric, excluded };
}
export function segments(points: Point[]) {
  const groups: Point[][] = [];
  let prev: Point | undefined;
  for (const p of points) {
    if (p.metric?.value == null) {
      prev = undefined;
      continue;
    }
    if (
      !prev ||
      p.gap ||
      p.run !== prev.run ||
      p.seq !== prev.seq + 1 ||
      p.metric.device !== prev.metric?.device ||
      p.metric.unit !== prev.metric?.unit ||
      p.metric.source !== prev.metric?.source ||
      p.metric.name !== prev.metric?.name ||
      p.utc - prev.utc > 2100 ||
      p.utc <= prev.utc
    )
      groups.push([]);
    groups.at(-1)!.push(p);
    prev = p;
  }
  return groups;
}
