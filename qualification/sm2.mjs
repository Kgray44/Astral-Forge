// Offline AERO evidence only. Do not open hardware or emit raw catalogs, clocks or task IDs.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { open } from "node:fs/promises";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const digest = "a9f7aebd9ae783cc9dd1db394b38872164f8dca3008a16c2ef0e97a082705073";
const group = "f0000501.0";
const targets = [
  ["01000000", "CPU (Tctl/Tdie)", "cpu.temperature.tctl_tdie.report"],
  ["01000004", "CPU Core", "vendor.temperature"],
  ["01000005", "CPU SOC", "cpu.temperature.soc.report"],
  ["01000008", "CPU CCD1 (Tdie)", "cpu.temperature.ccd_tdie.report"],
];

async function check(stage, path) {
  const file = await open(path, "r");
  let raw;
  try {
    const info = await file.stat();
    assert(info.isFile() && info.size === 1143268);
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
    if (prior != null) assert.equal(poll - prior, 2000000);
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
}

check(...process.argv.slice(2)).catch((err) => {
  console.error("SM2 replay refused.", err.stack?.match(/sm2\.mjs:\d+/)?.[0]);
  process.exitCode = 1;
});
