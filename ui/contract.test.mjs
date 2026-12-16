import test from "node:test";
import assert from "node:assert/strict";
import { historyLane, moving, sampleLabel, status, segments } from "./contract.ts";
test("feed freshness follows native age even after resumed rendering", () => {
  const s = { latest: { version: 1 }, age: 100 };
  assert.equal(status(s, 2999), "Live");
  assert.equal(status(s, 3000), "Stale");
  assert.equal(status({ ...s, paused: true }, 4000), "Paused");
  assert.equal(status({ ...s, latest: null }, 0), "Waiting");
});
test("suspended chart label stays fixed as Live expires and resumes with current age", () => {
  const latest = { version: 1, utc: Date.UTC(2026, 11, 16, 11, 42, 23, 999) };
  const s = { latest, age: 100 };
  assert.equal(sampleLabel(false, undefined, 0), "Waiting");
  assert.equal(sampleLabel(false, s, 0), "Core 11:42:23 UTC");
  assert.equal(status(s, 0), "Live");
  assert.equal(sampleLabel(false, s, 3600, 250000), "Core 11:42:23 UTC");
  assert.equal(status(s, 3600), "Stale");
  assert.equal(sampleLabel(true, s, 3600), "3.7 s at last check");
  assert.equal(sampleLabel(true, s, 3600, 0), "0.0 s at last check");
  assert.equal(sampleLabel(true, s, 3600, 2400000), "2.4 s at last check");
  const newer = { ...s, latest: { ...latest, utc: latest.utc + 1000 } };
  assert.equal(sampleLabel(false, newer, 0), "Core 11:42:24 UTC");
  assert.equal(sampleLabel(true, newer, 0), "0.1 s at last check");
});
test("hidden, reduced motion, pause and flat independently stop effects", () => {
  assert(moving(true, false, false, false));
  for (let i = 0; i < 4; i++) {
    let a = [true, false, false, false];
    a[i] = !a[i];
    assert(!moving(...a));
  }
});
test("no bridging sensor gaps, collector restarts or adapter switches", () => {
  const point = (seq, run = 1, device = "a", value = 0) => ({
    utc: 1000 * seq,
    run,
    seq,
    metric: { device, value },
  });
  assert.deepEqual(
    segments([
      point(1),
      point(2),
      point(3, 1, "a", null),
      point(4),
      point(5, 2),
      point(6, 2, "b"),
      point(8, 2, "b"),
    ]).map((a) => a.length),
    [2, 1, 1, 1, 1],
  );
});

test("a reused legacy key cannot change the selected chart scale or summary", () => {
  const metric = {
    device: "a",
    name: "Usage",
    unit: "%",
    source: "PDH",
    value: 4,
  };
  const rows = [
    {},
    { unit: "bytes" },
    { device: "b" },
    { source: "WMI" },
    { name: "Limit" },
    {},
  ].map((overrides, i) => ({
    metric: { ...metric, ...overrides, value: i },
    run: 1,
    seq: i + 1,
    utc: i * 1000,
  }));
  const first = historyLane(rows, 0);
  assert.equal(first.excluded, 4);
  assert.deepEqual(
    segments(first.lane).map((g) => g.length),
    [1, 1],
  );
  assert.equal(historyLane(rows, 1).metric.unit, "bytes");
  assert.equal(historyLane(rows, 2).lane[2].metric.value, 2);
  assert.equal(rows[3].metric.source, "WMI");
  assert.equal(historyLane(rows, 9).excluded, 6);
  assert.deepEqual(
    segments(rows).map((g) => g.length),
    [1, 1, 1, 1, 1, 1],
  );
});
