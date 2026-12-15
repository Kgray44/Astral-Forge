import { invoke } from "@tauri-apps/api/core";
import { Stream, type Update } from "./stream.ts";
import { useLayoutEffect, useSyncExternalStore } from "react";
import { Book, MAX_LANES, MAX_SERIES, sourceOf, current } from "./model.ts";
import { Monitor, self, interfaceSeriesCount } from "./performance.ts";
import type { Snapshot } from "../contract.ts";

export class Session {
  live = new Book(true, MAX_SERIES + interfaceSeriesCount);
  monitor = new Monitor(this.live);
  stream = new Stream(this.live);
  pending = false;
  private activation = 0;
  async pull() {
    if (
      this.pending ||
      !(this.active || this.overview) ||
      !this.book.live ||
      this.live.snapshot?.paused ||
      !this.live.snapshot?.observation
    )
      return;
    this.pending = true;
    const activation = this.activation;
    const visible = () =>
      activation === this.activation &&
      (this.active || this.overview) &&
      this.book.live &&
      !this.live.snapshot?.paused &&
      !!this.live.snapshot?.observation;
    try {
      // Reopening Signals can expose up to 96 already committed batches.
      // Yield between bounded IPC pages. Never wait for a new sensor poll
      // to read the next page, or request more once the view has closed.
      for (let page = 0; page < 6; page++) {
        if (page) await new Promise<void>((resolve) => setTimeout(resolve, 0));
        if (!visible()) return;
        const t = performance.now();
        const frame = await invoke<Update>("telemetry", this.stream.request());
        if (!visible()) return;
        const received = performance.now();
        this.stream.consume(frame, received - t);
        if (frame.body.frames.length) {
          this.monitor.arrival = received;
          this.monitor.observe("ingest", performance.now() - received);
        }
        this.live.status = "Live";
        this.error = "";
        if (!frame.body.more) break;
      }
    } catch {
      if (!visible()) return;
      this.stream.reset();
      this.fail("Subscription unavailable · retrying");
    } finally {
      this.pending = false;
    }
  }
  book = this.live;
  listeners = new Set<() => void>();
  tick = 0;
  now = performance.now();
  period = 500;
  error = "";
  active = false;
  overview = false;
  subscribe = (fn: () => void) => {
    this.listeners.add(fn);
    return () => {
      this.listeners.delete(fn);
    };
  };
  version = () => this.tick;
  catalog = () => this.book.catalog;
  ingest(s: Snapshot) {
    const t = performance.now();
    try {
      const prev = this.live.previous;
      const old = this.live.snapshot;
      if (s.observation) {
        this.live.snapshot = s;
        this.live.stamp = t;
        this.live.revision++;
        if (s.paused) this.live.status = "Paused";
        // A live overview awaits the same page before it projects the GPU
        // samples. Never race that await with a fire-and-forget ingest.
        else if (this.active && !this.overview) void this.pull();
      } else this.live.ingest(s, t);
      if (this.active && this.book.live && prev !== this.live.previous) {
        this.monitor.arrival = t;
        this.monitor.observe("ingest", performance.now() - t);
      }
      if (old && (s.dropped > old.dropped || s.faults > old.faults))
        this.live.note({
          us: s.latest?.utc ? s.latest.utc * 1000 : Date.now() * 1000,
          title: "Collector warning",
          detail: s.dropped + " dropped · " + s.faults + " faults",
        });
      if (!s.observation) this.error = "";
    } catch {
      this.fail("Invalid snapshot");
    }
  }
  fail(reason: string) {
    if (this.error !== reason)
      this.live.note({
        us: Date.now() * 1000,
        title: reason,
        detail: "Waiting for Sentinel",
      });
    this.live.status = "Failed";
    this.error = reason;
    this.live.revision++;
  }
  read(s: Parameters<typeof current>[0]) {
    const b = this.book;
    const age = (b.snapshot?.age ?? 0) + Math.max(0, this.now - b.stamp);
    const status = b.providers.get(s.provider)?.health?.state;
    return current(
      s,
      b.live,
      this.now,
      s.provider === self
        ? "Live"
        : status && status !== "Available"
          ? status
          : b.status === "Live" && !b.snapshot?.observation && age >= 3100
            ? "Stale"
            : b.status,
    );
  }
  watchOverview() {
    this.overview = true;
    return () => {
      this.overview = false;
      this.activation++;
    };
  }
  start() {
    // Replay is immutable. It needs neither the live update clock nor new samples.
    if (!this.book.live) return () => {};
    this.active = true;
    if (!this.overview) void this.pull();
    let revision = -1,
      last = 0;
    const publish = () => {
      const t = performance.now();
      if (
        t - last < this.period ||
        (revision === this.book.revision && t - last < 1000)
      )
        return;
      this.now = last = t;
      this.monitor.published = t;
      revision = this.book.revision;
      this.tick++;
      for (const listener of this.listeners) listener();
    };
    publish();
    const timer = setInterval(publish, 125);
    return () => {
      this.active = false;
      this.activation++;
      clearInterval(timer);
    };
  }
}
export function useBeat(session: Session) {
  const n = useSyncExternalStore(session.subscribe, session.version);
  useLayoutEffect(() => session.monitor.layout(), [n, session]);
  return session.book;
}
export type Dashboard = {
  name: string;
  keys: string[];
  span: number;
  dots: boolean;
  refresh: number;
  periods: [string, number][];
};
export const savedKey = "astral.explorer.dashboards.1";
export function loadDashboards(): Dashboard[] {
  try {
    const raw = localStorage.getItem(savedKey);
    if (!raw || raw.length > 131072) return [];
    const v = JSON.parse(raw);
    if (!Array.isArray(v)) return [];
    return v
      .slice(0, 12)
      .filter(
        (x) =>
          x &&
          typeof x.name === "string" &&
          x.name.length <= 40 &&
          [30, 60, 120, 300].includes(x.span) &&
          typeof x.dots === "boolean" &&
          [250, 500, 1000, 2000].includes(x.refresh) &&
          Array.isArray(x.keys) &&
          x.keys.length > 0 &&
          x.keys.length <= MAX_LANES &&
          x.keys.every(
            (k: unknown) => typeof k === "string" && k.length <= 2048,
          ) &&
          Array.isArray(x.periods) &&
          x.periods.length <= 64 &&
          x.periods.every(
            (p: unknown) =>
              Array.isArray(p) &&
              typeof p[0] === "string" &&
              [0, 2, 5, 10].includes(p[1]),
          ),
      );
  } catch {
    return [];
  }
}
export function sources(b: Book) {
  const groups = new Map<string, import("./model.ts").Series[]>();
  for (const s of b.channels.values()) {
    const name = sourceOf(s);
    if (!groups.has(name)) groups.set(name, []);
    groups.get(name)!.push(s);
  }
  for (const key of b.providers.keys())
    if (!groups.has(key)) groups.set(key, []);
  return groups;
}
