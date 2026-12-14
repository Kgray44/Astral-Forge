// Exercise Explorer's owning file reader. Read reviewed staged code and pinned recordings only.
import { strict as assert } from "node:assert";
import { createHash } from "node:crypto";
import { open } from "node:fs/promises";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const [stage, firstLight, phase1] = process.argv.slice(2);
if (!stage || !!firstLight !== !!phase1 || process.argv.length > 5) {
  throw new Error("Expected a trusted stage and optionally both private paths");
}
const moduleAt = (name) =>
  import(pathToFileURL(join(stage, "ui", "explorer", name + ".ts")).href);
const { readRecording, fileLimit } = await moduleAt("recordings");
const { keyOf, nativeKey } = await moduleAt("model");

async function load(path, hash) {
  const file = await open(path, "r");
  try {
    const stat = await file.stat();
    assert(stat.isFile() && stat.size > 0 && stat.size <= fileLimit);
    const bytes = Buffer.alloc(stat.size);
    const { bytesRead } = await file.read(bytes);
    assert.equal(bytesRead, stat.size);
    if (hash)
      assert.equal(createHash("sha256").update(bytes).digest("hex"), hash);
    const { book, format } = await readRecording(
      new Blob([bytes]),
      new AbortController().signal,
    );
    return { book, format, text: bytes.toString("utf8") };
  } finally {
    await file.close();
  }
}

async function checkTape(path) {
  const { book, format, text } = await load(join(stage, "crates", path));
  assert.equal(format, "Sentinel v1 tape");
  assert.equal(book.complete, true);
  const { catalog, batches } = JSON.parse(text).body;
  const counts = new Map();
  assert.equal(book.channels.size, catalog.metrics.length);
  for (const m of catalog.metrics) {
    const channel = book.channels.get(keyOf(catalog.provider, m.id));
    assert.deepEqual(channel.raw.descriptor, m);
    assert.equal(channel.verification, m.verification);
    counts.set(m.id, 0);
  }
  for (const { samples, stamp, sequence, gap } of batches) {
    for (const sample of samples) {
      const i = counts.get(sample.id);
      const channel = book.channels.get(keyOf(catalog.provider, sample.id));
      const point = channel.points[i];
      assert.deepEqual(point.raw, { sample, stamp, sequence, gap });
      assert.equal(point.us, stamp.utc_us - sample.age_us);
      assert.equal(point.quality, sample.quality);
      if (sample.value === null) assert.equal(point.number, null);
      if (sample.value?.Gauge != null)
        assert.equal(point.number, sample.value.Gauge);
      counts.set(sample.id, i + 1);
    }
  }
  for (const s of book.channels.values())
    assert.equal(s.points.length, counts.get(s.id));
  console.log(
    format,
    catalog.provider,
    [...counts.values()].reduce((a, b) => a + b, 0),
  );
}

async function checkPrivate() {
  const lab = await load(
    firstLight,
    "b7d0e9c1731b5cbd4736e7359cacb562bbecea6e9eb6150be59f6308d1859640",
  );
  assert.equal(lab.format, "First Light");
  assert.equal(lab.book.complete, true);
  assert.equal(lab.book.trials.filter((t) => t.result).length, 33);
  assert.equal(
    lab.book.channels.get(keyOf("First Light", "zone")).name,
    "Unmapped zone",
  );
  const { book, format, text } = await load(
    phase1,
    "7bb3c2d1992f4e6ce0699b569b6de4b3179cba27c1214ee832cc0d06307ade6c",
  );
  assert.equal(format, "Phase 1");
  const rows = text
    .trim()
    .split(/\r?\n/)
    .map((line) => JSON.parse(line));
  assert.equal(rows.length, 6);
  assert.equal(book.channels.size, 54);
  const { bridge } = await import(
    pathToFileURL(join(stage, "ui", "port.mjs")).href
  );
  const port = bridge(String(rows[0].boot));
  let missing = 0;
  for (const [i, row] of rows.entries()) {
    assert.equal(Object.keys(row.metrics).length, 54);
    assert(port.update({ latest: row }, "Live", false, i));
    const view = port.source.read();
    assert.equal(view.network.status, i === 0 ? "pending" : "available");
    for (const k of ["npu", "igpu", "cooling"])
      assert.equal(view[k].status, "unsupported");
    assert.equal(view.memory.status, "available");
    assert.equal(
      view.cpu.activity,
      i === 0 ? undefined : row.metrics.busy.value / 100,
    );
    for (const [id, metric] of Object.entries(row.metrics)) {
      const s = book.channels.get(nativeKey(id));
      assert.equal(s.points.length, rows.length);
      const point = s.points[i];
      assert.deepEqual(point.raw.metric, metric);
      assert.equal(point.gap, row.gap);
      assert.equal(point.us, row.utc * 1000);
      assert.equal(point.mono, row.mono * 1000);
      assert.equal(point.seq, row.seq);
      assert.equal(point.quality, metric.quality);
      assert.equal(point.number, metric.value);
      missing += Number(point.number === null);
    }
  }
  for (const [i, state] of ["Paused", "Stale", "Live"].entries()) {
    assert(
      port.update({ latest: rows.at(-1) }, state, i === 2, rows.length + i),
    );
    const view = port.source.read();
    assert.equal(view.telemetry.status, ["paused", "stale", "disconnected"][i]);
    for (const k of ["cpu", "memory", "gpu"])
      assert.equal(view[k].activity, undefined);
  }
  assert.equal(missing, 49);
  assert.equal(rows.filter((row) => row.gap).length, 1);
  console.log(
    "First Light 33 cases, native 324 observations, 49 nulls, 1 source gap",
  );
}

for (const path of [
  "sentinel/tests/fixtures/psapi-process-count.json",
  "gpu/src/radeon.json",
  "etw/fixtures/memory-info.json",
])
  await checkTape(path);
if (firstLight) {
  // Do not print private assertion values, input content or paths on failure.
  try {
    await checkPrivate();
  } catch {
    console.error(
      "Private recording identity, completeness or replay mismatch",
    );
    process.exitCode = 1;
  }
}
