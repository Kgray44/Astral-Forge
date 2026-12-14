import { Book, nativeKey, SECOND } from "./model.ts";
import { Sentinel, type Catalog } from "./sentinel.ts";
export const self = "Astral Forge UI";
const fields = [
  [
    "publish",
    "Publish to layout",
    "ms",
    "Last visual update dispatch through the consumer layout effect",
  ],
  [
    "input",
    "Interaction to frame",
    "ms",
    "Last click or text input event timestamp to next animation callback",
  ],
  [
    "raf",
    "Frame interval p95",
    "ms",
    "95th percentile visible animation callback spacing in this interval",
  ],
  [
    "heap",
    "Used JS heap",
    "MiB",
    "Chromium performance.memory estimate for this JS heap",
  ],
  [
    "arrival",
    "Sample to layout",
    "ms",
    "Latest native snapshot arrival through the consumer layout effect",
  ],
  [
    "ingest",
    "Snapshot ingest",
    "ms",
    "Time to process the last Phase 1 snapshot in Explorer",
  ],
];
const identity = { provider: self, provider_version: "1", generation: 1 };
const catalog: Catalog = {
  ...identity,
  modes: ["Poll"],
  privileges: {},
  dependencies: {},
  conflicts: [],
  devices: [
    {
      local_id: "view",
      label: "Observatory",
      kind: "System",
      state: "Available",
      anchor: { Boot: { boot: "webview", key: "view" } },
    },
  ],
  metrics: fields.map(([id, name, unit, description]) => ({
    id,
    name,
    unit,
    description,
    semantics: description,
    original_id: id,
    original_unit: unit,
    source: "Web Performance API",
    device: "view",
    taxonomy: "Rendering",
    state: "Available",
    class: id === "heap" ? "Modeled" : "Derived",
    kind: "Gauge",
    verification: "Observed",
    cadence: {
      min_us: SECOND,
      default_us: SECOND,
      max_us: 10 * SECOND,
      stale_us: 3 * SECOND,
    },
  })),
};
export class Monitor {
  feed: Sentinel;
  data = new Map<string, number>();
  sequence = 0;
  published = 0;
  arrival = 0;
  constructor(book: Book) {
    this.feed = new Sentinel(book);
    this.feed.catalog(catalog);
  }
  layout() {
    const now = performance.now();
    if (this.published) {
      this.data.set("publish", now - this.published);
      this.published = 0;
    }
    if (this.arrival) {
      this.data.set("arrival", now - this.arrival);
      this.arrival = 0;
    }
  }
  start() {
    let raf = 0,
      input = 0,
      last = 0;
    const intervals: number[] = [];
    const frame = (t: number) => {
      if (last && t > last && intervals.length < 512) intervals.push(t - last);
      last = t;
      if (input) {
        this.data.set("input", performance.now() - input);
        input = 0;
      }
      raf = requestAnimationFrame(frame);
    };
    const action = (e: Event) => {
      if (e.timeStamp <= performance.now()) input = e.timeStamp;
    };
    document.addEventListener("click", action, true);
    document.addEventListener("input", action, true);
    raf = requestAnimationFrame(frame);
    const timer = setInterval(() => {
      const mono_us = Math.round(performance.now() * 1000);
      const bytes = (
        performance as Performance & { memory?: { usedJSHeapSize: number } }
      ).memory?.usedJSHeapSize;
      if (bytes != null) this.data.set("heap", bytes / 1048576);
      if (intervals.length) {
        intervals.sort((a, b) => a - b);
        this.data.set("raf", intervals[Math.ceil(0.95 * intervals.length) - 1]);
        intervals.length = 0;
      }
      const samples = fields.map(([id]) => {
        const n = this.data.get(id);
        return {
          id,
          quality:
            n == null ? (id === "heap" ? "Unavailable" : "Missing") : "Good",
          age_us: 0,
          interval_us: 0,
          uncertainty: null,
          value: n == null ? null : { Gauge: n },
        };
      });
      this.feed.batch({
        ...identity,
        sequence: ++this.sequence,
        stamp: {
          boot: "webview",
          run: String(performance.timeOrigin),
          utc_us: Date.now() * 1000,
          mono_us,
        },
        samples,
        gap: this.sequence === 1,
      });
      this.data.clear();
    }, 1000);
    return () => {
      clearInterval(timer);
      cancelAnimationFrame(raf);
      document.removeEventListener("input", action, true);
      document.removeEventListener("click", action, true);
      this.data.clear();
      this.arrival = this.published = 0;
    };
  }
}
export const defaultKeys = ["busy", "gpu", "memory"].map(nativeKey);
