import test from "node:test";
import assert from "node:assert/strict";
import { moving, status, segments } from "./contract.ts";
test("feed freshness follows native age even after resumed rendering", () => {
  const s = { latest: { version: 1 }, age: 100 };
  assert.equal(status(s, 2999), "Live");
  assert.equal(status(s, 3000), "Stale");
  assert.equal(status({ ...s, paused: true }, 4000), "Paused");
  assert.equal(status({ ...s, latest: null }, 0), "Waiting");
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
