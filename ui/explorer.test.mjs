import test from "node:test";
import assert from "node:assert/strict";
import {
  Book,
  current,
  discontinuous,
  keyOf,
  nativeKey,
  summary,
  windowRows,
} from "./explorer/model.ts";
import { DirectoryIndex, initial, PAGE, FRAME } from "./explorer/directory.ts";
import { Sentinel } from "./explorer/sentinel.ts";
import {
  readRecording,
  compareTrials,
  fileLimit,
} from "./explorer/recordings.ts";
import { Session, loadDashboards } from "./explorer/session.ts";
import { historyKey, priorLanes, recordedSeries, sampleDetails } from "./explorer/replay.ts";

const identity = { provider: "fixture", provider_version: "1", generation: 1 };
function catalog(n = 1) {
  return {
    ...identity,
    modes: ["Poll"],
    dependencies: {},
    privileges: {},
    conflicts: [],
    devices: [
      {
        kind: "CpuPackage",
        local_id: "d",
        anchor: { Persistent: "cpu" },
        state: "Available",
        label: "Synthetic CPU",
      },
    ],
    metrics: Array.from({ length: n }, (_, i) => ({
      id: "id" + i,
      original_id: "sensor" + i,
      name: "Power " + i,
      description: "Package power",
      unit: "W",
      original_unit: "mW",
      device: "d",
      taxonomy: "cpu.power",
      source: "fixture",
      class: "Synthetic",
      state: "Available",
      kind: "Gauge",
      semantics: "mW / 1000",
      cadence: { min_us: 1, default_us: 1e6, max_us: 1e7, stale_us: 3e6 },
      verification: "Synthetic",
    })),
  };
}
const sample = (id, value, quality = "Good") => ({
  id,
  value,
  age_us: 100,
  interval_us: 2000,
  quality,
  uncertainty: null,
});
const batch = (sequence = 1, samples = [sample("id0", { Gauge: 0 })]) => ({
  ...identity,
  stamp: {
    boot: "b",
    run: "r",
    mono_us: sequence * 1e6,
    utc_us: sequence * 1e6,
  },
  gap: false,
  sequence,
  samples,
});
const envelope = (Ok) => ({ version: 1, body: { Ok } });
const parse = (rows, controller = new AbortController()) =>
  readRecording(
    new Blob([rows.map((x) => JSON.stringify(x)).join("\n")]),
    controller.signal,
  );
const tape = (batches) => ({
  version: 1,
  body: { catalog: catalog(), closed: true, id: "bench", batches },
});
const key = keyOf("fixture", "id0");
test("SDK tape is closed, single-run, ordered, cancellable and bounded", async () => {
  const { book } = await parse([tape([batch(), batch(2)])]);
  assert.equal(book.channels.get(key).latest.us, 1999900);
  assert.equal(book.channels.get(key).raw.descriptor.original_unit, "mW");
  for (const bad of [
    tape([]),
    tape([batch(2), batch()]),
    tape([batch(), { ...batch(2), stamp: { ...batch(2).stamp, boot: "c" } }]),
    { ...tape([batch()]), version: 2 },
  ]) {
    await assert.rejects(parse([bad]));
  }
  const c = new AbortController();
  c.abort();
  await assert.rejects(parse([tape([batch()])], c), { name: "AbortError" });
  await assert.rejects(
    readRecording({ size: fileLimit + 1 }, c.signal),
    /8 MiB/,
  );
});
test("counter widths, wrapped counts, event fields, Boolean false, disjoint histogram and unavailable nulls", () => {
  const c = catalog(7),
    wire = new Sentinel(new Book());
  [
    { Cumulative: { bits: 64, wraps: true } },
    "Delta",
    "Histogram",
    "Boolean",
    "Event",
    "Enumeration",
    "Gauge",
  ].forEach((kind, i) => (c.metrics[i].kind = kind));
  c.metrics[6].state = "Denied";
  wire.catalog(c);
  const data = batch(1, [
    sample("id0", { Count: "18446744073709551615" }, "Wrapped"),
    sample("id1", { Count: "2" }),
    sample("id2", { Histogram: { bounds: [1, 3], counts: ["0", "1", "2"] } }),
    sample("id3", { Boolean: false }),
    sample("id4", { Event: { code: "test" } }),
    sample("id5", { Enumeration: "idle" }),
    sample("id6", null, "Denied"),
  ]);
  wire.batch(data);
  const values = [...wire.book.channels.values()].map((s) => s.latest);
  assert.equal(values[0].number, null);
  assert.equal(values[0].exact, "18446744073709551615");
  assert.equal(values[3].number, 0);
  assert.equal(values[6].quality, "Denied");
  assert.equal(wire.book.events[0].detail, '{"code":"test"}');
  for (const invalid of [
    sample("id0", { Count: "18446744073709551616" }),
    sample("id0", { Count: "01" }),
    sample("id2", { Histogram: { bounds: [3, 1], counts: ["1", "2", "3"] } }),
    sample("id6", { Gauge: 1 }),
    sample("id3", { Boolean: false }, "Denied"),
  ]) {
    assert.throws(() => wire.batch(batch(2, [invalid])));
  }
});
test("invalid frames are atomic, provider faults are isolated, recovery retires old generation", () => {
  const wire = new Sentinel(new Book());
  wire.reply(envelope({ Catalog: catalog() }));
  for (const bad of [
    { ...batch(), generation: 2 },
    batch(1, [sample("id0", { Gauge: 5 }), sample("id0", { Gauge: 3 })]),
    batch(1, [sample("id0", { Gauge: NaN })]),
    batch(1, [{ ...sample("id0", { Gauge: 1 }), age_us: 1000001 }]),
    batch(1, [sample("id0", { Gauge: 1 }, "Invalid")]),
  ])
    assert.throws(() => wire.batch(bad));
  assert.equal(wire.book.samples, 0);
  wire.reply({ version: 1, body: { Err: "Denied" } });
  assert.equal(wire.book.providers.get("fixture").health.last_fault, "Denied");
  wire.reply(
    envelope({
      Health: {
        state: "Available",
        last_fault: null,
        diagnostics: { recoveries: 1 },
      },
    }),
  );
  wire.batch(batch());
  wire.catalog({ ...catalog(), provider: "other" });
  wire.catalog({ ...catalog(0), generation: 2 });
  assert.equal(wire.book.channels.get(key).state, "Retired");
  wire.catalog({ ...catalog(), generation: 3 });
  assert.equal(wire.book.channels.get(key).state, "Available");
  assert.equal(
    wire.book.channels.get(keyOf("other", "id0")).state,
    "Available",
  );
  assert.throws(() => wire.batch(batch(2)));
  assert.equal(wire.book.channels.get(key).points.length, 0);
});
test("large catalog has bounded visible projection and no implicit series history", () => {
  const b = new Book(true),
    s = new Sentinel(b);
  s.catalog(catalog(8192));
  assert.equal(b.channels.size, 8192);
  assert.throws(() => s.catalog({ ...catalog(8193), generation: 2 }));
  for (let i = 0; i < 8192; i += 117) {
    const [start, end] = windowRows(8192, i * 64, 480);
    assert(end - start <= 17 && start <= i && end > i);
  }
  b.watch([key]);
  for (let i = 1; i <= 640; i++)
    s.batch(
      batch(i, [sample("id0", { Gauge: i }), sample("id1", { Gauge: 0 })]),
    );
  assert.equal(b.channels.get(key).points.length, 601);
  assert.equal(b.channels.get(keyOf("fixture", "id1")).points.length, 0);
  b.watch([]);
  assert.equal(b.channels.get(key).points.length, 0);
});
const metric = {
  name: "Load",
  unit: "%",
  device: "cpu",
  quality: "Measured",
  value: 0,
  source: "PDH",
};
function snapshot(seq, m = metric) {
  return {
    latest: {
      version: 1,
      utc: seq * 1000,
      mono: seq * 1000,
      interval: 1000,
      boot: 1,
      run: 1,
      seq,
      cpu: "CPU",
      gpu: "",
      metrics: m ? { busy: m } : {},
      gap: false,
    },
    age: 100,
    paused: false,
  };
}
test("native freshness, duplicates, pause, unsupported, failed feed and re-discovery", () => {
  const sess = new Session(),
    b = sess.live,
    k = nativeKey("busy");
  b.watch([k]);
  b.ingest(snapshot(1), 0);
  b.ingest(snapshot(1), 100);
  const s = b.channels.get(k);
  assert.equal(s.points.length, 1);
  assert.equal(current(s, true, 2999, "Live").value, "0");
  assert.equal(current(s, true, 3000, "Live").quality, "Stale");
  assert.equal(current(s, true, 100, "Paused").value, "—");
  b.ingest(snapshot(2, null));
  assert.equal(s.state, "Gone");
  b.ingest(snapshot(3, { ...metric, quality: "Unsupported", value: null }));
  assert.equal(b.channels.get(k).state, "Unsupported");
  sess.fail("unavailable");
  assert.equal(b.status, "Failed");
  sess.ingest(snapshot(4, { ...metric, value: 110 }));
  assert.equal(b.channels.get(k).latest.quality, "Invalid");
  sess.ingest(snapshot(5));
  assert.equal(b.status, "Live");
  assert.equal(b.channels.get(k).latest.number, 0);
  assert.throws(() => b.ingest(snapshot(4)));
});
test("historical gaps, resets, estimates and protocol confusion", async () => {
  const rows = [
    snapshot(1),
    snapshot(3, { ...metric, value: 3, quality: "Estimated" }),
    snapshot(4, { ...metric, value: null, quality: "Reset" }),
  ].map((s) => s.latest);
  const { book } = await parse(rows);
  const points = book.channels.get(nativeKey("busy")).points;
  assert.equal(points[1].gap, true);
  assert.equal(points[1].quality, "Estimated");
  assert.equal(discontinuous(points[0], points[1], 3100000), true);
  assert.deepEqual(summary(points), { low: 0, high: 3, count: 2, mean: 1.5 });
  await assert.rejects(parse([...rows, envelope({ Batch: batch() })]));
  await assert.rejects(parse([{ version: 1, body: rows[0] }]));
});
test("benchmark case pairing with incomplete recordings and absent data", async () => {
  const rows = [
    { case: "idle", rep: 0, start: 1 },
    { sample: { t: 2, zone: 75, read: null } },
    {
      case: "idle",
      rep: 0,
      end: 3,
      result: { seconds: 2, renderer: "private" },
    },
  ];
  const { book } = await parse(rows);
  assert.equal(book.complete, false);
  assert.equal(
    book.channels.get(keyOf("First Light", "read")).latest.number,
    null,
  );
  const t = book.trials[0];
  assert.deepEqual(t.result, { seconds: 2 });
  assert.equal(compareTrials(t, { ...t, name: "other" }).length, 0);
  assert.equal(compareTrials(t, { ...t, result: { seconds: 4 } })[0].delta, 2);
});
test("intentional thinning preserves continuity but never bridges a real gap", () => {
  const b = new Book(true),
    k = nativeKey("busy");
  b.watch([k]);
  b.periods.set("PDH", 5);
  for (let i = 1; i <= 6; i++) b.ingest(snapshot(i));
  b.ingest(snapshot(8));
  const s = b.channels.get(k);
  assert.deepEqual(
    s.points.map((p) => p.seq),
    [1, 6, 8],
  );
  assert(!discontinuous(s.points[0], s.points[1], s.stale));
  assert(discontinuous(s.points[1], s.points[2], s.stale));
});
test("invalid or cancelled file import cannot leak into live observation", async () => {
  await assert.rejects(
    parse([{ ...snapshot(1).latest, utc: Number.MAX_SAFE_INTEGER }]),
  );
  await assert.rejects(
    parse([
      envelope({ Catalog: catalog() }),
      envelope({ Batch: { ...batch(), sequence: 0 } }),
    ]),
  );
  const b = new Book(true);
  b.ingest(snapshot(1));
  const bad = snapshot(2, { ...metric, value: 90 });
  bad.latest.metrics.extra = {};
  assert.throws(() => b.ingest(bad));
  assert.equal(b.channels.get(nativeKey("busy")).latest.number, 0);
});
test("subscription cursor loss separates contiguous provider samples and expiry masks values", async () => {
  const discovery = { version: 1, body: catalog() };
  const page = (cursor, lost, ...batches) => ({
    version: 1,
    body: { cursor, lost, batches },
  });
  const frames = [
    discovery,
    page(1, 0, batch()),
    page(4, 2, batch(2)),
    page(
      5,
      0,
      batch(3, [{ ...sample("id0", { Gauge: 42 }), age_us: 3000000 }]),
    ),
  ];
  const { book } = await parse(frames);
  const s = book.channels.get(key);
  assert(s.points[1].gap);
  assert.equal(s.latest.quality, "Stale");
  assert.equal(s.latest.number, null);
  assert.equal(s.latest.raw.sample.value.Gauge, 42);
  assert(book.events.some((e) => e.title === "Subscription gap"));
  await assert.rejects(parse([...frames, page(4, 0, batch(4))]), /cursor/);
});
test("full native catalog coexists with interface telemetry and can retire devices", () => {
  const session = new Session();
  const full = snapshot(1);
  full.latest.metrics = Object.fromEntries(
    Array.from({ length: 8192 }, (_, i) => ["sensor." + i, metric]),
  );
  session.ingest(full);
  assert.equal(session.live.channels.size, 8198);
  assert.equal(session.error, "");
  session.ingest(snapshot(2));
  assert.equal(session.live.channels.size, 8198);
  assert.equal(session.live.channels.get(nativeKey("busy")).latest.number, 0);
});
test("ending UI observation releases timers, frame callback, listeners and subscriptions", () => {
  const original = { setInterval, clearInterval };
  const doc = new EventTarget(),
    timers = new Set(),
    frames = new Set();
  globalThis.document = doc;
  globalThis.setInterval = (fn) => {
    timers.add(fn);
    return fn;
  };
  globalThis.clearInterval = (fn) => timers.delete(fn);
  globalThis.requestAnimationFrame = (fn) => {
    frames.add(fn);
    return fn;
  };
  globalThis.cancelAnimationFrame = (fn) => frames.delete(fn);
  try {
    const session = new Session();
    const unsub = session.subscribe(() => {});
    const stop = session.start(),
      end = session.monitor.start();
    assert.equal(timers.size, 2);
    assert.equal(frames.size, 1);
    stop();
    end();
    unsub();
    assert.equal(session.active, false);
    assert.equal(session.listeners.size + timers.size + frames.size, 0);
    assert.equal(session.monitor.data.size, 0);
  } finally {
    Object.assign(globalThis, original);
    delete globalThis.document;
    delete globalThis.requestAnimationFrame;
    delete globalThis.cancelAnimationFrame;
  }
});
test("corrupt local preferences fail closed", () => {
  globalThis.localStorage = { getItem: () => "{bad" };
  assert.deepEqual(loadDashboards(), []);
  delete globalThis.localStorage;
});

const packet = (c) =>
  new TextEncoder().encode(JSON.stringify({ version: 1, body: c })).buffer;

test("incremental directory spans exact tiers with bounded pages and reachability", () => {
  const index = new DirectoryIndex();
  let base = 0;
  for (const total of [20000, 32768, 65536, 100000, 131072]) {
    while (base < total) {
      const n = Math.min(8192, total - base);
      const c = catalog(n);
      c.provider = "slot-" + base;
      c.metrics.at(-1).original_id = "needle/" + (base + n - 1);
      c.metrics.at(-1).state = "Unsupported";
      index.load(packet({ Ok: { Catalog: c } }));
      base += n;
    }
    const first = index.view(initial);
    assert.equal(first.total, total);
    assert.equal(first.count, total);
    assert.equal(first.rows.length, PAGE);
    const last = index.view({ ...initial, page: first.pages - 1 });
    assert.equal(last.page * PAGE + last.rows.length, total);
    const search = index.view({ ...initial, text: "NEEDLE/" + (total - 1) });
    assert.equal(search.count, 1);
    assert.deepEqual(search.rows[0], last.rows.at(-1));
    assert.equal(search.rows[0].state, "Unsupported");
    const selected = index.pick(last.rows.at(-1).target);
    assert.equal(selected.catalog.metrics.length, 1);
    assert.equal(selected.catalog.devices.length, 1);
    assert.equal(
      selected.catalog.metrics[0].original_id,
      "needle/" + (total - 1),
    );
    const grouped = index.view({ ...initial, group: "state" });
    const filter = grouped.rows.find((r) => r.name === "Unsupported").filter;
    assert.equal(
      index.view({ ...initial, filters: [filter] }).count,
      first.sources.length,
    );
  }
  assert.throws(() => index.load(packet(catalog())), /Directory full/);
  assert.equal(index.view(initial).total, 131072);
  assert.deepEqual(index.sync([]), []);
  assert.equal(index.view(initial).bytes, 0);
});

test("directory task churn evicts old selections, group keys and stale manifests", () => {
  const index = new DirectoryIndex(),
    c = catalog(3);
  c.devices[0] = {
    ...c.devices[0],
    kind: "Thread",
    anchor: {
      Task: { id: 17, boot: "b", creation_ticks: "18446744073709551615" },
    },
  };
  index.load(packet(c));
  const first = index.view(initial),
    target = first.rows[0].target;
  assert.deepEqual(index.pick(target).catalog.devices, c.devices);
  const f = index.view({ ...initial, group: "device" }).rows[0].filter;
  const second = { ...structuredClone(c), provider: "second" };
  second.devices[0].anchor.Task.boot = "next";
  index.load(packet(second));
  assert.equal(index.view({ ...initial, group: "device" }).length, 2);
  assert.equal(index.view({ ...initial, filters: [f] }).count, 3);
  for (let generation = 2; generation <= 300; generation++) {
    c.generation = generation;
    c.devices[0].anchor.Task.creation_ticks = String(generation);
    c.metrics[0].id = "incarnation" + generation;
    index.load(packet(c));
    const current = index.view(initial);
    assert.equal(current.total, 6);
    assert.equal(current.sources.length, 2);
    assert.equal(
      current.bytes,
      packet(c).byteLength + packet(second).byteLength,
    );
  }
  assert.throws(() => index.pick(target));
  assert.equal(index.view({ ...initial, filters: [f] }).count, 0);
  const manifest = index.view(initial).sources;
  assert.deepEqual(index.sync(manifest), []);
  assert.deepEqual(index.sync([manifest[1]]), []);
  assert.equal(index.view(initial).total, 3);
  const next = { ...manifest[0], revision: 600 };
  assert.deepEqual(index.sync([next]), [next]);
  assert.equal(index.view(initial).total, 0);
  assert.throws(() => index.load(packet(second), next));
  index.load(packet(c), next);
  assert.equal(index.view(initial).sources[0].revision, 600);
  assert.throws(() => index.load(packet(c)));
});

test("file projection is atomic across malformed and stale generations, frames and streams", () => {
  const index = new DirectoryIndex(),
    c = catalog();
  const text = new TextDecoder(),
    bytes = new TextEncoder();
  const stream = (...cs) =>
    bytes.encode(
      cs.map((x) => text.decode(packet({ Ok: { Catalog: x } }))).join("\n"),
    ).buffer;
  index.load(stream(c, { ...c, generation: 2 }));
  const original = index.view(initial);
  assert.equal(original.sources[0].generation, 2);
  for (const bad of [
    packet(c),
    stream(c, { ...c, provider: "other", generation: 3 }),
    packet({ ...c, generation: 3, metrics: [...c.metrics, ...c.metrics] }),
    new Uint8Array([255]).buffer,
    new ArrayBuffer(FRAME + 1),
    packet({ ...c, generation: 3, metrics: Array(8193).fill(c.metrics[0]) }),
  ]) {
    assert.throws(() => index.load(bad));
    assert.deepEqual(index.view(initial), original);
  }
  index.load(packet({ catalog: { ...c, generation: 3 }, batches: [] }));
  assert.equal(index.view(initial).sources[0].generation, 3);
});

test("legacy T1 reply capture stays isolated from the live Response protocol", async () => {
  const raw = (body) => ({ version: 1, body });
  const rows = [
    raw({ Catalog: catalog() }),
    raw({ Batch: batch() }),
    raw({
      Health: {
        state: "Available",
        last_fault: null,
        diagnostics: { retired_series: 1 },
      },
    }),
  ];
  const { book } = await parse(rows);
  assert.equal(book.samples, 1);
  assert.equal(
    book.providers.get("fixture").health.diagnostics.retired_series,
    1,
  );
  await assert.rejects(parse([rows[0], envelope({ Batch: batch() })]));
  await assert.rejects(parse([rows[1]]));
  const directory = new DirectoryIndex();
  directory.load(
    new TextEncoder().encode(rows.map((x) => JSON.stringify(x)).join("\n"))
      .buffer,
  );
  assert.equal(directory.view(initial).total, 1);
});

test("topology unifies identical anchors across providers without merging descriptors", () => {
  const c = catalog(),
    index = new DirectoryIndex();
  index.load(packet(c));
  index.load(packet({ ...c, provider: "other" }));
  const devices = index.view({ ...initial, group: "device" });
  assert.equal(devices.length, 1);
  const both = index.view({ ...initial, filters: [devices.rows[0].filter] });
  assert.equal(both.count, 2);
  assert.notDeepEqual(both.rows[0].target, both.rows[1].target);
});

test("raw T4 events preserve partial status, gaps and explicit provider loss", async () => {
  const raw = (body) => ({ version: 1, body });
  const c = catalog();
  const events = [
    raw(c),
    raw(batch()),
    raw(batch(3, [sample("id0", null, "Gone")])),
  ];
  const { book } = await parse(events);
  assert.equal(book.complete, false);
  const s = book.channels.get(key);
  assert.equal(s.latest.gap, true);
  assert.equal(s.latest.quality, "Gone");
  assert.equal(s.latest.number, null);
  await assert.rejects(parse(events.slice(1)));
  await assert.rejects(parse([...events, raw({ ...batch(4), generation: 2 })]));
});

import { Stream, historical, cadenceLabel } from "./explorer/stream.ts";
test("cadence reports distinct configured, scheduled and observed periods", () => {
  const p = {
    status: "Active",
    policy_us: 5e6,
    scheduled_us: [10e6, 10e6],
    spacing_us: 10547000,
    setup_us: 210000,
  };
  assert.equal(
    cadenceLabel(p),
    "Policy 5 s · Scheduled 10 s · Last interval 10.547 s · Setup 210 ms",
  );
  assert.equal(cadenceLabel({ ...p, status: "Unavailable" }), "");
  assert.equal(
    cadenceLabel({
      ...p,
      scheduled_us: [5e6, 10e6],
      spacing_us: null,
      setup_us: null,
    }),
    "Policy 5 s · Scheduled 5 s–10 s · Last interval —",
  );
});
test("production page preserves stale age, cursor loss, health and restarted generations", () => {
  const book = new Book(true),
    stream = new Stream(book);
  const page = (run, cursor, lost, seq, c, health = "Available") => ({
    version: 1,
    body: {
      run,
      cursor,
      lost,
      mono_us: seq * 1e6 + 900000,
      skipped: 0,
      dropped: 0,
      providers: [
        {
          provider: "fixture",
          status: "Active",
          health: { state: health, last_fault: null, diagnostics: {} },
        },
      ],
      frames: [
        {
          catalog: c,
          batch: { ...batch(seq), stamp: { ...batch(seq).stamp, run } },
        },
      ],
    },
  });
  stream.consume(page("a", 1, 0, 1, catalog()), 2200);
  let s = book.channels.get(key);
  assert.equal(current(s, true, s.received, "Live").quality, "Stale");
  assert.deepEqual(stream.request(), {
    known: { fixture: 1 },
    run: "a",
    after: 1,
  });
  const behind = page("a", 4, 2, 2, null, "Denied");
  behind.body.skipped = 7;
  behind.body.dropped = 3;
  stream.consume(behind, 0);
  assert.equal(stream.missedBatches, 2);
  assert.equal(stream.skipped, 7);
  assert.equal(stream.dropped, 3);
  assert.throws(() => stream.consume(behind, 0));
  assert.equal(stream.missedBatches, 2);
  assert.equal(s.latest.gap, true);
  assert.equal(book.providers.get("fixture").health.state, "Denied");
  const later = page("a", 6, 1, 3, null);
  later.body.skipped = 7;
  later.body.dropped = 3;
  stream.consume(later, 0);
  assert.equal(stream.missedBatches, 3);
  assert.equal(stream.skipped, 7);
  assert.equal(stream.dropped, 3);
  stream.consume(page("b", 1, 0, 1, catalog()), 0);
  assert.equal(stream.missedBatches, 0);
  assert.equal(stream.skipped + stream.dropped, 0);
  assert.equal(book.channels.get(key).latest.run, "b");
  assert.throws(() => stream.consume(page("b", 4, 0, 2, null), 0));
});
test("Graphics History preserves stored gaps and units and never crosses runs", async () => {
  const {graphicsQuery} = await import("./graphicsHistory.ts");
  const book=new Book(), wire=new Sentinel(book);
  const c=catalog();
  wire.catalog(c);
  const a=batch(1,[sample("id0",{Gauge:21720})]);
  a.gap=true;
  wire.batch(a);
  const series=book.channels.get(key);
  const lane={series,divisor:1000,metric:{name:"Driver power",device:"d",source:"fixture",unit:"W",quality:"Derived",value:999}};
  const query=graphicsQuery(lane,"r");
  assert.equal(graphicsQuery(lane,"other"),undefined);
  const retired=structuredClone(a);
  retired.stamp.boot="other";
  const data=query.project({epochs:[{catalog:c,batches:[a]},{catalog:c,batches:[retired]}],truncated:false});
  assert.equal(data.points.length,1);
  assert.equal(data.points[0].metric.value,21.72);
  assert.equal(data.points[0].utc,999.9);
  assert.equal(data.points[0].gap,true);
  assert.match(data.message,/excluded/);
  assert.equal(query.key,graphicsQuery({...lane,series:{...series,raw:{...series.raw,generation:9}}},"r").key);
});

test("Echo history rejects replacement anchors and splits catalog epochs", () => {
  const book = new Book(),
    wire = new Sentinel(book);
  wire.catalog(catalog());
  wire.batch(batch());
  const other = catalog();
  other.devices[0].anchor.Persistent = "new cpu";
  const result = historical(
    {
      epochs: [
        { catalog: catalog(), batches: [batch()] },
        { catalog: other, batches: [batch(2)] },
        { catalog: catalog(), batches: [batch(3)] },
      ],
      truncated: false,
    },
    book.channels.get(key),
  );
  assert.deepEqual(
    result.points.map((p) => [p.seq, p.gap]),
    [
      [1, true],
      [3, true],
    ],
  );
  assert.match(result.message, /excluded/);
});

test("one exact device anchor can have two unrelated provider channels", () => {
  const index = new DirectoryIndex(),
    c = catalog(2);
  index.load(packet(c));
  index.load(packet({ ...structuredClone(c), provider: "other" }));
  assert.equal(index.view({ ...initial, group: "device" }).length, 1);
  assert.equal(index.view(initial).total, 4);
});

test("power transitions follow the subscription cursor and report lost changes", () => {
  const b = new Book(true),
    stream = new Stream(b);
  const page = {
    version: 1,
    body: {
      run: batch().stamp.run,
      cursor: 1,
      lost: 0,
      skipped: 0,
      dropped: 0,
      mono_us: batch().stamp.mono_us,
      providers: [],
      frames: [{ catalog: catalog(), batch: batch() }],
      lost_changes: 2,
      changes: [
        {
          cursor: 1,
          device: "fixture",
          from: "D3",
          to: "D0",
          utc_us: batch().stamp.utc_us,
        },
      ],
    },
  };
  stream.consume(page, 0);
  assert.ok(b.events.some((e) => e.detail === "fixture · D3 → D0"));
  assert.equal(stream.lostChanges, 2);
  assert.throws(() =>
    stream.consume({ ...page, body: { ...page.body, frames: [] } }, 0),
  );
});

test("history compares full definitions and clock domains across runs", () => {
  const book = new Book(),
    wire = new Sentinel(book);
  wire.catalog(catalog());
  wire.batch(batch());
  const s = book.channels.get(key),
    older = batch();
  older.stamp.run = "another-run";
  const different = catalog();
  different.metrics[0].description = "Different measurement definition";
  const output = historical(
    {
      truncated: false,
      epochs: [
        { catalog: catalog(), batches: [older] },
        { catalog: different, batches: [batch()] },
      ],
    },
    s,
  );
  assert.deepEqual(output.points, []);
  assert.match(output.message, /excluded/);
});

test("an unsampled replacement cannot bind ordinary History to an Echo reply", () => {
  const book = new Book(true);
  const wire = new Sentinel(book);
  wire.catalog(catalog());
  wire.batch(batch());
  const old = book.channels.get(key);
  const page = {
    truncated: false,
    epochs: [{ catalog: catalog(), batches: [batch()] }],
  };
  // A sampled lane is valid for offline replay, but not for another live run.
  assert.equal(historical(page, old).points.length, 1);
  assert.deepEqual(historical(page, old, "next").points, []);
  assert.deepEqual(historical(page, old, "").points, []);
  wire.catalog({ ...catalog(), generation: 2 });
  const fresh = book.channels.get(key);
  assert.equal(fresh.latest, undefined);
  assert.deepEqual(historical(page, old).points, []);
  assert.deepEqual(historical(page, fresh).points, []);
  assert.deepEqual(historical(page, fresh, "next").points, []);
  assert.deepEqual(historical(page, fresh, "r").points, []);
  const explicit = priorLanes(page, fresh, "next");
  assert.equal(explicit.get(JSON.stringify(["b", "r"])).points.length, 1);

  const next = { ...batch(), generation: 2 };
  next.stamp.run = "next";
  wire.batch(next);
  const other = structuredClone(next);
  other.stamp.boot = "different-boot";
  const c = { ...catalog(), generation: 2 };
  page.epochs.unshift({ catalog: c, batches: [next] });
  page.epochs.push({ catalog: c, batches: [other] });
  const points = historical(page, fresh, "next").points;
  assert.deepEqual(points.map((p) => p.raw.stamp), [next.stamp]);
  const unbound = structuredClone(fresh);
  delete unbound.latest.raw.stamp.boot;
  assert.deepEqual(historical(page, unbound, "next").points, []);
});

test("history requests track pinned definitions and clocks, not catalog traffic", () => {
  const book = new Book(true);
  const wire = new Sentinel(book);
  wire.catalog(catalog());
  const pins = () => [book.channels.get(key)];
  const current = () => historyKey(pins(), "r", false);
  const waiting = current();
  const prior = historyKey(pins(), "r", true);
  wire.batch(batch());
  const bound = current();
  assert.notEqual(bound, waiting);
  assert.notEqual(bound, prior);
  assert.equal(historyKey(pins(), "r", true), prior);
  wire.catalog({ ...catalog(), provider: "unrelated" });
  wire.batch(batch(2, [sample("id0", { Gauge: 91 })]));
  assert.equal(current(), bound);
  assert.notEqual(historyKey(pins(), "another-run", false), bound);
  assert.notEqual(historyKey([undefined], "r", false), bound);
  const replacement = { ...catalog(), generation: 2 };
  replacement.metrics[0].original_id = "other";
  wire.catalog(replacement);
  wire.batch({ ...batch(3), generation: 2 });
  assert.notEqual(current(), bound);
  assert.notEqual(historyKey(pins(), "r", true), prior);
});

test("Available replays only its original Phase 1 RAM epoch after restart", () => {
  const provider = "phase1.sentinel";
  const key = keyOf(provider, "free");
  function memory(start, generation, value) {
    const boot = "phase1.1200";
    const run = boot + "." + start;
    const c = { ...catalog(), provider, generation, provider_version: "fusion-" + start };
    c.devices[0] = {
      local_id: "ram", label: "RAM " + start, state: "Available", kind: "Sensor",
      anchor: { Boot: { boot, key: run + ".ram" } },
    };
    Object.assign(c.metrics[0], {
      id: "free", original_id: "free", name: "Available",
      description: "Available at " + start, device: "ram",
      unit: "MiB", original_unit: "MiB", source: "GlobalMemoryStatusEx",
      semantics: "phase1.free", taxonomy: "phase1.signal",
      verification: "Observed", class: "Unspecified",
    });
    const b = batch(37, [sample("free", { Gauge: value })]);
    Object.assign(b, { provider, generation, provider_version: c.provider_version });
    Object.assign(b.stamp, { boot, run });
    return { catalog: c, batches: [b] };
  }
  function open(epoch) {
    const book = new Book(true);
    const wire = new Sentinel(book);
    wire.catalog(epoch.catalog);
    wire.batch(epoch.batches[0]);
    return book.channels.get(key);
  }
  const old = memory(2000, 7, 12026.125);
  const current = memory(3000, 1, 2048);
  const original = open(old);
  const before = sampleDetails(original, original.latest);
  const pin = open(current);
  const live = structuredClone(pin);
  const page = { epochs: [old, current], truncated: false };
  const active = pin.latest.run;
  assert.deepEqual(historical(page, pin, active).points.map((p) => p.number), [2048]);
  const sessions = priorLanes(page, pin, active);
  const clock = JSON.stringify(["phase1.1200", "phase1.1200.2000"]);
  assert.deepEqual([...sessions.keys()], [clock]);
  const [point] = sessions.get(clock).points;
  assert.equal(point.number, 12026.125);
  assert.equal(recordedSeries(point).label, "RAM 2000");
  assert.deepEqual(sampleDetails(pin, point), before);
  assert.deepEqual(pin, live);
  assert.notDeepEqual(sampleDetails(pin, pin.latest).device, before.device);

  for (const change of [
    (c) => (c.devices[0].anchor.Boot.key = active + ".ram"),
    (c) => (c.devices[0].anchor.Boot.boot = "phase1.9999"),
    (c) => (c.devices[0].kind = "Memory"),
    (c) => (c.metrics[0].original_id = "total"),
    (c) => (c.metrics[0].unit = "bytes"),
    (c) => (c.metrics[0].source = "other"),
  ]) {
    const bad = structuredClone(old);
    change(bad.catalog);
    const excluded = priorLanes({ ...page, epochs: [bad] }, pin, active);
    assert.deepEqual(excluded.get(clock).points, []);
  }
});

test("a prior Dashboard session binds both clocks and never borrows a live sample", () => {
  const book = new Book(true);
  const wire = new Sentinel(book);
  wire.catalog(catalog());
  const now = batch(1, [sample("id0", { Gauge: 98 })]);
  wire.batch(now);
  const lane = book.channels.get(key);
  const saved = structuredClone(lane);
  const earlier = batch(1, [sample("id0", { Gauge: 12.125 })]);
  earlier.stamp.run = "old";
  const other = structuredClone(earlier);
  other.stamp.boot = "other-boot";
  other.samples[0].value.Gauge = 45;
  const denied = batch(2, [sample("id0", null, "Denied")]);
  denied.stamp.run = "old";
  denied.generation = 2;
  const page = {
    truncated: false,
    epochs: [
      { catalog: catalog(), batches: [earlier] },
      { catalog: catalog(), batches: [other] },
      { catalog: { ...catalog(), generation: 2 }, batches: [denied] },
      { catalog: catalog(), batches: [now] },
    ],
  };
  const sessions = priorLanes(page, lane, "r");
  assert.equal(sessions.size, 2);
  assert.equal(sessions.get(""), undefined);
  assert.equal(sessions.get(JSON.stringify(["b", "r"])), undefined);
  const old = sessions.get(JSON.stringify(["b", "old"]));
  assert.deepEqual(
    old.points.map((p) => [p.us, p.number, p.quality, p.gap]),
    [
      [999900, 12.125, "Good", true],
      [1999900, null, "Denied", true],
    ],
  );
  const evidence = sampleDetails(lane, old.points[1]);
  assert.deepEqual(evidence.stamp, denied.stamp);
  assert.deepEqual(evidence.sample, denied.samples[0]);
  assert.equal(evidence.descriptor.original_id, "sensor0");
  assert.equal(evidence.generation, 2);
  assert.equal(evidence.gap, false);
  assert.equal(evidence.sequence, 2);
  const previous = sessions.get(JSON.stringify(["other-boot", "old"]));
  assert.equal(previous.points[0].number, 45);
  assert.deepEqual(lane, saved);
  assert.deepEqual(sampleDetails(lane, lane.latest).sample, now.samples[0]);
  assert.deepEqual(historical(page, lane).points.map((p) => p.number), [98]);
});

test("prior Echo replay rejects incomplete pages, mixed epochs and identity changes", () => {
  const book = new Book();
  const wire = new Sentinel(book);
  wire.catalog(catalog());
  wire.batch(batch());
  const lane = book.channels.get(key);
  const b = batch();
  b.stamp.run = "previous";
  const epoch = { catalog: catalog(), batches: [b] };
  const page = { truncated: false, epochs: [epoch] };
  const read = (epochs) => priorLanes({ truncated: false, epochs }, lane, "r");
  assert.throws(() => priorLanes(page, lane, ""));
  assert.throws(() => priorLanes({ ...page, truncated: true }, lane, "r"));
  assert.throws(() => read([{ ...epoch, batches: [b, batch(2)] }]));
  assert.throws(() => read([epoch, epoch]));
  assert.equal(read([]).size, 0);
  for (const change of [
    (c) => (c.devices[0].anchor.Persistent = "replacement"),
    (c) => (c.provider_version = "2"),
    (c) => (c.metrics[0].original_id = "unrelated"),
    (c) => (c.metrics[0].unit = "kW"),
  ]) {
    const replacement = structuredClone(epoch);
    change(replacement.catalog);
    replacement.batches[0].provider_version = replacement.catalog.provider_version;
    const result = read([replacement]).get(JSON.stringify(["b", "previous"]));
    assert.deepEqual(result.points, []);
    assert.match(result.message, /excluded/);
  }
});

test("recorded Dashboard point matches a prior Echo session after the live run changes", async () => {
  const { readFile } = await import("node:fs/promises");
  const url = new URL(
    "../crates/sentinel/tests/fixtures/psapi-process-count.json",
    import.meta.url,
  );
  const { catalog: c, batches } = JSON.parse(await readFile(url, "utf8")).body;
  const book = new Book(true);
  const wire = new Sentinel(book);
  const id = keyOf(c.provider, "ProcessCount");
  wire.catalog(c);
  wire.batch(batches[0]);
  const first = book.channels.get(id);
  const before = sampleDetails(first, first.latest);
  const next = structuredClone(batches[0]);
  next.stamp.run = "different-run";
  wire.batch(next);
  const current = book.channels.get(id);
  const page = { truncated: false, epochs: [{ catalog: c, batches }] };
  assert.deepEqual(historical(page, current).points, []);
  const sessions = priorLanes(page, current, next.stamp.run);
  const { boot, run } = before.stamp;
  const old = sessions.get(JSON.stringify([boot, run]));
  assert.equal(old.points.length, batches.length);
  assert.deepEqual(sampleDetails(current, old.points[0]), before);
  assert.equal(current.latest.run, next.stamp.run);
});

test("dashboard compatibility cannot collapse two v1 provider identities", () => {
  assert.equal(nativeKey("busy"), JSON.stringify(["Phase 1", "busy"]));
  assert.equal(keyOf("phase1.sentinel", "busy"), nativeKey("busy"));
  assert.notEqual(keyOf("Phase 1", "busy"), nativeKey("busy"));
});

test("visible Explorer catches up on retained pages without extra polls or unbounded reads", async () => {
  const session = new Session();
  session.live.snapshot = { observation: {}, paused: false };
  session.active = true;
  const seen = [];
  const original = globalThis.window;
  let end = 3,
    hide = false;
  try {
    globalThis.window = {
      __TAURI_INTERNALS__: {
        invoke: async (name, req) => {
          seen.push([name, req.after]);
          const seq = req.after + 1;
          if (hide) session.active = false;
          return {
            version: 1,
            body: {
              run: "r",
              cursor: seq,
              more: seq < end,
              mono_us: seq * 1e6,
              lost: 0,
              skipped: 0,
              dropped: 0,
              providers: [],
              frames: [
                { catalog: req.after ? null : catalog(), batch: batch(seq) },
              ],
            },
          };
        },
      },
    };
    await Promise.all([session.pull(), session.pull()]);
    assert.deepEqual(seen, [
      ["telemetry", 0],
      ["telemetry", 1],
      ["telemetry", 2],
    ]);
    assert.equal(session.stream.request().after, 3);
    end = 20;
    await session.pull();
    assert.equal(session.stream.request().after, 9);
    assert.equal(seen.length, 9);
    hide = true;
    await session.pull();
    assert.equal(session.stream.request().after, 9);
    await session.pull();
    assert.equal(seen.length, 10);
    assert.equal(session.pending, false);
    assert.equal(session.error, "");
    const broken = {
      version: 1,
      body: {
        run: "r",
        cursor: 9,
        more: true,
        mono_us: 1e7,
        lost: 0,
        dropped: 0,
        skipped: 0,
        providers: [],
        frames: [],
      },
    };
    assert.throws(() => session.stream.consume(broken, 0));
  } finally {
    if (original === undefined) delete globalThis.window;
    else globalThis.window = original;
  }
});

import {
  comparableTapes,
  frameRecording,
  readSequence,
} from "./explorer/frames.ts";

function frameTape(run) {
  const item = tape([batch()]);
  item.body.id = run;
  item.body.catalog.provider = "graphics.presentmon";
  item.body.batches[0].provider = "graphics.presentmon";
  item.body.batches[0].stamp.run = run;
  return item;
}

async function wireSequence(...items) {
  const parts = [Uint8Array.of(items.length)];
  for (const item of items) {
    const bytes = new TextEncoder().encode(JSON.stringify(item));
    const hash = await crypto.subtle.digest("SHA-256", bytes);
    const digest = Buffer.from(hash).toString("hex");
    const header = new Uint8Array(100);
    header.set(new TextEncoder().encode(item.body.id + digest));
    new DataView(header.buffer).setUint32(96, bytes.length, true);
    parts.push(header, bytes);
  }
  return new Blob(parts).arrayBuffer();
}

test("ordered frame replies stay grouped and detached SDK tapes remain inspection only", async () => {
  const a = frameTape("a".repeat(32)),
    b = frameTape("b".repeat(32));
  const input = await wireSequence(b, a);
  const signal = new AbortController().signal;
  const pair = await readSequence(input, signal);
  assert.deepEqual(
    pair.map((x) => x.id),
    [b.body.id, a.body.id],
  );
  assert.equal(comparableTapes(pair), true);
  assert.equal(comparableTapes([...pair].reverse()), false);
  const other = await readSequence(input, signal);
  assert.equal(comparableTapes([pair[0], other[1]]), false);
  const single = await readSequence(await wireSequence(a), signal);
  assert.equal(single.length, 1);
  assert.equal(comparableTapes(single), false);
  const detached = await parse([{ ...b, sequence: { verified: true } }]);
  assert.equal(frameRecording(detached.book), true);
  assert.equal(comparableTapes([detached, pair[1]]), false);
  const ordinary = await parse([tape([batch()])]);
  assert.equal(comparableTapes([ordinary, ordinary]), true);
});

test("invalid second run, truncation, trailers, tampering and abort reject the whole frame reply", async () => {
  const a = frameTape("a".repeat(32)),
    b = frameTape("b".repeat(32));
  const good = await wireSequence(a, b);
  const damaged = good.slice(0);
  new Uint8Array(damaged)[damaged.byteLength - 1] ^= 1;
  const wrong = frameTape(b.body.id);
  wrong.body.batches[0].stamp.run = a.body.id;
  const provider = frameTape(b.body.id);
  provider.body.catalog.provider = provider.body.batches[0].provider =
    "fixture";
  const tooBig = good.slice(0);
  new DataView(tooBig).setUint32(97, fileLimit + 1, true);
  for (const bad of [
    damaged,
    tooBig,
    good.slice(0, -1),
    good.slice(0, 12),
    new ArrayBuffer(0),
    await new Blob([good, "!"]).arrayBuffer(),
    await wireSequence(a, a),
    await wireSequence(a, wrong),
    await wireSequence(a, provider),
    await wireSequence(a, b, b),
  ]) {
    await assert.rejects(readSequence(bad, new AbortController().signal));
  }
  const abort = new AbortController();
  const pending = readSequence(good, abort.signal);
  abort.abort();
  await assert.rejects(pending, { name: "AbortError" });
});

test("River never races the overview's awaited telemetry page or samples a replay", async () => {
  const session = new Session();
  const original = globalThis.window;
  const after = [];
  let release;
  globalThis.window = {
    __TAURI_INTERNALS__: {
      invoke: async (name, request) => {
        assert.equal(name, "telemetry");
        after.push(request.after);
        const seq = request.after + 1;
        return {
          version: 1,
          body: {
            run: "r",
            cursor: seq,
            more: false,
            mono_us: seq * 1e6,
            lost: 0,
            skipped: 0,
            dropped: 0,
            providers: [],
            frames: [
              { catalog: seq === 1 ? catalog() : null, batch: batch(seq) },
            ],
          },
        };
      },
    },
  };
  const stop = session.watchOverview();
  try {
    for (const seq of [1, 2, 3]) {
      if (seq === 2) release = session.start();
      if (seq === 3) {
        release();
        release = undefined;
      }
      session.ingest({
        ...snapshot(seq),
        observation: { profile: "Graphics" },
      });
      assert.equal(session.pending, false);
      await session.pull();
      assert.equal(session.stream.request().after, seq);
      assert.deepEqual(
        after,
        Array.from({ length: seq }, (_, i) => i),
      );
    }
    session.book = new Book(false);
    await session.pull();
    assert.deepEqual(after, [0, 1, 2]);
  } finally {
    release?.();
    stop();
    globalThis.window = original;
  }
});
