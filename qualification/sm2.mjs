// Offline AERO evidence only. Do not open hardware or emit raw catalogs, clocks or task IDs.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { open } from "node:fs/promises";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const first = "a9f7aebd9ae783cc9dd1db394b38872164f8dca3008a16c2ef0e97a082705073";
const second = "7ab167870e0eb1d306209d2c64210c3381221bb46e42c346c3f09e5fde1861a1";
const group = "f0000501.0";
const targets = [
  ["01000000", "CPU (Tctl/Tdie)", "cpu.temperature.tctl_tdie.report"],
  ["01000004", "CPU Core", "vendor.temperature"],
  ["01000005", "CPU SOC", "cpu.temperature.soc.report"],
  ["01000008", "CPU CCD1 (Tdie)", "cpu.temperature.ccd_tdie.report"],
];

async function check(stage, path, digest) {
  const file = await open(path, "r");
  let raw;
  try {
    const info = await file.stat();
    assert(info.isFile() && info.size === (digest === first ? 1143268 : 1147460));
    raw = Buffer.alloc(info.size);
    assert.equal((await file.read(raw)).bytesRead, raw.length);
  } finally {
    await file.close();
  }
  assert.equal(createHash("sha256").update(raw).digest("hex"), digest);
  const at = (prefix, name) =>
    import(pathToFileURL(resolve(stage, prefix, "ui/explorer", name + ".ts")).href);
  const { readRecording } = await at(".", "recordings");
  const { keyOf } = await at(".", "model");
  const { Book, current } = await at("fusion", "model");
  const { Stream } = await at("fusion", "stream");
  const { book } = await readRecording(new Blob([raw]), new AbortController().signal);
  assert.equal(book.complete, true);
  const { version, body } = JSON.parse(raw);
  const { catalog, batches } = body;
  assert.equal(version, 1);
  assert.equal(body.closed, true);
  assert.equal(catalog.provider, "hardware.hwinfo");
  assert.equal(catalog.provider_version, "0.1.0/SM2.1");
  assert.equal(catalog.devices.length, 19);
  assert.equal(catalog.devices.find((d) => d.local_id === group).label,
    "CPU [#0]: AMD Ryzen AI 7 350: Enhanced");
  const metrics = new Map(catalog.metrics.map((m) => [m.id, m]));
  const ids = [...metrics.keys()].filter((id) => id.endsWith(".current"));
  assert.equal(metrics.size, 1396);
  assert.equal(ids.length, 349);
  assert.equal(batches.length, 6);
  const stream = new Stream(new Book(true));
  let prior;
  const ages = [], levels = new Map(), seen = new Map();
  for (const [i, batch] of batches.entries()) {
    const { stamp, samples } = batch;
    assert.equal(batch.gap, i === 0);
    assert.equal(batch.sequence, i + 1);
    assert.equal(stamp.run, batches[0].stamp.run);
    assert.equal(stamp.boot, batches[0].stamp.boot);
    assert.equal(samples.length, i ? ids.length : metrics.size);
    const expected = new Set(i ? ids : metrics.keys());
    const age = samples[0].age_us;
    const poll = stamp.utc_us - age;
    if (prior != null)
      assert.equal(poll - prior, digest === second && i === 3 ? 4000000 : 2000000);
    prior = poll;
    ages.push(age);
    stream.consume({ version, body: {
      run: stamp.run, mono_us: stamp.mono_us, cursor: i + 1,
      lost: 0, dropped: 0, skipped: 0, providers: [],
      frames: [{ catalog: i ? null : catalog, batch }],
    } }, 0);
    for (const s of samples) {
      assert(expected.delete(s.id));
      assert.equal(s.age_us, age);
      assert.equal(s.quality, "Good");
      assert(Number.isFinite(s.value.Gauge));
      const key = keyOf(catalog.provider, s.id);
      const j = seen.get(key) ?? 0;
      const point = book.channels.get(key).points[j];
      assert.deepEqual(point.raw.sample, s);
      assert.deepEqual(point.raw.stamp, stamp);
      assert.deepEqual(stream.wire.book.channels.get(key).latest.raw, point.raw);
      seen.set(key, j + 1);
      if (!levels.has(s.id)) levels.set(s.id, []);
      levels.get(s.id).push(s.value.Gauge);
    }
    assert.equal(expected.size, 0);
  }
  assert.equal(book.samples, 3141);
  for (let i = 0; i < 8; i++) {
    const id = group + ":0100008" + i + ".current";
    const m = metrics.get(id);
    assert.equal(m.name, "Core" + i);
    assert.equal(m.taxonomy, digest === first ? "vendor.temperature" : "cpu.temperature.core.report");
    assert.equal(m.unit, "\u00b0C");
    assert.equal(new Set(levels.get(id)).size, 6);
  }
  const result = [];
  for (const [id, name, taxonomy] of targets) {
    const key = group + ":" + id + ".current";
    const m = metrics.get(key);
    assert.equal(m.device, group);
    assert.equal(m.original_id, id + ".current");
    assert.equal(m.name, name);
    assert.equal(m.taxonomy, taxonomy);
    assert.equal(m.source, "hardware.hwinfo");
    assert.equal(m.class, "Unspecified");
    assert.equal(m.unit, "\u00b0C");
    assert.equal(m.original_unit, m.unit);
    assert.equal(m.cadence.stale_us, 10000000);
    assert(ages.every((n) => n >= 0 && n < m.cadence.stale_us));
    for (const stat of ["minimum", "maximum", "average"])
      assert.equal(levels.get(group + ":" + id + "." + stat).length, 1);
    const channel = stream.wire.book.channels.get(keyOf(catalog.provider, key));
    const expired = current(channel, true, channel.received + 10001, "Live");
    assert.equal(expired.quality, "Stale");
    assert.equal(expired.value, "—");
    const series = levels.get(key);
    result.push({ name, minimum: Math.min(...series), maximum: Math.max(...series),
      unique: new Set(series).size });
  }
  console.log("SM2 recorded replay", { samples: book.samples, polls: ages.length,
    ageMinUs: Math.min(...ages), ageMaxUs: Math.max(...ages), result });
  return { stream, metrics, catalog, batches };
}

async function compare(stage, initial, repeat) {
  const a = await check(stage, initial, first);
  if (!repeat) return;
  const b = await check(stage, repeat, second);
  assert.notEqual(a.stream.run, b.stream.run);
  assert.equal(a.catalog.generation, b.catalog.generation);
  assert.equal(a.catalog.provider_version, b.catalog.provider_version);
  let changed = 0;
  for (const [id, before] of a.metrics) {
    const after = b.metrics.get(id);
    assert(after);
    if (before.taxonomy !== after.taxonomy) {
      assert.notEqual(before.semantics, after.semantics);
      changed++;
    } else assert.equal(before.semantics, after.semantics);
  }
  assert.equal(changed, 176);
  const moduleAt = (name) =>
    import(pathToFileURL(resolve(stage, "fusion/ui/explorer", name + ".ts")).href);
  const { keyOf } = await moduleAt("model");
  const { historical } = await moduleAt("stream");
  const page = { truncated: false, epochs: [{ catalog: a.catalog, batches: a.batches }] };
  const lane = (id) => b.stream.wire.book.channels.get(
    keyOf(b.catalog.provider, group + ":" + id + ".current"),
  );
  const core = historical(page, lane("01000080"));
  assert.equal(core.points.length, 0);
  assert.equal(core.message, "Different device or definition excluded");
  const control = historical(page, lane("01000000"));
  // The two captures have distinct boot-scoped anchors even for the
  // unchanged Tctl/Tdie definition. Never stitch across this boundary.
  assert.notDeepEqual(
    a.catalog.devices.find((d) => d.local_id === group).anchor,
    b.catalog.devices.find((d) => d.local_id === group).anchor,
  );
  assert.equal(control.points.length, 0);
  assert.equal(control.message, "Different device or definition excluded");

  // Isolate the definition check on one anchor. Change the requested
  // metadata in memory only. Neither recorded epoch is modified.
  const id = group + ":01000080.current";
  const old = a.stream.wire.book.channels.get(keyOf(a.catalog.provider, id));
  assert.equal(historical(page, old).points.length, 6);
  const projected = { ...old, raw: { ...old.raw, descriptor: b.metrics.get(id) } };
  const excluded = historical(page, projected);
  assert.equal(excluded.points.length, 0);
  assert.equal(excluded.message, "Different device or definition excluded");
  console.log("Separate anchors and changed Core0 definition excluded. 176 changed definitions.");
}

compare(...process.argv.slice(2)).catch((err) => {
  console.error("SM2 replay refused.", err.stack?.match(/sm2\.mjs:\d+/)?.[0]);
  process.exitCode = 1;
});
