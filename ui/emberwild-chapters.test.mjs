import test from "node:test";
import assert from "node:assert/strict";
import {
  chapterIndex,
  recordedWarning,
  comparePoint,
} from "./universes/emberwild/chapters.ts";

const point = (seq, value, extra = {}) => ({
  seq,
  run: 8,
  utc: 500 + seq * 1000,
  gap: false,
  metric: {
    name: "Load",
    source: "Windows PDH",
    unit: "%",
    device: "cpu",
    quality: "Measured",
    value,
    ...extra,
  },
});

test("A recorded chapter can start mid-run, with distinct gap, device and missing-data events", () => {
  const input = [
    point(5, 12),
    point(6, 13),
    point(9, 14),
    point(10, null, { quality: "Denied" }),
    point(11, 0, { device: "cpu.1" }),
    { ...point(1, 42), run: "prior", gap: true },
  ];
  const { starts, events } = chapterIndex(input, "busy");
  assert.deepEqual(
    [...starts],
    [
      [8, 0],
      ["prior", 5],
    ],
  );
  assert.deepEqual(
    events.map((e) => e.index),
    [2, 3, 4, 5],
  );
  for (const [i, re] of [
    /Sequence break/,
    /Denied/,
    /device change/,
    /Run change · Gap marker/,
  ].entries())
    assert.match(events[i].description, re);
});

test("Chronicle warnings only follow measured or derived Windows zone flags", () => {
  const zone = { device: "zone.2", unit: "mask", name: "Throttle" };
  const metric = point(1, 4, zone).metric;
  assert.match(
    recordedWarning("throttle", metric),
    /Unmapped Windows zone · throttle flags 4/,
  );
  const { events } = chapterIndex(
    [point(5, 4, zone), point(6, 4, zone), point(7, 2, zone)],
    "throttle",
  );
  assert.deepEqual(
    events.map((e) => e.index),
    [0, 2],
  );
  assert.equal(recordedWarning("temp", metric), "");
  for (const bad of [
    { quality: "Estimated" },
    { unit: "°C" },
    { source: "Other" },
    { device: "cpu" },
    ...[null, 0, -1, 0.2, Infinity, 0xffffffff].map((value) => ({ value })),
  ])
    assert.equal(recordedWarning("throttle", { ...metric, ...bad }), "");
});

test("Pinned readings support cross-run differences without comparing unrelated counters", () => {
  const ref = { key: "busy", point: point(17, 0) };
  assert.equal(
    comparePoint(ref, "busy", { ...point(1, 26.25), run: 10 }),
    "+26.25 percentage points",
  );
  assert.equal(comparePoint(ref, "busy", ref.point), "0 percentage points");
  assert.equal(comparePoint(ref, "gpu", point(2, 13)), null);
  for (const bad of [
    { name: "Idle" },
    { source: "Other" },
    { unit: "W" },
    { device: "cpu.1" },
    { quality: "Estimated" },
    { value: null },
    { value: NaN },
  ])
    assert.equal(comparePoint(ref, "busy", point(2, 12, bad)), null);
  const mask = point(1, 3, { unit: "mask" });
  assert.equal(
    comparePoint({ key: "throttle", point: mask }, "throttle", mask),
    null,
  );
});
