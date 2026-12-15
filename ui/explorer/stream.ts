import {
  Book,
  keyOf,
  requireValid as check,
  validInt,
  type ProviderInfo,
  type Reading,
  type Series,
} from "./model.ts";
import { Sentinel, anchor, type Batch, type Catalog } from "./sentinel.ts";

export type Lifecycle = {
  provider: string;
  dependency: string;
  status: string;
  metrics: number;
  retry_ms: number | null;
  policy_us?: number | null;
  scheduled_us?: [number, number] | null;
  spacing_us?: number | null;
  setup_us?: number | null;
  health: ProviderInfo["health"] | null;
};
const seconds = (us: number) => Number((us / 1e6).toFixed(3)) + " s";
export function cadenceLabel(p: Lifecycle) {
  if (p.status !== "Active" || !p.policy_us || !validInt(p.policy_us))
    return "";
  const [low, high] = p.scheduled_us ?? [];
  const target =
    low && high && validInt(low) && validInt(high) && high >= low
      ? low === high
        ? seconds(low)
        : seconds(low) + "–" + seconds(high)
      : "—";
  const gap =
    p.spacing_us && validInt(p.spacing_us) ? seconds(p.spacing_us) : "—";
  const setup =
    p.setup_us != null && validInt(p.setup_us)
      ? " · Setup " + Number((p.setup_us / 1000).toFixed(2)) + " ms"
      : "";
  return (
    "Policy " +
    seconds(p.policy_us) +
    " · Scheduled " +
    target +
    " · Last interval " +
    gap +
    setup
  );
}

export type Update = {
  version: number;
  body: {
    run: string;
    mono_us: number;
    cursor: number;
    more?: boolean;
    lost: number;
    skipped: number;
    dropped: number;
    providers: Lifecycle[];
    frames: { catalog: Catalog | null; batch: Batch }[];
    changes?: {
      cursor: number;
      utc_us: number;
      device: string;
      from: string;
      to: string;
    }[];
    lost_changes?: number;
  };
};
export type EpochPage = {
  truncated: boolean;
  epochs: { catalog: Catalog; batches: Batch[] }[];
};
export const core = "phase1.sentinel";
// A live cursor never enters Echo or a recording. Reconnect with no generation
// assumptions and drop old latest values before accepting a new run.
export class Stream {
  wire: Sentinel;
  run = "";
  providers: Lifecycle[] = [];
  skipped = 0;
  dropped = 0;
  missedBatches = 0;
  lostChanges = 0;
  constructor(book: Book) {
    this.wire = new Sentinel(book);
  }
  request() {
    const { book, cursor } = this.wire;
    return {
      run: this.run,
      after: cursor,
      known: Object.fromEntries(
        [...book.providers]
          .filter(([p]) => p !== "Astral Forge UI")
          .map(([p, v]) => [p, v.generation]),
      ),
    };
  }
  reset() {
    const b = this.wire.book;
    for (const s of b.channels.values())
      if (s.provider !== "Astral Forge UI") b.evict(s);
    for (const p of b.providers.keys())
      if (p !== "Astral Forge UI") b.providers.delete(p);
    this.providers = [];
    this.missedBatches = 0;
    this.skipped = 0;
    this.dropped = 0;
    this.lostChanges = 0;
    this.run = "";
    this.wire = new Sentinel(b);
    b.catalog++;
    b.revision++;
  }
  consume(update: Update, transitMs: number) {
    const { body: u } = update;
    check(
      update.version === 1 &&
        u &&
        typeof u.run === "string" &&
        u.run.length > 0 &&
        [u.mono_us, u.cursor, u.lost, u.dropped, u.skipped].every(validInt) &&
        Array.isArray(u.frames) &&
        u.frames.length <= 16 &&
        (u.more === undefined ||
          u.more === false ||
          (u.more === true && u.frames.length > 0)) &&
        Array.isArray(u.providers) &&
        u.providers.length <= 64,
      "Invalid subscription",
    );
    if (this.run !== u.run) {
      this.reset();
      this.run = u.run;
    }
    const w = this.wire,
      b = w.book;
    check(u.cursor - w.cursor === u.frames.length + u.lost, "Bad cursor");
    if (u.lost) {
      for (const p of b.providers.keys()) w.interrupted.add(p);
      b.note({
        title: "Subscription gap",
        us: u.frames[0]?.batch.stamp.utc_us ?? b.last,
        detail: u.lost + " records missed",
      });
    }
    for (const { catalog, batch } of u.frames) {
      check(batch.stamp.run === u.run && batch.stamp.mono_us <= u.mono_us);
      if (catalog) {
        check(catalog.provider === batch.provider);
        w.catalog(catalog);
      }
      w.batch(batch);
      for (const sample of batch.samples) {
        const s = b.channels.get(keyOf(batch.provider, sample.id))!;
        s.age =
          sample.age_us +
          u.mono_us -
          batch.stamp.mono_us +
          Math.ceil(transitMs * 1000);
      }
    }
    if (u.changes) {
      check(
        Array.isArray(u.changes) &&
          u.changes.length <= 64 &&
          validInt(u.lost_changes),
      );
      for (const e of u.changes) {
        check(
          validInt(e.cursor) &&
            e.cursor > w.cursor &&
            e.cursor <= u.cursor &&
            validInt(e.utc_us) &&
            typeof e.device === "string" &&
            ["D0", "D1", "D2", "D3"].includes(e.from) &&
            ["D0", "D1", "D2", "D3"].includes(e.to),
        );
        b.note({
          us: e.utc_us,
          title: "Adapter power state",
          detail: e.device + " · " + e.from + " → " + e.to,
        });
      }
      if (u.lost_changes > this.lostChanges)
        b.note({
          us: b.last,
          title: "Power transition log",
          detail: u.lost_changes + " older changes unavailable",
        });
      this.lostChanges = u.lost_changes;
    }
    for (const p of u.providers) {
      const info = b.providers.get(p.provider);
      const old = this.providers.find((x) => x.provider === p.provider);
      // A rotation's page and age change on every tick. Only publish a
      // lifecycle transition when the phase itself changes.
      if (old && old.status.split(" · page ")[0] !== p.status.split(" · page ")[0])
        b.note({ us: Date.now() * 1000, title: p.status, detail: p.provider });
      if (info)
        info.health = p.health ?? {
          state: "Unavailable",
          last_fault: p.status,
          diagnostics: {},
        };
    }
    // The loss field is a cursor delta. Scheduler counts are totals.
    this.missedBatches += u.lost;
    this.skipped = u.skipped;
    this.dropped = u.dropped;
    this.providers = u.providers;
    w.cursor = u.cursor;
    b.revision++;
  }
}
type ClockDomain = Pick<Batch["stamp"], "boot" | "run">;

// An installed catalog alone says nothing about which clock produced a
// reading. Only a sample from the current subscription can bind a live lane.
export function liveClock(s: Series, activeRun: string) {
  const p = s.latest;
  const stamp = (p?.raw as { stamp?: ClockDomain } | undefined)?.stamp;
  if (!activeRun || !stamp?.boot || p?.run !== activeRun || stamp.run !== activeRun)
    return undefined;
  return { boot: stamp.boot, run: activeRun };
}

// Offline consumers pass a lane already populated by Sentinel. The Dashboard
// also supplies its subscription run so a retired lane cannot bind a request.
export function historical(
  page: EpochPage,
  s: Series,
  activeRun = s.latest?.run ?? "",
) {
  const clock = liveClock(s, activeRun);
  if (!clock)
    return { points: [], message: "Waiting for a sample in this session" };
  return historyForSession(page, s, clock);
}

// Do not graft a predecessor's values onto a replacement device or new unit.
export function historyForSession(
  page: EpochPage,
  s: Series,
  clock: ClockDomain,
) {
  check(clock.boot && clock.run);
  const points: Reading[] = [];
  const raw = s.raw as {
    provider_version: string;
    descriptor: Catalog["metrics"][number];
    device: Catalog["devices"][number];
  };
  let excluded = 0;
  const { boot, run } = clock;
  for (const { catalog, batches } of page.epochs) {
    const b = new Book(),
      wire = new Sentinel(b);
    wire.catalog(catalog);
    const lane = b.channels.get(s.key);
    if (!lane || !lane.raw) throw Error("Unknown series");
    const old = lane.raw as typeof raw;
    if (
      JSON.stringify(anchor(old.device)) !==
        JSON.stringify(anchor(raw.device)) ||
      old.provider_version !== raw.provider_version ||
      JSON.stringify(old.descriptor) !== JSON.stringify(raw.descriptor) ||
      batches.some((b) => b.stamp.run !== run || b.stamp.boot !== boot)
    ) {
      excluded++;
      continue;
    }
    for (const batch of batches) wire.batch(batch);
    if (lane.points.length) lane.points[0].gap = true;
    points.push(...lane.points);
  }
  return {
    points,
    message: excluded
      ? "Different device or definition excluded"
      : page.truncated
        ? "Partial history · query limit"
        : undefined,
  };
}
