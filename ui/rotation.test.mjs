import test from "node:test";
import assert from "node:assert/strict";
import { Book, MAX_SERIES, current, keyOf, nativeChannel } from "./explorer/model.ts";
import { Monitor, interfaceSeriesCount, self } from "./explorer/performance.ts";
import { Sentinel } from "./explorer/sentinel.ts";
import { Stream, historical } from "./explorer/stream.ts";

const provider = "windows.network";
const key = keyOf(provider, "a");

function catalog(generation, ids, name = provider) {
  return {
    provider: name,
    provider_version: "1",
    generation,
    modes: ["Poll"],
    privileges: {},
    dependencies: {},
    conflicts: [],
    devices: [{
      local_id: "net",
      kind: "Network",
      label: "Fixture adapter",
      state: "Available",
      anchor: { Persistent: "fixture-adapter" },
    }],
    metrics: ids.map((id) => ({
      id,
      original_id: id,
      name: id,
      device: "net",
      taxonomy: "network",
      description: "Synthetic gauge",
      semantics: "Instantaneous",
      kind: "Gauge",
      unit: "B/s",
      original_unit: "B/s",
      source: "fixture",
      class: "Synthetic",
      state: "Available",
      verification: "Synthetic",
      cadence: { min_us: 1, default_us: 1e6, max_us: 5e6, stale_us: 3e6 },
    })),
  };
}

function batch(c, id, sequence = 1) {
  const us = (c.generation * 10 + sequence) * 1e6;
  return {
    provider: c.provider,
    provider_version: c.provider_version,
    generation: c.generation,
    sequence,
    stamp: { run: "r", boot: "b", mono_us: us, utc_us: us },
    gap: false,
    samples: [{
      id,
      quality: "Good",
      value: { Gauge: c.generation },
      uncertainty: null,
      interval_us: 1e6,
      age_us: 10,
    }],
  };
}

test("live generation churn evicts retired rows and pins resume with fresh samples", () => {
  const b = new Book(true, 2), wire = new Sentinel(b);
  const other = catalog(1, ["a"], "other");
  wire.catalog(other);
  wire.batch(batch(other, "a"));
  const sibling = b.channels.get(keyOf("other", "a"));
  b.watch([key]);
  const first = catalog(1, ["a"]);
  wire.catalog(first);
  wire.batch(batch(first, "a"));
  const old = b.channels.get(key), points = old.points;
  assert.equal(points.length, 1);

  for (let i = 2; i <= 300; i++) {
    const next = catalog(i, ["slot-" + i]);
    wire.catalog(next);
    wire.batch(batch(next, next.metrics[0].id));
    assert.equal(b.channels.size, 2);
    assert.equal(b.channels.has(key), false);
  }
  assert.equal(b.channels.get(sibling.key), sibling);
  assert.equal(sibling.latest.number, 1);
  assert.equal(old.state, "Retired");
  assert.equal(old.latest, undefined);
  assert.equal(old.received, undefined);
  assert.equal(old.age, undefined);
  assert.equal(points.length, 0);
  assert.equal(current(old, true, 0, "Live").value, "—");
  assert.equal(b.events.length, 256);
  assert.ok(b.events.some((e) => e.title === "Series retired"));
  assert.ok(!b.events.some((e) => e.title === "Sensor gone"));

  const back = catalog(301, ["a"]);
  wire.catalog(back);
  const fresh = b.channels.get(key);
  assert.equal(fresh.latest, undefined);
  assert.deepEqual(fresh.points, []);
  assert.throws(() => wire.batch(batch(first, "a", 2)));
  wire.batch(batch(back, "a"));
  assert.deepEqual(fresh.points.map((p) => p.number), [301]);
});

test("an empty replacement frees Gone rows without evicting legacy dashboard keys", () => {
  const b = new Book(true, 2), wire = new Sentinel(b);
  const legacy = b.describe(nativeChannel("a", {
    name: "Load", device: "cpu", source: "PDH", unit: "%", quality: "Measured",
  }, { cpu: "CPU", version: 1 }));
  const c = catalog(1, ["a"], "Phase 1");
  c.metrics[0].state = "Gone";
  wire.catalog(c);
  wire.catalog(catalog(2, [], "Phase 1"));
  assert.equal(b.channels.size, 1);
  assert.equal(b.channels.get(legacy.key), legacy);
  assert.equal(legacy.state, "Available");
  assert.ok(!b.channels.has(keyOf("Phase 1", "a")));
});

test("rejected catalog replacements leave the live generation and cursor intact", () => {
  const b = new Book(true, 1), stream = new Stream(b);
  const wire = stream.wire, c = catalog(1, ["a"]);
  wire.catalog(c);
  b.watch([key]);
  wire.batch(batch(c, "a"));
  const row = b.channels.get(key), revision = b.revision;
  const before = stream.request();
  assert.throws(() => wire.catalog(catalog(2, ["b", "c"])), /Catalog limit/);
  assert.throws(() => wire.catalog(catalog(2, ["b", "b"])));
  assert.throws(() => wire.catalog(catalog(1, ["b"])));
  assert.equal(b.revision, revision);
  assert.deepEqual(stream.request(), before);
  assert.equal(b.channels.get(key), row);
  assert.equal(row.latest.number, 1);
  wire.batch(batch(c, "a", 2));
  assert.equal(row.points.length, 2);
});

test("sparse batches age skipped IDs, replacement and run reset clear live references", () => {
  const b = new Book(true, 2), stream = new Stream(b);
  b.watch([key]);
  function send(cursor, c, id, sequence, discover) {
    const frame = batch(c, id, sequence);
    stream.consume({
      version: 1,
      body: {
        run: "r", cursor, mono_us: frame.stamp.mono_us,
        lost: 0, skipped: 0, dropped: 0, providers: [],
        frames: [{ catalog: discover ? c : null, batch: frame }],
      },
    }, 0);
  }
  const first = catalog(1, ["a", "b"]);
  send(1, first, "a", 1, true);
  const held = b.channels.get(key), received = held.received;
  send(2, first, "b", 2, false);
  assert.equal(b.channels.get(key), held);
  assert.equal(held.received, received);
  assert.equal(current(held, true, received + 3000, "Live").quality, "Stale");
  const replacement = catalog(2, ["a", "c"]);
  replacement.devices[0].anchor.Persistent = "replacement";
  send(3, replacement, "c", 1, true);
  const fresh = b.channels.get(key);
  assert.notEqual(held, fresh);
  assert.equal(held.latest, undefined);
  assert.deepEqual(held.points, []);
  assert.equal(fresh.latest, undefined);
  send(4, replacement, "a", 2, false);
  assert.equal(fresh.points[0].number, 2);
  assert.deepEqual(stream.request(), { run: "r", after: 4, known: { [provider]: 2 } });
  stream.reset();
  assert.equal(b.channels.size, 0);
  assert.equal(fresh.latest, undefined);
  assert.deepEqual(fresh.points, []);
  assert.ok(b.watched.has(key));
});

test("the UI reservation coexists with 8,192 native descriptors without expanding their limit", () => {
  const b = new Book(true, MAX_SERIES + interfaceSeriesCount);
  new Monitor(b);
  const stream = new Stream(b);
  const ui = b.channels.get(keyOf(self, "publish"));
  const ids = Array.from({ length: MAX_SERIES }, (_, i) => "id-" + i);
  stream.wire.catalog(catalog(1, ids));
  assert.equal(b.channels.size, b.capacity);
  assert.throws(() => stream.wire.catalog(catalog(1, ["extra"], "other")), /Catalog limit/);
  stream.wire.catalog(catalog(2, ["a"]));
  assert.equal(b.channels.size, interfaceSeriesCount + 1);
  stream.reset();
  assert.equal(b.channels.size, interfaceSeriesCount);
  assert.equal(b.channels.get(ui.key), ui);
});

test("recordings retain retired rows and Echo can replay their matching epoch", () => {
  const b = new Book(), wire = new Sentinel(b);
  const first = catalog(1, ["a"]), sample = batch(first, "a");
  wire.catalog(first);
  wire.batch(sample);
  wire.catalog(catalog(2, ["b"]));
  const archived = b.channels.get(key);
  assert.equal(archived.state, "Retired");
  assert.equal(archived.latest.number, 1);
  assert.equal(archived.points.length, 1);
  const result = historical({
    truncated: false,
    epochs: [{ catalog: first, batches: [sample] }],
  }, archived);
  assert.deepEqual(result.points.map((p) => [p.number, p.gap]), [[1, true]]);
  assert.equal(archived.points[0].gap, false);
});
