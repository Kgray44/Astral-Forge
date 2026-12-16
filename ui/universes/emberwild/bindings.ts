import type { Batch, Metric } from "../../contract.ts";
import { current, type Series } from "../../explorer/model.ts";
import type { Session } from "../../explorer/session.ts";
import type { GraphicsView } from "../../graphics.ts";
import type { Binding, Family, Relic } from "./types.ts";

type Feed = Pick<Session, "book" | "live" | "stream">;
type Epoch = Pick<Batch, "gap" | "run" | "seq">;
type Projection = Binding & { epoch?: Epoch };
type Detail = Relic["details"][number] & { observed: number | null };
type Level = number | null;
const order = new Intl.Collator("en", { numeric: true });
const clamp = (n: number) => Math.max(0, Math.min(1, n));
const available = new Set(["Measured", "Derived", "Estimated"]);
const max = (a: Level, b: Level) =>
  a == null ? b : b == null ? a : Math.max(a, b);
const scales = {
  percent: (n: number) => clamp(n / 100),
  temperature: (n: number) => clamp((n - 25) / 70),
  disk: (n: number) => clamp(Math.log1p(n) / Math.log1p(1024)),
  network: (n: number) => clamp(Math.log1p(n) / Math.log1p(128)),
  fan: (n: number) => clamp(n / 6000),
  watts: (n: number) => clamp(n / 150),
  npuMeter: (n: number) => clamp(n / 20),
};

// The selector follows each publication. A 3D instrument may still be
// showing the prior sample while its next frame waits on the GPU.
export function instrumentCaption(r: Relic, onStone: boolean) {
  const { device } = r.metric;
  const suffix = device.toLowerCase() === r.label.toLowerCase() ? "" : " · " + device;
  const value = onStone ? "" : " · " + r.reading;
  return r.label + value + " · " + r.quality + suffix;
}

export function hasHistory(id: string) {
  return !id.startsWith("pack:");
}

// Coverage is an attribute of this sample, not a new DXCore engine.
export function identity(metric: Metric) {
  const { device, name, unit, source } = metric;
  return JSON.stringify([
    device,
    source === "Windows DXCore"
      ? name.replace(/ · partial coverage$/, "")
      : name,
    unit,
    source,
  ]);
}

function format({ value, unit }: Metric) {
  if (value == null) return "—";
  const digits =
    unit === "MiB/s"
      ? 2
      : unit === "W"
        ? 3
        : ["%", "°C"].includes(unit)
          ? 1
          : 0;
  const rounded = value.toFixed(digits);
  // The inspector retains the exact number. Never turn small traffic into zero.
  return (
    (value !== 0 && Number(rounded) === 0 ? value.toExponential(1) : rounded) +
    " " +
    unit
  );
}

function validReading(m: Metric, observed: number | null, signed: boolean) {
  const v = m.value;
  return (
    v != null &&
    Number.isFinite(v) &&
    (signed || v >= 0 || m.unit === "°C") &&
    (m.unit !== "%" || v <= 100) &&
    Number.isFinite(observed) &&
    !m.source.includes("(inactive)")
  );
}

// The rolling trace stores only numbers and gaps. Reject an ineligible
// sample at insertion so a future recovery cannot make it look current.
export function traceReading(m: Metric | undefined, observed: number | null) {
  return m && available.has(m.quality) && validReading(m, observed, false)
    ? m.value
    : null;
}

// A source can report availability independently of the enclosing batch.
function detail(
  key: string,
  m: Metric,
  live: boolean,
  observed: number | null,
  signed = false,
): Detail {
  const quality = !live
    ? "Stale"
    : available.has(m.quality) && !validReading(m, observed, signed)
      ? "Missing"
      : m.quality;
  const metric = available.has(quality) ? m : { ...m, quality, value: null };
  return { key, metric, reading: format(metric), observed };
}

function trusted(d: Detail | undefined, unit: string) {
  const m = d?.metric;
  return m &&
    m.unit === unit &&
    (m.quality === "Measured" || m.quality === "Derived")
    ? m.value
    : null;
}

// Only signed rates from the optional platform provider encode pack direction.
// Never estimate it from two percentages or from the Windows AC indicator.
function packs(feed: Feed, now: number) {
  const { live, book, stream } = feed;
  const provider = "hardware.platform";
  const result: Relic[] = [];
  if (
    book !== live ||
    !live.live ||
    live.status !== "Live" ||
    live.snapshot?.paused ||
    !["Engineering", "Forensic", "Custom"].includes(
      live.snapshot?.observation?.profile ?? "",
    ) ||
    !stream.run ||
    !stream.providers.some(
      (p) =>
        p.provider === provider &&
        p.status === "Active" &&
        p.health?.state === "Available",
    )
  )
    return result;
  const devices = new Map<string, Map<string, Detail>>();
  const units: Record<string, string[]> = {
    Rate: ["mW", "relative/h"],
    PowerState: ["bitmask"],
    Capacity: ["mWh", "relative"],
    DesignedCapacity: ["mWh", "relative"],
    FullChargedCapacity: ["mWh", "relative"],
    CycleCount: ["cycles"],
    Voltage: ["mV"],
    BatteryTemperature: ["0.1 K"],
  };
  for (const s of live.channels.values()) {
    if (
      s.provider !== provider ||
      s.source !== provider ||
      s.domain !== "Battery" ||
      s.family !== "battery.windows" ||
      s.kind !== "Gauge" ||
      !s.canonical ||
      s.verification !== "Observed" ||
      s.origin !== "DriverReport" ||
      !Object.hasOwn(units, s.name) ||
      !units[s.name].includes(s.unit) ||
      s.id !== s.device + ":" + s.name ||
      s.latest?.run !== stream.run ||
      !Number.isSafeInteger(s.latest.us) ||
      s.latest.us <= 0
    )
      continue;
    const { age, quality } = current(s, true, now, live.status);
    const valid = quality === "Good" && age != null && age >= 0 && age < 90e6;
    const metric: Metric = {
      name: s.name,
      device: s.device,
      unit: s.unit,
      source: s.provider + " · " + s.origin,
      value: valid ? s.latest.number : null,
      quality: valid
        ? "Measured"
        : quality === "Denied" ||
            quality === "Unsupported" ||
            quality === "Reset"
          ? quality
          : quality === "Stale" || (age != null && age >= 90e6)
            ? "Stale"
            : "Missing",
    };
    const fields = devices.get(s.canonical) ?? new Map<string, Detail>();
    fields.set(
      s.name,
      detail(
        "pack:" + s.id,
        metric,
        true,
        s.latest.us / 1000,
        s.name === "Rate",
      ),
    );
    devices.set(s.canonical, fields);
  }
  for (const fields of devices.values()) {
    const d = fields.get("Rate") ?? fields.get("PowerState");
    if (!d) continue;
    const mask = trusted(fields.get("PowerState"), "bitmask");
    const rate = d.metric.name === "Rate" ? d.metric.value : null;
    const label = "Pack " + (result.length + 1);
    const level =
      rate == null
        ? null
        : d.metric.unit === "mW"
          ? clamp(Math.abs(rate) / 100000)
          : Number(rate !== 0);
    result.push({
      id: d.key,
      family: "battery",
      label: label + (d.metric.name === "Rate" ? " rate" : " flags"),
      metric: d.metric,
      observed: d.observed,
      reading: d.reading,
      quality: d.metric.quality,
      details: [...fields.values()].filter((x) => x !== d),
      level,
      incoming: rate == null ? null : rate > 0 ? level : 0,
      outgoing: rate == null ? null : rate < 0 ? level : 0,
      // Windows BATTERY_CRITICAL, independently reported by this battery.
      warning:
        mask != null &&
        Number.isSafeInteger(mask) &&
        mask < 0xffffffff &&
        (mask & 8) !== 0
          ? label + " · Windows reports critical battery"
          : undefined,
    });
  }
  return result;
}

function sampleTime(s: Series | undefined) {
  const us = s?.latest?.us;
  return us != null && Number.isSafeInteger(us) && us > 0 ? us / 1000 : null;
}

// Called at publication time, never from the frame loop. The shell owns the
// observation cursor, expiry timers and the validated GraphicsView.
export function bind(
  metrics: Record<string, Metric>,
  state: string,
  utc: number | null,
  graphics?: GraphicsView,
  feed?: Feed,
  batch?: Epoch | null,
): Binding {
  const live = state === "Live" && utc != null && Number.isFinite(utc);
  const fields = new Map<string, Detail>();
  const groups = new Map<string, Detail[]>();
  function add(key: string, m: Metric, observed: number | null) {
    const d = detail(key, m, live, observed);
    fields.set(key, d);
    const rows = groups.get(m.device) ?? [];
    rows.push(d);
    groups.set(m.device, rows);
  }
  for (const [key, m] of Object.entries(metrics)) {
    const lane = graphics?.archive[key];
    // Independent clocks. A current Core sample never renews a Graphics reading.
    const observed = lane
      ? key === "temp" &&
        graphics?.power?.temperature &&
        m.device === graphics.power.device
        ? graphics.power.temperature.observed / 1000
        : sampleTime(lane.series)
      : utc;
    add(key, m, observed);
  }
  if (graphics?.power && graphics.archive.gpuWatts && !fields.has("gpuWatts"))
    add(
      "gpuWatts",
      graphics.archive.gpuWatts.metric,
      graphics.power.observed / 1000,
    );
  for (const rows of groups.values())
    rows.sort((a, b) => order.compare(a.key, b.key));
  const relics: Relic[] = [];
  const covered = new Set<string>();
  function stone(
    id: string,
    family: Family,
    label: string,
    unit?: string,
    scale?: (v: number) => number,
  ) {
    const d = fields.get(id);
    if (!d) return;
    const m = d.metric;
    const v = unit ? trusted(d, unit) : null;
    const rows = groups.get(m.device)!;
    const relic: Relic = {
      id,
      family,
      label,
      reading: d.reading,
      metric: m,
      observed: d.observed,
      quality: state === "Live" ? m.quality : state,
      details: rows.filter((x) => x !== d),
      level: v != null && scale ? scale(v) : null,
      incoming: null,
      outgoing: null,
    };
    covered.add(m.device);
    relics.push(relic);
    return relic;
  }
  function flow(
    input: string,
    output: string,
    family: "storage" | "network",
    label: string,
  ) {
    const a = fields.get(input),
      b = fields.get(output);
    const scale = family === "storage" ? scales.disk : scales.network;
    const first = stone(input, family, label, "MiB/s", scale);
    if (first) first.incoming = first.level;
    if (b) {
      const out = trusted(b, "MiB/s");
      if (
        first &&
        a &&
        a.metric.device === b.metric.device &&
        a.metric.source === b.metric.source
      ) {
        first.outgoing = out == null ? null : scale(out);
        first.level = max(first.incoming, first.outgoing);
      } else {
        const separate = stone(
          output,
          family,
          label.replace(/read$/, "write").replace(/RX$/, "TX"),
          "MiB/s",
          scale,
        );
        if (separate) separate.outgoing = separate.level;
      }
    }
    return first?.level ?? null;
  }
  const cpu = stone("busy", "cpu", "CPU", "%", scales.percent)?.level ?? null;
  const discrete = stone("gpu", "gpu", "GPU", "%", scales.percent);
  stone("memory", "memory", "Memory", "%", scales.percent);
  const disk = flow("read", "write", "storage", "Disk read");
  const network = flow("rx", "tx", "network", "Network RX");
  const integrated = stone("igpu", "igpu", "iGPU", "%", scales.percent);
  const gpu = max(discrete?.level ?? null, integrated?.level ?? null);
  stone("charge", "battery", "Battery", "%", scales.percent);
  function temperature(id: string, label: string) {
    const sensor = fields.get(id);
    if (sensor?.metric.device.startsWith("zone.")) {
      stone(id, "other", "Unmapped zone");
      return;
    }
    return stone(id, "thermal", label, "°C", scales.temperature);
  }
  const temp = temperature("temp", "GPU temp");
  const igpuTemp = temperature("integrated.temp", "iGPU temp");
  const thermal = max(temp?.level ?? null, igpuTemp?.level ?? null);
  const npu = trusted(fields.get("npu"), "%");
  if (npu != null || !fields.has("npuW"))
    stone("npu", "npu", "NPU", "%", scales.percent);
  stone("npuW", "npu", "NPU meter", "W", scales.npuMeter);
  stone("gpuWatts", "power", "NVIDIA power", "W", scales.watts);
  stone("cpuW", "power", "CPU meter", "W", scales.watts);
  const fan = stone("fan", "cooling", "Fan", "RPM", scales.fan);
  if (fan && fan.metric.quality !== "Measured") fan.level = null;
  if (live && feed) relics.push(...packs(feed, performance.now()));
  const devices = new Set<string>();
  for (const key of fields.keys()) {
    const match = /^(disk\.\d+|network\.[^.]+)\.(read|write|rx|tx)$/.exec(key);
    if (match) devices.add(match[1]);
  }
  for (const device of [...devices].sort(order.compare)) {
    const [kind, n] = device.split(".");
    if (kind === "disk")
      flow(
        device + ".read",
        device + ".write",
        "storage",
        "Disk " + n + " read",
      );
    else flow(device + ".rx", device + ".tx", "network", "Link " + n + " RX");
  }

  // The historical native bridge can expose its own device threshold. Never
  // match one to a different PCI, LUID, source or provider observation.
  const limit = fields.get("ceiling");
  const threshold = trusted(limit, "°C");
  if (
    temp &&
    temp.level != null &&
    threshold != null &&
    threshold > 0 &&
    temp.metric.source === "NVIDIA NVML" &&
    limit &&
    temp.metric.device === limit.metric.device &&
    temp.metric.source === limit.metric.source &&
    !graphics?.archive.temp &&
    temp.metric.value! >= threshold
  )
    temp.warning =
      "GPU temperature reached the NVML threshold of " + threshold + " °C";
  const zone = stone("zone", "other", "Unmapped zone");
  const flags = fields.get("throttle");
  const mask = trusted(flags, "mask");
  if (
    flags &&
    flags.metric.source === "Windows PDH" &&
    flags.metric.device.startsWith("zone.") &&
    mask != null &&
    Number.isSafeInteger(mask) &&
    mask > 0 &&
    mask < 0xffffffff
  ) {
    const affected =
      zone && zone.metric.device === flags.metric.device
        ? zone
        : stone("throttle", "other", "Zone flags");
    if (affected)
      affected.warning = "Unmapped Windows zone · throttle flags " + mask;
  }
  // Unassigned power meters and ACPI zones remain readable but confer no
  // device-specific thermal authority or power attribution.
  for (const [device, rows] of groups) {
    if (covered.has(device)) continue;
    const d = rows[0];
    stone(
      d.key,
      "other",
      d.key === "systemW"
        ? "System meter"
        : d.key === "igpuW"
          ? "GPU meter"
          : d.metric.name,
    );
  }

  // One vote per class, never double-count aggregate and per-device counters.
  let numerator = 0,
    denominator = 0;
  for (const [value, weight] of [
    [cpu, 40],
    [gpu, 34],
    [disk, 10],
    [network, 6],
    [npu == null ? null : scales.percent(npu), 10],
  ] as const) {
    if (value == null) continue;
    numerator += value * weight;
    denominator += weight;
  }
  const epoch = batch
    ? { run: batch.run, seq: batch.seq, gap: batch.gap }
    : undefined;
  const result: Projection = {
    relics,
    cpu,
    gpu,
    thermal,
    wind: fan?.level ?? null,
    activity: denominator ? numerator / denominator : null,
    warnings: relics.flatMap((r) => (r.warning ? [r.warning] : [])),
    epoch,
  };
  return result;
}

// Only the bounded artistic channels interpolate. All labels, provenance,
// warnings, selected device and engineering values always come from target.
export function smooth(
  previous: Projection | undefined,
  target: Projection,
  dt: number,
): Binding {
  if (
    !previous ||
    previous === target ||
    !Number.isFinite(dt) ||
    dt < 0 ||
    dt > 1
  )
    return target;
  const a = previous.epoch,
    b = target.epoch;
  if (
    a &&
    b &&
    (a.run !== b.run ||
      b.seq < a.seq ||
      b.seq > a.seq + 1 ||
      (a.seq !== b.seq && b.gap))
  )
    return target;
  const rise = -Math.expm1(-dt / 0.36),
    fall = -Math.expm1(-dt / 1.25);
  function ease(old: Level, next: Level, directional = false) {
    if (old == null || next == null || (directional && next === 0)) return next;
    const delta = next - old;
    // Hold tiny fluctuations away from endpoints. Flow must reach zero
    // immediately and tiny transfers still need to be visible.
    if (
      !directional &&
      old > 0 &&
      next > 0 &&
      next < 1 &&
      Math.abs(delta) < 0.006
    )
      return old;
    return Math.abs(delta) < 0.0001
      ? next
      : old + delta * (delta > 0 ? rise : fall);
  }
  const prior = new Map(previous.relics.map((r) => [r.id, r]));
  return {
    ...target,
    activity: ease(previous.activity, target.activity),
    cpu: ease(previous.cpu, target.cpu),
    gpu: ease(previous.gpu, target.gpu),
    thermal: ease(previous.thermal, target.thermal),
    wind: ease(previous.wind, target.wind),
    relics: target.relics.map((r) => {
      const p = prior.get(r.id);
      if (
        !p ||
        p.metric.device !== r.metric.device ||
        p.metric.source !== r.metric.source ||
        p.metric.unit !== r.metric.unit ||
        p.metric.name !== r.metric.name
      )
        return r;
      return {
        ...r,
        level: ease(p.level, r.level),
        incoming: ease(p.incoming, r.incoming, true),
        outgoing: ease(p.outgoing, r.outgoing, true),
      };
    }),
  };
}
