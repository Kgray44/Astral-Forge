import type { Metric } from "./contract.ts";
import { current, keyOf, type Book, type Series } from "./explorer/model.ts";
import type { Stream } from "./explorer/stream.ts";

const engines = "graphics.engines.summary", pnp = "graphics.pnp";
type Board = { label: string; state: string; age: number };
export type GraphicsView = {
  boards: Board[];
  gauges: Record<string, Metric>;
  labels: Record<string, string>;
  ages: Record<string, number>;
  devices: Record<string,string>;
  expires: number;
};

// Read the existing live subscription. Never join a PCI device to a boot LUID
// by label or by vendor. The host owns the power gate and counter calculation.
export function graphicsView(book: Book, stream: Stream, now: number): GraphicsView {
  const view: GraphicsView = { boards: [], gauges: {}, labels: {}, ages: {}, devices: {}, expires: Infinity };
  if (!book.live || book.status !== "Live" || !stream.run || book.snapshot?.paused) return view;
  const enabled = (provider: string) => stream.providers.some(p =>
    p.provider === provider && p.status === "Active" && p.health?.state === "Available");
  const graphics = book.snapshot?.observation?.profile === "Graphics";
  const active = graphics && enabled(engines);
  if (!enabled(pnp)) return view;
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
    view.boards.push({label: s.label, state, age: elapsed});
  }
  if (!awake || !view.boards.length || !usage.length) return view;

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
      view.gauges = {};
      view.labels = {};
      view.devices = {};
      return view;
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
      return row.latest;
    }
    function put(metric: string, name: string, unit: string, value: number, source: string) {
      view.gauges[prefix + metric] = {
        name, device: id, unit, source, quality: "Derived", value
      };
    }
    const node = "DXCore.node[0].";
    for (const [suffix, metric, name] of [
      ["dedicated.AdapterMemoryUsageBytes.resident", "vram", "Dedicated resident"],
      ["shared.AdapterMemoryUsageBytes.resident", "shared", "Shared resident"],
      ["dedicated.AdapterMemoryUsageBytes.committed", "committed", "Dedicated committed"],
    ]) {
      const bytes = sample(raw, node + suffix, "B")?.number;
      if (bytes != null) put(metric, name, "MiB", bytes / 1048576, "Windows DXCore");
    }
    const hz = sample(raw, node + "AdapterMemoryFrequencyHertz", "Hz")?.number;
    if (hz) put("memoryClock", "Memory clock", "MHz", hz / 1e6, "Windows DXCore");
    const clock = sample(raw, node + "engine[0].AdapterEngineFrequencyHertz", "Hz")?.number;
    if (clock) put("graphics", "Engine 0 clock", "MHz", clock / 1e6, "Windows DXCore");

    // On-demand KMT snapshots are independent gauges. They always mark a
    // gap. Join only within the matching boot, LUID and PCI identity batch.
    const vendor = sample(dxgi, "DXGI_ADAPTER_DESC1.VendorId", "id");
    const device = sample(dxgi, "DXGI_ADAPTER_DESC1.DeviceId", "id");
    if (!vendor || !device || vendor.number !== ids[0] || device.number !== ids[1] ||
        vendor.seq !== device.seq || vendor.mono !== device.mono) continue;
    const capacity = sample(dxgi, "DXGI_ADAPTER_DESC1.DedicatedVideoMemory", "B");
    if (capacity?.seq === vendor.seq && capacity.mono === vendor.mono && capacity.number != null)
      put("vtotal", "Dedicated capacity", "MiB", capacity.number / 1048576, "Windows DXGI");
    const temperature = sample(dxgi, "KMTQAITYPE_ADAPTERPERFDATA.Temperature", "deciC");
    if (temperature?.seq === vendor.seq && temperature.mono === vendor.mono && temperature.number) {
      put("temp", "Node 0 temperature", "°C", temperature.number / 10, "Windows KMT");
      view.labels[prefix + "temp"] = s.label;
      view.ages[prefix + "temp"] = age(book.channels.get(keyOf(dxgi, id + "/KMTQAITYPE_ADAPTERPERFDATA.Temperature"))!, 90e6)!;
    }
  }
  return view;
}
