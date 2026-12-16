import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { runInNewContext } from "node:vm";

// Exercise the reader inside the hosted-only smoke script. No document,
// invoke bridge, telemetry service or native commands in these tests.
const audit = runInNewContext(
  readFileSync(new URL("../probe/emberwild_hosted.js", import.meta.url), "utf8"),
  {},
  { timeout: 1000 },
);
const first = { run: 50, boot: 10 };
function sample(seq, generation, gap) {
  const utc = 5000 + seq * 1000;
  const metric = { name: "Memory", source: "test", device: "ram", unit: "%" };
  const catalog = {
    provider: "phase1.sentinel",
    provider_version: "1",
    generation,
    metrics: [{ id: "memory", class: "Derived", ...metric }],
  };
  const point = {
    run: 50, utc, seq, gap,
    metric: { ...metric, quality: "Derived", value: 41.5 },
  };
  const batch = {
    provider: catalog.provider,
    provider_version: "1",
    generation,
    sequence: seq,
    gap,
    stamp: {
      utc_us: utc * 1000,
      mono_us: seq * 1000000,
      boot: "phase1.10",
      run: "phase1.10.50",
    },
    samples: [{
      id: "memory", value: { Gauge: 41.5 }, quality: "Good",
      age_us: 0, interval_us: seq === 1 ? 0 : 1000000,
    }],
  };
  return { point, batch, epoch: { catalog, batches: [batch] } };
}

test("recording evidence separates stream starts from interval and clock gaps", () => {
  const start = sample(1, 1, true);
  const next = sample(2, 2, true);
  const after = sample(3, 2, true);
  after.batch.samples[0].interval_us = 2400000;
  after.batch.stamp.mono_us += 1400000;
  const rows = [start, next, after];
  const epochs = rows.map((x) => x.epoch);
  const points = rows.map((x) => x.point);
  assert.deepEqual(
    [...audit(first, points, epochs)],
    [3, 3, 1, 1, 1, 1, 0, 0, 0, 2400],
  );
  // A page can begin in the middle of a run. Missing predecessors
  // stay unknown, even when the first returned point has a marker.
  assert.deepEqual(
    [...audit(first, [next.point], [next.epoch])],
    [1, 1, 0, 0, 0, 0, 1, 1, 0, 1000],
  );
  assert.deepEqual(
    [...audit(first, [next.point], epochs.slice(0, 2))],
    [1, 1, 0, 1, 0, 0, 0, 0, 0, 1000],
  );
  const unexplained = sample(2, 1, true);
  assert.equal(audit(first, [unexplained.point], [start.epoch, unexplained.epoch])[7], 1);
});

test("recording evidence rejects changes to identity, quality, timing or gauge", () => {
  for (const corrupt of [
    (x) => x.batch.stamp.boot = "phase1.11",
    (x) => x.batch.stamp.run += ".invalid",
    (x) => x.batch.stamp.utc_us++,
    (x) => x.batch.generation++,
    (x) => x.batch.samples[0].age_us++,
    (x) => x.point.metric.unit = "MiB",
    (x) => x.point.metric.source = "other",
    (x) => x.point.metric.device = "different",
    (x) => x.point.metric.value = 41,
    (x) => x.point.metric.quality = "Measured",
    (x) => x.point.gap = false,
  ]) {
    const x = sample(1, 1, true);
    corrupt(x);
    assert.throws(() => audit(first, [x.point], [x.epoch]), /Core series mismatch/);
  }
  const x = sample(1, 1, true);
  assert.throws(() => audit(first, [x.point], [x.epoch, x.epoch]));
  x.batch.samples[0].quality = x.point.metric.quality = "Stale";
  x.batch.samples[0].value = x.point.metric.value = null;
  assert.equal(audit(first, [x.point], [x.epoch])[8], 1);
});
