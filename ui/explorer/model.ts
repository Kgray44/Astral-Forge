import type { Batch, Metric, Point, Snapshot } from "../contract.ts";

export const MAX_SERIES = 8192,
  MAX_LANES = 6,
  SECOND = 1_000_000;
// Preserve existing dashboard keys for the native bridge only. A v1
// provider whose literal name is "Phase 1" must retain its own namespace.
export const keyOf = (provider: string, id: string) =>
  JSON.stringify(
    provider === "Phase 1"
      ? [provider, id, "v1"]
      : [provider === "phase1.sentinel" ? "Phase 1" : provider, id],
  );
export const nativeKey = (id: string) => keyOf("phase1.sentinel", id);
export const validInt = (n: unknown): n is number =>
  Number.isSafeInteger(n) && (n as number) >= 0;
export const finite = (n: unknown): n is number =>
  typeof n === "number" && Number.isFinite(n);
export function requireValid(
  ok: unknown,
  reason = "Invalid recording",
): asserts ok {
  if (!ok) throw new Error(reason);
}
export type Channel = {
  key: string;
  id: string;
  provider: string;
  source: string;
  name: string;
  unit: string;
  domain: string;
  device: string;
  canonical?: string;
  label: string;
  family: string;
  kind: string;
  state: string;
  origin: string;
  stale: number;
  verification: string;
  raw: unknown;
};
export type Reading = {
  us: number;
  // Optional display decimation across confirmed contiguous source samples.
  sampledFrom?: number;
  mono?: number;
  seq: number;
  run: string;
  gap: boolean;
  quality: string;
  number: number | null;
  exact: string;
  raw: unknown;
};
export type Series = Channel & {
  points: Reading[];
  search: string;
  latest?: Reading;
  received?: number;
  age?: number;
};
function searchText(d: Channel) {
  return [
    d.name,
    d.id,
    d.device,
    d.label,
    d.domain,
    d.family,
    d.provider,
    d.source,
    d.unit,
    d.origin,
    d.kind,
    d.verification,
  ]
    .join(" ")
    .toLowerCase();
}
export type Notice = {
  us: number;
  title: string;
  detail: string;
  key?: string;
};
export type Trial = {
  name: string;
  rep: number;
  start: number;
  end?: number;
  result?: Record<string, number>;
};
export type ProviderInfo = {
  version: string;
  generation: number;
  modes: string[];
  dependencies: Record<string, string>;
  privileges: Record<string, string>;
  conflicts: string[];
  health?: {
    state: string;
    last_fault: string | null;
    diagnostics: Record<string, number>;
  };
};
export const sourceOf = (s: Channel) =>
  s.provider === "Phase 1" ? s.source : s.provider;
export const good = (q: string) =>
  ["Good", "Measured", "Derived", "Estimated", "Recorded", "Wrapped"].includes(
    q,
  );
export function current(s: Series, live: boolean, now: number, status: string) {
  const r = s.latest;
  const age =
    live && s.received != null
      ? (s.age ?? 0) + Math.max(0, now - s.received) * 1000
      : undefined;
  let quality = r?.quality ?? "Missing";
  if (s.state !== "Available") quality = s.state;
  else if (live && status !== "Live") quality = status;
  else if (good(quality) && age != null && age >= s.stale) quality = "Stale";
  return { age, quality, value: good(quality) ? (r?.exact ?? "—") : "—" };
}
function nativeDomain(m: Metric) {
  const d = m.device.split(".")[0];
  if (Object.hasOwn(Object.prototype, d)) return "Unassigned";
  return (
    (
      {
        cpu: "CPU",
        ram: "Memory",
        gpu: "GPU",
        igpu: "GPU",
        npu: "NPU",
        zone: "Thermal",
        cooling: "Cooling",
        disk: "Storage",
        storage: "Storage",
        battery: "Power",
        power: "Power",
        network: "Network",
      } as Record<string, string>
    )[d] ?? "Unassigned"
  );
}
export function nativeChannel(id: string, m: Metric, b: Batch): Channel {
  const { name, device, source, unit, quality } = m;
  const family = Object.hasOwn(Object.prototype, unit)
    ? "Status"
    : id.startsWith("lp.")
      ? "Logical processors"
      : ((
          {
            W: "Power",
            MHz: "Clock",
            "MiB/s": "Throughput",
            MiB: "Capacity",
            "°C": "Temperature",
            "%": "Percentage",
          } as Record<string, string>
        )[unit] ?? "Status");
  return {
    key: nativeKey(id),
    id,
    provider: "Phase 1",
    source,
    name,
    unit,
    domain: nativeDomain(m),
    device,
    label:
      (device === "cpu" ? b.cpu : device.startsWith("gpu.") ? b.gpu : "") ||
      device,
    family,
    kind: "Gauge",
    state: ["Unsupported", "Denied"].includes(quality) ? quality : "Available",
    origin: ["Derived", "Estimated"].includes(quality)
      ? quality
      : source.includes("NVML")
        ? "Driver report"
        : "Unspecified",
    verification: "Phase 1 · no verification field",
    stale: 3_100_000,
    raw: { id, name, device, source, unit, version: b.version },
  };
}
export function nativeReading(p: Point, s: Channel, b?: Batch): Reading {
  const m = p.metric;
  let q: string = m?.quality ?? "Missing";
  if (
    m &&
    (![
      "Measured",
      "Derived",
      "Estimated",
      "Missing",
      "Unsupported",
      "Denied",
      "Reset",
      "Stale",
    ].includes(q) ||
      (m.value != null &&
        ((m.unit === "%" && m.value > 100) ||
          (m.value < 0 && m.unit !== "°C"))) ||
      m.device !== s.device ||
      m.unit !== s.unit ||
      m.source !== s.source ||
      (good(q) ? !finite(m.value) : m.value !== null))
  )
    q = "Invalid";
  const n = good(q) ? (m?.value ?? null) : null;
  return {
    us: p.utc * 1000,
    mono: b ? b.mono * 1000 : undefined,
    seq: p.seq,
    run: String(p.run),
    gap: p.gap,
    quality: q,
    number: n,
    exact: n == null ? "—" : String(n),
    raw: { ...p, boot: b?.boot, mono: b?.mono, interval: b?.interval },
  };
}
export function discontinuous(prev: Reading, p: Reading, stale: number) {
  const dt = p.us - prev.us;
  const sampled = p.sampledFrom === prev.seq;
  return (
    p.gap ||
    p.run !== prev.run ||
    (!sampled && p.seq !== prev.seq + 1) ||
    dt <= 0 ||
    (!sampled && dt > stale) ||
    (p.mono != null &&
      prev.mono != null &&
      (p.mono < prev.mono || Math.abs(p.mono - prev.mono - dt) > 500_000))
  );
}

// Private presentation state. The native sampler and Echo own collection and storage.
export class Book {
  live: boolean;
  capacity: number;
  channels = new Map<string, Series>();
  providers = new Map<string, ProviderInfo>();
  events: Notice[] = [];
  trials: Trial[] = [];
  complete?: boolean;
  first = Infinity;
  last = 0;
  catalog = 0;
  revision = 0;
  samples = 0;
  discarded = 0;
  status = "Waiting";
  stamp = 0;
  snapshot?: Snapshot;
  nativeIds = new Set<string>();
  previous?: Batch;
  watched = new Set<string>();
  periods = new Map<string, number>();
  constructor(live = false, capacity = MAX_SERIES) {
    this.live = live;
    this.capacity = capacity;
  }
  note(event: Notice) {
    if (this.events.length === 256) {
      this.events.shift();
      this.discarded++;
    }
    this.events.push(event);
    this.revision++;
  }
  // A chart can still hold the previous row or its points until the next
  // display tick. Keep the watched key, never its old generation's readings.
  private invalidateLive(s: Series) {
    if (!this.live) return;
    if (s.state !== "Gone") s.state = "Retired";
    s.points.length = 0;
    delete s.latest;
    delete s.received;
    delete s.age;
  }
  evict(s: Series) {
    if (this.channels.get(s.key) !== s) return;
    this.invalidateLive(s);
    this.channels.delete(s.key);
    this.nativeIds.delete(s.key);
    this.catalog++;
    this.revision++;
  }
  describe(d: Channel) {
    const old = this.channels.get(d.key);
    requireValid(
      old || this.channels.size < this.capacity,
      "Catalog exceeds 8,192 metrics",
    );
    if (old) this.invalidateLive(old);
    const s: Series = {
      ...d,
      points: [],
      search: searchText(d),
    };
    this.channels.set(d.key, s);
    this.catalog++;
    this.revision++;
    return s;
  }
  gone(s: Series, us: number, retired = false) {
    if (s.state !== "Gone" && s.state !== "Retired") {
      s.state = retired ? "Retired" : "Gone";
      this.catalog++;
      this.revision++;
      this.note({
        us,
        key: s.key,
        title: retired ? "Series retired" : "Sensor gone",
        detail: s.name,
      });
    }
    if (retired && this.live) this.evict(s);
  }
  add(s: Series, p: Reading, age = 0, now = performance.now()) {
    requireValid(validInt(p.us), "Invalid timestamp");
    if (!this.live)
      requireValid(
        this.samples < 65536,
        "Recording exceeds 65,536 observations",
      );
    this.samples++;
    this.first = Math.min(this.first, p.us);
    this.last = Math.max(this.last, p.us);
    const prior = s.latest;
    if (prior && discontinuous(prior, p, s.stale)) p.gap = true;
    if (
      s.provider !== "Astral Forge UI" &&
      ((prior?.quality !== p.quality && (!good(p.quality) || prior)) ||
        s.kind === "Event")
    ) {
      this.note({
        us: p.us,
        key: s.key,
        title: s.kind === "Event" ? s.name : p.quality,
        detail: s.kind === "Event" ? p.exact : s.name + " · " + s.source,
      });
    }
    s.latest = p;
    s.received = now;
    s.age = age;
    this.revision++;
    if (this.live && !this.watched.has(s.key)) return;
    const period = this.periods.get(sourceOf(s)) ?? 0;
    const last = s.points.at(-1);
    if (
      this.live &&
      period &&
      last &&
      !p.gap &&
      good(p.quality) &&
      good(last.quality) &&
      p.us - last.us < period * SECOND
    )
      return;
    if (this.live && s.points.length >= 601) s.points.shift();
    if (
      this.live &&
      last &&
      prior &&
      last !== prior &&
      !p.gap &&
      good(prior.quality) &&
      good(last.quality)
    )
      p.sampledFrom = last.seq;
    s.points.push(p);
  }
  watch(keys: string[]) {
    const next = new Set(keys.slice(0, MAX_LANES + 1));
    if (this.live)
      for (const key of this.watched)
        if (!next.has(key)) {
          const s = this.channels.get(key);
          if (s) s.points = [];
        }
    if (this.live)
      for (const key of next) {
        const s = this.channels.get(key);
        if (s?.latest && !s.points.length) s.points.push(s.latest);
      }
    this.watched = next;
  }
  ingest(snap: Snapshot, now = performance.now()) {
    const b = snap.latest;
    this.snapshot = snap;
    this.stamp = now;
    if (
      !b ||
      b.version !== 1 ||
      ![b.utc, b.mono, b.interval, b.run, b.seq, b.boot, snap.age].every(
        validInt,
      ) ||
      !validInt(b.utc * 1000) ||
      !validInt(b.mono * 1000)
    ) {
      this.status = b ? "Invalid" : snap.paused ? "Paused" : "Waiting";
      this.revision++;
      return;
    }
    const prev = this.previous;
    this.status = snap.paused ? "Paused" : "Live";
    if (prev && b.run === prev.run && b.seq === prev.seq) {
      if (this.live) return;
      throw new Error("Duplicate sequence");
    }
    requireValid(
      !prev || b.run !== prev.run || b.seq > prev.seq,
      "Out-of-order sequence",
    );
    const ids = Object.keys(b.metrics);
    requireValid(ids.length <= MAX_SERIES, "Catalog limit reached");
    for (const id of ids) {
      const m = b.metrics[id];
      requireValid(
        m &&
          [m.name, m.device, m.unit, m.source, id].every(
            (x) => typeof x === "string" && x.length <= 512 && x.trim(),
          ),
        "Invalid metric",
      );
    }
    if (prev && (b.gap || b.run !== prev.run || b.seq !== prev.seq + 1))
      this.note({
        us: b.utc * 1000,
        title: "Collection gap",
        detail: "Sentinel · sequence " + b.seq,
      });
    const seen = new Set<string>();
    // Leave room for the new discovery set even after heavy device churn.
    if (this.live && this.channels.size + ids.length > this.capacity) {
      const missing = ids.filter(
        (id) => !this.channels.has(nativeKey(id)),
      ).length;
      if (this.channels.size + missing > this.capacity) {
        for (const [key, s] of this.channels) {
          if (s.provider !== "Phase 1" || Object.hasOwn(b.metrics, s.id))
            continue;
          this.gone(s, b.utc * 1000);
          this.channels.delete(key);
          this.nativeIds.delete(key);
          if (this.channels.size + missing <= this.capacity) break;
        }
      }
    }
    for (const id of ids) {
      const m = b.metrics[id],
        key = nativeKey(id);
      seen.add(key);
      let s = this.channels.get(key);
      if (
        !s ||
        s.state === "Gone" ||
        s.device !== m.device ||
        s.unit !== m.unit ||
        s.source !== m.source ||
        s.name !== m.name
      ) {
        if (s)
          this.note({
            us: b.utc * 1000,
            title: "Sensor rediscovered",
            detail: m.name,
            key,
          });
        s = this.describe(nativeChannel(id, m, b));
      }
      const state = ["Unsupported", "Denied"].includes(m.quality)
        ? m.quality
        : "Available";
      if (s.state !== state) {
        s.state = state;
        this.catalog++;
      }
      if (good(m.quality)) {
        const origin =
          m.quality === "Measured"
            ? m.source.includes("NVML")
              ? "Driver report"
              : "Unspecified"
            : m.quality;
        if (s.origin !== origin) {
          s.origin = origin;
          s.search = searchText(s);
          this.catalog++;
        }
      }
      const r = nativeReading(
        { utc: b.utc, run: b.run, seq: b.seq, gap: b.gap, metric: m },
        s,
        b,
      );
      this.add(s, r, snap.age * 1000, now);
    }
    for (const key of this.nativeIds)
      if (!seen.has(key)) this.gone(this.channels.get(key)!, b.utc * 1000);
    this.nativeIds = seen;
    this.previous = b;
  }
}
export const pretty = (n: number) => Number(n.toPrecision(6)).toString();
export const time = (us: number) => new Date(us / 1000).toLocaleTimeString();
export function summary(points: Reading[]) {
  let low = Infinity,
    high = -Infinity,
    count = 0,
    mean = 0;
  for (const p of points)
    if (p.number != null) {
      low = Math.min(low, p.number);
      high = Math.max(high, p.number);
      count++;
      mean = mean * ((count - 1) / count) + p.number / count;
    }
  return count ? { low, high, count, mean } : undefined;
}
export function windowRows(total: number, scroll: number, height: number) {
  const start = Math.max(0, Math.floor(scroll / 64) - 4);
  return [start, Math.min(total, start + Math.ceil(height / 64) + 9)];
}
