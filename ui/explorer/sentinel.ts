// Read-only projection of astral-sentinel::v1 (d1cc021). Never dispatch native commands.
import {
  Book,
  MAX_SERIES,
  keyOf,
  requireValid as check,
  validInt,
  finite,
  type Series,
  type Reading,
  type ProviderInfo,
} from "./model.ts";
type Device = {
  local_id: string;
  kind: string;
  label: string;
  state: string;
  anchor:
    | { Persistent: string }
    | { Boot: { boot: string; key: string } }
    | { Task: { boot: string; id: number; creation_ticks: string } };
};
type Descriptor = {
  id: string;
  original_id: string;
  device: string;
  taxonomy: string;
  semantics: string;
  name: string;
  description: string;
  kind: string | { Cumulative: { bits: number; wraps: boolean } };
  unit: string;
  original_unit: string;
  source: string;
  class: string;
  state: string;
  cadence: {
    min_us: number;
    default_us: number;
    max_us: number;
    stale_us: number;
  };
  verification: string;
};
type Identity = {
  provider: string;
  provider_version: string;
  generation: number;
};
export type Catalog = Identity &
  Pick<ProviderInfo, "modes" | "dependencies" | "privileges" | "conflicts"> & {
    devices: Device[];
    metrics: Descriptor[];
  };
type Stamp = { boot: string; run: string; mono_us: number; utc_us: number };
type Sample = {
  id: string;
  quality: string;
  age_us: number;
  interval_us: number;
  uncertainty: number | null;
  value: null | Record<string, unknown>;
};
export type Batch = Identity & {
  sequence: number;
  stamp: Stamp;
  gap: boolean;
  samples: Sample[];
};
const capabilities = [
  "Available",
  "Unsupported",
  "Unavailable",
  "Denied",
  "Failed",
  "Gone",
];
const encoder = new TextEncoder();
const text = (v: unknown): v is string =>
  typeof v === "string" &&
  v.trim().length > 0 &&
  v.length <= 512 &&
  !/[\u0000-\u001f\u007f-\u009f]/.test(v) &&
  (v.length <= 170 || encoder.encode(v).length <= 512);
const object = (v: unknown) =>
  v != null && typeof v === "object" && !Array.isArray(v);
const count = (v: unknown, bits = 64): v is string =>
  typeof v === "string" &&
  /^(0|[1-9][0-9]{0,19})$/.test(v) &&
  BigInt(v) < 1n << BigInt(bits);
const validMap = (m: Record<string, unknown>, valid: (x: any) => boolean) =>
  object(m) && Object.entries(m).every(([k, v]) => text(k) && valid(v));
const state = (v: string) => capabilities.includes(v);
export function anchor(d: Device) {
  check(
    text(d.local_id) &&
      text(d.label) &&
      state(d.state) &&
      [
        "System",
        "CpuPackage",
        "Core",
        "LogicalProcessor",
        "Gpu",
        "Npu",
        "Memory",
        "Storage",
        "Volume",
        "Network",
        "Display",
        "Battery",
        "Cooling",
        "Sensor",
        "Process",
        "Thread",
      ].includes(d.kind),
  );
  const a = d.anchor,
    task = d.kind === "Process" || d.kind === "Thread";
  check(object(a) && Object.keys(a).length === 1);
  if ("Persistent" in a) {
    check(!task && text(a.Persistent));
    return [d.kind, "Persistent", a.Persistent];
  }
  if ("Boot" in a) {
    check(!task && text(a.Boot.boot) && text(a.Boot.key));
    return [d.kind, "Boot", a.Boot.boot, a.Boot.key];
  }
  check(
    task &&
      text(a.Task.boot) &&
      validInt(a.Task.id) &&
      a.Task.id <= 4294967295 &&
      count(a.Task.creation_ticks) &&
      a.Task.creation_ticks !== "0",
  );
  return [d.kind, "Task", a.Task.boot, a.Task.id, a.Task.creation_ticks];
}
function decode(s: Series, p: Sample, stamp: Stamp) {
  const { descriptor: d, device } = s.raw as {
    descriptor: Descriptor;
    device: Device;
  };
  const a = device.anchor;
  if (!("Persistent" in a))
    check(
      ("Boot" in a ? a.Boot : a.Task).boot === stamp.boot,
      "Boot identity mismatch",
    );
  const v = p.value,
    q = p.quality;
  if (q !== "Good" && q !== "Wrapped") {
    check(
      [
        ...capabilities.slice(1),
        "Stale",
        "Reset",
        "Invalid",
        "Missing",
      ].includes(q) &&
        v === null &&
        p.uncertainty === null,
    );
    return { number: null, exact: "—" };
  }
  check(
    s.state === "Available" && v && object(v) && Object.keys(v).length === 1,
  );
  check(
    q !== "Wrapped" || (typeof d.kind !== "string" && d.kind.Cumulative.wraps),
  );
  check(
    p.uncertainty === null || (finite(p.uncertainty) && p.uncertainty >= 0),
  );
  switch (s.kind) {
    case "Gauge":
      check(finite(v.Gauge));
      return { number: v.Gauge, exact: String(v.Gauge) };
    case "Cumulative":
    case "Delta": {
      check(s.kind !== "Delta" || p.interval_us > 0);
      check(
        count(
          v.Count,
          typeof d.kind === "string" ? 64 : d.kind.Cumulative.bits,
        ),
      );
      const n = Number(v.Count);
      return { number: Number.isSafeInteger(n) ? n : null, exact: v.Count };
    }
    case "Boolean":
      check(typeof v.Boolean === "boolean");
      return { number: Number(v.Boolean), exact: String(v.Boolean) };
    case "Enumeration":
      check(text(v.Enumeration));
      return { number: null, exact: v.Enumeration };
    case "Event": {
      const e = v.Event as Record<string, string>;
      check(
        validMap(e, text) &&
          Object.keys(e).length > 0 &&
          Object.keys(e).length <= 64,
      );
      return { number: null, exact: JSON.stringify(e) };
    }
    default: {
      const { bounds, counts } = v.Histogram as {
        bounds: number[];
        counts: string[];
      };
      check(
        Array.isArray(bounds) &&
          bounds.length < 1024 &&
          Array.isArray(counts) &&
          counts.length === bounds.length + 1 &&
          counts.every((n) => count(n)) &&
          bounds.every((n, i) => finite(n) && (!i || bounds[i - 1] < n)),
      );
      return { number: null, exact: counts.length + " buckets" };
    }
  }
}

export function catalogEntries(c: Catalog, previous = 0) {
  const {
    provider,
    provider_version: version,
    generation,
    devices,
    metrics,
    privileges,
    dependencies,
    conflicts,
    modes,
  } = c;
  check(
    text(provider) &&
      text(version) &&
      validInt(generation) &&
      generation > previous,
    "Incompatible catalog generation",
  );
  check(
    Array.isArray(modes) &&
      modes.length > 0 &&
      modes.length <= 4 &&
      new Set(modes).size === modes.length &&
      modes.every((x) => ["Event", "Poll", "Stream", "OnDemand"].includes(x)),
  );
  check(
    validMap(privileges, state) &&
      validMap(dependencies, state) &&
      Array.isArray(conflicts) &&
      conflicts.every(text),
  );
  check(
    Array.isArray(devices) &&
      Array.isArray(metrics) &&
      devices.length <= MAX_SERIES &&
      metrics.length <= MAX_SERIES,
  );
  const anchors = new Set<string>(),
    lookup = new Map<string, Device>(),
    ids = new Set<string>();
  for (const d of devices) {
    const token = JSON.stringify(anchor(d));
    check(!anchors.has(token) && !lookup.has(d.local_id));
    lookup.set(d.local_id, d);
    anchors.add(token);
  }
  const entries = metrics.map((m) => {
    const device = lookup.get(m.device),
      { min_us, default_us, max_us, stale_us } = m.cadence;
    check(
      device &&
        !ids.has(m.id) &&
        [
          m.id,
          m.name,
          m.original_id,
          m.source,
          m.description,
          m.taxonomy,
          m.semantics,
          m.unit,
          m.original_unit,
        ].every(text),
    );
    ids.add(m.id);
    check(
      [min_us, default_us, max_us, stale_us].every(validInt) &&
        stale_us > 0 &&
        min_us > 0 &&
        min_us <= default_us &&
        default_us <= max_us,
    );
    check(
      state(m.state) &&
        [
          "Unverified",
          "Synthetic",
          "Recorded",
          "Observed",
          "HardwareVerified",
        ].includes(m.verification) &&
        [
          "Physical",
          "OperatingSystem",
          "DriverReport",
          "FirmwareEstimate",
          "Derived",
          "Modeled",
          "Synthetic",
          "Unspecified",
        ].includes(m.class),
    );
    if (typeof m.kind === "string")
      check(
        [
          "Gauge",
          "Delta",
          "Histogram",
          "Boolean",
          "Enumeration",
          "Event",
        ].includes(m.kind),
      );
    else {
      const { bits, wraps } = m.kind.Cumulative;
      check(
        Object.keys(m.kind).length === 1 &&
          validInt(bits) &&
          bits >= 1 &&
          bits <= 64 &&
          typeof wraps === "boolean",
      );
    }
    return {
      key: keyOf(provider, m.id),
      id: m.id,
      provider,
      source: m.source,
      name: m.name,
      unit: m.unit,
      device: device.local_id,
      canonical:JSON.stringify(anchor(device)),
      label: device.label,
      domain: device.kind,
      family: m.taxonomy,
      kind: typeof m.kind === "string" ? m.kind : "Cumulative",
      state: device.state === "Available" ? m.state : device.state,
      origin: m.class,
      verification: m.verification,
      stale: stale_us,
      raw: {
        provider,
        provider_version: version,
        generation,
        device,
        descriptor: m,
      },
    };
  });
  return entries;
}

export class Sentinel {
  book: Book;
  last = new Map<string, Batch>();
  active = "";
  cursor = 0;
  interrupted = new Set<string>();
  constructor(book: Book) {
    this.book = book;
  }
  catalog(c: Catalog) {
    const {
      provider,
      provider_version: version,
      generation,
      modes,
      dependencies,
      privileges,
      conflicts,
    } = c;
    const old = this.book.providers.get(provider);
    const entries = catalogEntries(c, old?.generation);
    // Only a complete, newer catalog retires IDs. Preflight the resulting
    // live set before touching the prior generation, its pins or its cursor.
    const { channels, live, capacity } = this.book;
    const keys = new Set(entries.map((e) => e.key));
    const retiring: Series[] = [];
    let reserved = 0;
    if (old || (live && capacity > MAX_SERIES)) {
      for (const s of channels.values()) {
        if (live && s.provider === "Astral Forge UI") reserved++;
        if (!old || s.provider !== provider || keys.has(s.key)) continue;
        // The legacy bridge and a v1 provider literally named "Phase 1"
        // share a display name, but their dashboard keys are distinct.
        if (provider === "Phase 1" && s.key !== keyOf(provider, s.id)) continue;
        retiring.push(s);
      }
    }
    let size = channels.size - (live ? retiring.length : 0);
    for (const key of keys) if (!channels.has(key)) size++;
    check(
      size <= Math.min(capacity, MAX_SERIES + reserved),
      "Catalog limit reached",
    );
    this.active = provider;
    this.book.providers.set(provider, {
      version,
      generation,
      modes,
      dependencies,
      privileges,
      conflicts,
    });
    if (old) {
      for (const s of retiring) this.book.gone(s, this.book.last, true);
      this.book.note({
        us: this.book.last,
        title: "Catalog changed",
        detail: provider + " · generation " + generation,
      });
      this.last.delete(provider);
    }
    for (const entry of entries) this.book.describe(entry);
  }
  batch(b: Batch) {
    const { provider, sequence, stamp, samples } = b,
      c = this.book.providers.get(provider),
      prev = this.last.get(provider);
    check(
      c && c.version === b.provider_version && c.generation === b.generation,
      "Catalog required for this batch",
    );
    check(
      text(stamp.boot) &&
        text(stamp.run) &&
        validInt(stamp.utc_us) &&
        validInt(stamp.mono_us) &&
        validInt(sequence) &&
        sequence > 0 &&
        typeof b.gap === "boolean" &&
        Array.isArray(samples) &&
        samples.length > 0 &&
        samples.length <= MAX_SERIES,
    );
    const restart =
      prev && (prev.stamp.boot !== stamp.boot || prev.stamp.run !== stamp.run);
    check(
      !prev ||
        restart ||
        (prev.sequence < sequence && prev.stamp.mono_us <= stamp.mono_us),
      "Out-of-order batch",
    );
    const gap = !!(
      b.gap ||
      this.interrupted.has(provider) ||
      restart ||
      (prev &&
        (sequence !== prev.sequence + 1 ||
          Math.abs(
            stamp.utc_us -
              prev.stamp.utc_us -
              (stamp.mono_us - prev.stamp.mono_us),
          ) > 500_000))
    );
    const ids = new Set<string>();
    const readings = samples.map((p) => {
      const s = this.book.channels.get(keyOf(provider, p.id));
      check(
        s && !ids.has(p.id) && (s.raw as Identity).generation === b.generation,
      );
      ids.add(p.id);
      check(
        validInt(p.interval_us) &&
          validInt(p.age_us) &&
          p.age_us <= Math.min(stamp.utc_us, stamp.mono_us),
      );
      const reading: Reading = {
        us: stamp.utc_us - p.age_us,
        mono: stamp.mono_us - p.age_us,
        seq: sequence,
        run: stamp.run,
        quality: p.quality,
        gap,
        ...decode(s, p, stamp),
        raw: { sample: p, stamp, sequence, gap: b.gap },
      };
      if (p.age_us >= s.stale && p.value !== null) {
        reading.quality = "Stale";
        reading.number = null;
        reading.exact = "—";
      }
      return { s, reading, age: p.age_us };
    });
    this.active = provider;
    this.interrupted.delete(provider);
    this.last.set(provider, b);
    if (gap)
      this.book.note({
        us: stamp.utc_us,
        title: "Batch gap",
        detail: provider + " · " + sequence,
      });
    for (const { s, reading, age } of readings) this.book.add(s, reading, age);
  }
  // Telemetry::discover and ::subscribe are Envelope<Catalog> and Envelope<Page>.
  // Keep their host cursor separate from per-provider sequences.
  consume(frame: { version: number; body: unknown }) {
    check(
      frame.version === 1 && object(frame.body),
      "Expected Sentinel v1 envelope",
    );
    const body = frame.body as Record<string, unknown>;
    if ("metrics" in body) return this.catalog(frame.body as Catalog);
    if (!("cursor" in body)) return this.reply(frame);
    const { cursor, lost, batches } = body;
    check(
      validInt(cursor) &&
        validInt(lost) &&
        Array.isArray(batches) &&
        batches.length <= 256 &&
        cursor >= this.cursor &&
        cursor - this.cursor >= lost + batches.length,
      "Invalid subscription cursor",
    );
    if (lost) {
      for (const name of this.book.providers.keys()) this.interrupted.add(name);
      this.book.note({
        us: batches[0]?.stamp?.utc_us ?? this.book.last,
        title: "Subscription gap",
        detail: lost + " lost records before cursor " + cursor,
      });
    }
    for (const batch of batches) this.batch(batch);
    this.cursor = cursor;
  }
  // Explicitly framed Serde Response. Untagged Health belongs to a single provider session.
  // A stopped session must not imply that old observations are still available.
  reply(frame: unknown) {
    const { version, body } = frame as {
      version: number;
      body: {
        Ok?:
          | {
              Catalog?: Catalog;
              Batch?: Batch;
              Health?: ProviderInfo["health"];
            }
          | string;
        Err?: string;
      };
    };
    check(
      version === 1 && object(body) && Object.keys(body).length === 1,
      "Expected Sentinel v1 response",
    );
    const reply = body.Ok;
    if (reply === "Stopped" && this.book.providers.size === 1) {
      for (const s of this.book.channels.values())
        this.book.gone(s, this.book.last, true);
    }
    if (
      typeof reply === "string" &&
      ["Idle", "Stopped", "Ready"].includes(reply)
    )
      return;
    if (reply && typeof reply !== "string") {
      check(Object.keys(reply).length === 1);
      if (reply.Catalog) return this.catalog(reply.Catalog);
      if (reply.Batch) return this.batch(reply.Batch);
    }
    const info = this.book.providers.get(this.active);
    check(
      info && this.book.providers.size === 1,
      "Health requires a single provider session",
    );
    const h =
      typeof reply === "object" && reply?.Health
        ? reply.Health
        : body.Err
          ? { state: "Failed", last_fault: body.Err, diagnostics: {} }
          : undefined;
    check(
      h &&
        state(h.state) &&
        (h.last_fault === null ||
          [
            "Incompatible",
            "Invalid",
            "Unsupported",
            "Unavailable",
            "Dependency",
            "Denied",
            "Conflict",
            "Exhausted",
            "Cancelled",
            "Timeout",
            "Disconnected",
            "Failed",
          ].includes(h.last_fault)) &&
        validMap(h.diagnostics, (n) => validInt(n) && n <= 4294967295),
    );
    info.health = h;
    this.book.note({
      us: this.book.last,
      title: h.state,
      detail: this.active + " · " + (h.last_fault ?? "Health"),
    });
  }
}
