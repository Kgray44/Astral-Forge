import type { Metric } from "./contract.ts";
import { current, keyOf, type Book, type Series } from "./explorer/model.ts";
import type { Stream } from "./explorer/stream.ts";

export const wattsProvider = "graphics.nvml-power";
const temperatureId = "nvmlDeviceGetTemperature[0]";
export type GraphicsLane = {series: Series; divisor:number; metric:Metric};
const wattId = "nvmlDeviceGetPowerUsage";
export type Power = {key:string; watts:number; device:string; age:number; expires:number; driver:string; observed:number; temperature?:{series:Series; value:number; observed:number; age:number}};

// This is one instantaneous driver report. Its electrical scope and sampling
// window are vendor defined. Never infer board watts from D0, load or a TDP.
function readPower(book: Book, stream: Stream, board: Series, now: number): Power | undefined {
  const key = board.device;
  const match = /^pci\.4318\.0\.(\d+)\.(\d+)\.(\d+)$/.exec(key);
  if (!match || !board.canonical) return;
  const [bus, slot, fn] = match.slice(1).map(Number);
  if (bus > 255 || slot > 31 || fn > 7) return;
  const hex = (v: number) => v.toString(16).toUpperCase().padStart(2,"0");
  const address = "00000000:" + hex(bus) + ":" + hex(slot) + "." + fn;
  const from = (id:string) => book.channels.get(keyOf(wattsProvider,key+"/"+id));
  const watt = from(wattId);
  const r = watt?.latest;
  if (!watt || !r || watt.origin !== "DriverReport" || watt.unit !== "mW") return;
  let age = 0;
  function field(name: string, kind: string) {
    const s = from(name);
    if (!s || !r || s.domain !== "Gpu" || s.device !== key ||
        s.canonical !== board.canonical || s.source !== "nvml-power" ||
        s.kind !== kind || s.latest?.run !== stream.run ||
        s.latest.seq !== r.seq || s.latest.mono !== r.mono ||
        s.latest.us !== r.us || (s.raw as { descriptor?: {original_id:string} })?.descriptor?.original_id !== name)
      return;
    const reading = current(s, true, now, book.status);
    if (reading.quality !== "Good" || reading.age == null || !(reading.age >= 0 && reading.age < 15e6)) return;
    age = Math.max(age, reading.age);
    return s.latest;
  }
  const mw = field(wattId,"Gauge")?.number;
  const pci = field("nvmlDeviceGetPciInfo_v3.pciDeviceId","Gauge")?.number;
  const id = field("nvmlDeviceGetPciInfo_v3.busId","Enumeration")?.exact;
  const driver = field("nvmlSystemGetDriverVersion","Enumeration")?.exact;
  const observed = field("power.observed_utc_us","Gauge")?.number;
  if (mw == null || !Number.isSafeInteger(mw) || mw <= 0 || mw >= 0xffffffff ||
      pci == null || !Number.isInteger(pci) || pci < 65536 || pci >= 0xffff0000 ||
      pci % 65536 !== 4318 || id !== address || !driver?.trim() ||
      observed == null || !Number.isSafeInteger(observed) || observed <= 0) return;
  const power: Power = { key: watt.key, watts: mw / 1000, device: key, age, expires: now + (15e6-age)/1000, driver, observed };
  // Older catalogs contain watts alone. Never substitute another board's
  // temperature or let a missing optional sensor invalidate the power report.
  const series = from(temperatureId), clock = from("temperature.observed_utc_us");
  const value = field(temperatureId,"Gauge")?.number;
  const sampled = field("temperature.observed_utc_us","Gauge")?.number;
  if (series?.origin === "DriverReport" && series.unit === "C" &&
      clock?.origin === "OperatingSystem" && clock.unit === "us" &&
      value != null && Number.isInteger(value) && value > 0 && value <= 150 &&
      sampled != null && Number.isSafeInteger(sampled) && sampled >= observed)
    power.temperature = { series, value, observed: sampled, age };
  return power;
}

const engines = "graphics.engines.summary", pnp = "graphics.pnp";
type Board = { label: string; state: string; age: number };
export type GraphicsView = {
  boards: Board[];
  power?: Power;
  powerStatus?: string;
  archive: Record<string, GraphicsLane>;
  gauges: Record<string, Metric>;
  labels: Record<string, string>;
  ages: Record<string, number>;
  devices: Record<string,string>;
  expires: number;
};

// Read the existing live subscription. Never join a PCI device to a boot LUID
// by label or by vendor. The host owns the power gate and counter calculation.
export function graphicsView(book: Book, stream: Stream, now: number): GraphicsView {
  const view: GraphicsView = { boards: [], archive: {}, gauges: {}, labels: {}, ages: {}, devices: {}, expires: Infinity };
  if (!book.live || book.status !== "Live" || !stream.run || book.snapshot?.paused) return view;
  const enabled = (provider: string) => stream.providers.some(p =>
    p.provider === provider && p.status === "Active" && p.health?.state === "Available");
  const graphics = book.snapshot?.observation?.profile === "Graphics";
  const active = graphics && enabled(engines);
  if (graphics) view.powerStatus = stream.providers.find(p => p.provider === wattsProvider)?.status ?? "Waiting for the power provider";
  const targets: Series[] = [];
  if (!enabled(pnp)) {
    if (graphics) view.powerStatus = "Waiting for Windows display state";
    return view;
  }
  function age(s: Series, ttl: number) {
    const r = current(s, true, now, book.status);
    if (s.latest?.run !== stream.run || s.domain !== "Gpu" ||
        r.quality !== "Good" || r.age == null || !(r.age >= 0 && r.age < ttl)) return;
    view.expires = Math.min(view.expires, now + (Math.min(s.stale, ttl) - r.age) / 1000);
    return r.age;
  }
  const usage: Series[] = [];
  let awake = true;
  for (const s of book.channels.values()) {
    if (active && s.provider === engines && s.id === s.device + "/busiest_engine_pct") usage.push(s);
    if (s.domain !== "Gpu" || s.provider !== pnp || s.id !== s.device + "/SPDRP_DEVICE_POWER_DATA.PD_MostRecentPowerState") continue;
    const elapsed = age(s, graphics ? 4e6 : 15e6);
    const state = s.latest?.exact ?? "";
    if (elapsed == null || !/^D[0-3]$/.test(state)) {
      awake = false;
      continue;
    }
    awake &&= state === "D0" && !s.latest?.gap;
    if (s.device.startsWith("pci.4318.")) targets.push(s);
    view.boards.push({label: s.label, state, age: elapsed});
  }
  if (graphics && !awake) view.powerStatus = "Waiting for fresh D0 reports from all GPUs";
  if (graphics && awake && targets.length !== 1) view.powerStatus = "Waiting for one identified NVIDIA GPU";
  if (graphics && awake && targets.length === 1 && enabled(wattsProvider)) {
    view.power = readPower(book, stream, targets[0], now);
    if (!view.power) view.powerStatus = "Waiting for a fresh, identified NVIDIA sample";
    else {
      const p = view.power;
      view.expires = Math.min(view.expires, p.expires);
      view.archive.gpuWatts = {series: book.channels.get(p.key)!, divisor:1000,
        metric:{name:"NVIDIA power", source:"NVIDIA NVML", unit:"W", device:p.device,
          quality:"Derived", value:p.watts}};
      if (p.temperature) {
        const t = p.temperature;
        view.gauges.temp = {name:"NVIDIA GPU temperature", source:"NVIDIA NVML",
          unit:"°C", device:p.device, quality:"Measured", value:t.value};
        view.labels.temp = targets[0].label;
        view.ages.temp = t.age;
        view.expires = Math.min(view.expires, now + (15e6-t.age)/1000);
        view.archive.temp = {series:t.series, divisor:1, metric:view.gauges.temp};
      }
    }
  }
  if (!awake || !view.boards.length || !usage.length) return view;

  const pciOnly = {gauges:{...view.gauges}, labels:{...view.labels}, archive:{...view.archive}, ages:{...view.ages}};
  for (const s of usage) {
    const id = s.device, r = s.latest;
    const field = (suffix: string, kind: string) => {
      const p = book.channels.get(keyOf(engines, id + "/" + suffix));
      if (!p || !r || p.device !== id || p.source !== "dxcore" || p.kind !== kind ||
          p.latest?.gap !== false || p.latest.seq !== r.seq || p.latest.mono !== r.mono ||
          age(p, 3e6) == null) return null;
      return p.latest.number;
    };
    const i = field("integrated", "Boolean"), complete = field("complete", "Boolean");
    const ids = [field("vendor_id", "Gauge"), field("device_id", "Gauge")];
    if (!/^luid\.[1-9]\d*$/.test(id) || !(i === 1 || i === 0) ||
        ids.some(x => x == null || !Number.isInteger(x) || x <= 0 || x >= 65535)) {
      return { ...view, ...pciOnly, devices:{} };
    }
    const key = i ? "igpu" : "gpu";
    if (usage.filter(other => book.channels.get(keyOf(engines, other.device + "/integrated"))?.latest?.number === i).length !== 1) continue;
    const value = field("busiest_engine_pct", "Gauge");
    // A missing load delta must not hide a valid, independently observed
    // adapter gauge. Identity still has to match this exact live epoch.
    view.labels[key] = s.label;
    if (s.unit === "%" && s.origin === "Derived" && (complete === 0 || complete === 1) &&
        value != null && value >= 0 && value <= 100) {
      view.ages[key] = age(s, 3e6)!;
      view.gauges[key] = {
        name: "Busiest engine" + (complete ? "" : " · partial coverage"),
        source: "Windows DXCore", device: id, quality: "Derived", unit: "%", value
      };
    }
    if (view.gauges[key]) view.archive[key] = {series:s, divisor:1, metric:view.gauges[key]};
    view.devices[key] = id;
    const prefix = i ? "integrated." : "";
    const raw = "graphics.engines", dxgi = "graphics.dxgi";
    function sample(provider: string, name: string, unit: string) {
      if (!enabled(provider)) return;
      const row = book.channels.get(keyOf(provider, id + "/" + name));
      const source = provider === raw ? "engines" : "dxgi";
      if (!row || !row.canonical || row.canonical !== s.canonical ||
          row.source !== source || row.device !== id || row.unit !== unit ||
          row.kind !== "Gauge" || !row.latest || row.latest.number == null ||
          !(row.latest.number >= 0 && Number.isFinite(row.latest.number)) ||
          age(row, provider === raw ? 3e6 : 90e6) == null) return;
      if (provider === raw && (row.latest.gap || row.latest.mono !== r?.mono)) return;
      return { ...row.latest, series:row };
    }
    function put(metric: string, name: string, unit: string, row: NonNullable<ReturnType<typeof sample>>, divisor:number, source:string) {
      const alias = prefix + metric;
      view.gauges[alias] = {
        name, device: id, unit, source, quality: "Derived", value:row.number! / divisor
      };
      view.archive[alias] = {series:row.series, divisor, metric:view.gauges[alias]};
    }
    const node = "DXCore.node[0].";
    for (const [suffix, metric, name] of [
      ["dedicated.AdapterMemoryUsageBytes.resident", "vram", "Dedicated resident"],
      ["shared.AdapterMemoryUsageBytes.resident", "shared", "Shared resident"],
      ["dedicated.AdapterMemoryUsageBytes.committed", "committed", "Dedicated committed"],
    ]) {
      const bytes = sample(raw, node + suffix, "B");
      if (bytes) put(metric, name, "MiB", bytes, 1048576, "Windows DXCore");
    }
    const hz = sample(raw, node + "AdapterMemoryFrequencyHertz", "Hz");
    if (hz?.number) put("memoryClock", "Memory clock", "MHz", hz, 1e6, "Windows DXCore");
    const clock = sample(raw, node + "engine[0].AdapterEngineFrequencyHertz", "Hz");
    if (clock?.number) put("graphics", "Engine 0 clock", "MHz", clock, 1e6, "Windows DXCore");

    // On-demand KMT snapshots are independent gauges. They always mark a
    // gap. Join only within the matching boot, LUID and PCI identity batch.
    const vendor = sample(dxgi, "DXGI_ADAPTER_DESC1.VendorId", "id");
    const device = sample(dxgi, "DXGI_ADAPTER_DESC1.DeviceId", "id");
    if (!vendor || !device || vendor.number !== ids[0] || device.number !== ids[1] ||
        vendor.seq !== device.seq || vendor.mono !== device.mono) continue;
    const capacity = sample(dxgi, "DXGI_ADAPTER_DESC1.DedicatedVideoMemory", "B");
    if (capacity?.seq === vendor.seq && capacity.mono === vendor.mono && capacity.number != null)
      put("vtotal", "Dedicated capacity", "MiB", capacity, 1048576, "Windows DXGI");
    const temperature = sample(dxgi, "KMTQAITYPE_ADAPTERPERFDATA.Temperature", "deciC");
    if (temperature?.seq === vendor.seq && temperature.mono === vendor.mono && temperature.number) {
      if (!i && view.power?.temperature) {
        put("kmtTemp", "Windows node 0", "°C", temperature, 10, "Windows KMT");
        continue;
      }
      put("temp", "Node 0 temperature", "°C", temperature, 10, "Windows KMT");
      view.labels[prefix + "temp"] = s.label;
      view.ages[prefix + "temp"] = age(book.channels.get(keyOf(dxgi, id + "/KMTQAITYPE_ADAPTERPERFDATA.Temperature"))!, 90e6)!;
    }
  }
  return view;
}
