import test from "node:test";
import assert from "node:assert/strict";
import { families, device, createPort } from "./integration.mjs";
import { startup, cue, arrival, reveal, hits, modes } from "./choreography.mjs";
import { parts, run } from "../../branding/source/paths.mjs";
import { presentationCadence } from "./cadence.mjs";

test("native pacing uses even refresh steps, recovers from stalls and resets on resume", () => {
  for (const [hz, stride] of [[60, 1], [120, 2], [144, 2], [165, 3], [240, 4]]) {
    const due = presentationCadence();
    const draws = [];
    for (let i = 0; i < hz * 2; i++) {
      if (due(1000 / hz + (i % 2 ? 0.3 : -0.3)) && i >= 18) draws.push(i);
    }
    assert.ok(draws.length >= 90);
    assert.ok(draws.slice(1).every((f, i) => f - draws[i] === stride));
    assert.equal(due(91), true);
    assert.equal(due(0), true);
    assert.equal(due(16.67), true);
  }
});
test("jitter at divisor boundaries cannot alternate the movie speed", () => {
  for (const hz of [90, 150, 210]) {
    const due = presentationCadence();
    const draws = [];
    for (let i = 0; i < 192; i++) {
      const refresh = hz + (i % 24 < 12 ? -2 : 2);
      if (due(1000 / refresh) && i > 24) draws.push(i);
    }
    assert.ok(draws.length >= 54);
    assert.ok(draws.slice(1).every((f, i) => f - draws[i] === Math.floor(hz / 60)));
    for (let i = 0; i < 24; i++) assert.equal(due(1000 / 60), true);
  }
});
const event = {
  boot: "one",
  kind: "gpu",
  seq: 1,
  at: 2,
  status: "available",
  simulated: false,
  activity: 0.8,
};
test("epoch, provenance, status and sequence are enforced per capability", () => {
  const { source, publish } = createPort("one");
  let count = 0;
  const off = source.subscribe(() => count++);
  for (const change of [
    { simulated: true },
    { boot: "old" },
    { seq: -1 },
    { seq: NaN },
    { status: "off" },
    { kind: "invented" },
    { at: -2 },
    { activity: 1.01 },
    { status: "unavailable" },
  ])
    assert.equal(publish({ ...event, ...change }), false);
  for (const kind of families) assert.ok(publish({ ...event, kind }));
  assert.equal(count, families.length);
  assert.equal(publish(event), false);
  assert.equal(publish({ ...event, seq: 2, at: 1 }), false);
  off();
  assert.equal(source.publish, undefined);
  assert.throws(() => {
    source.read().gpu.status = "error";
  });
  publish({ ...event, seq: 3 });
  assert.equal(count, families.length);
});
test("no service, missing devices and stale activity remain distinct", () => {
  const { source, publish } = createPort("one");
  publish(event);
  assert.equal(device(source.read(), "gpu").status, "pending");
  assert.equal(device(source.read(), "npu").status, "pending");
  publish({ ...event, kind: "telemetry" });
  assert.equal(device(source.read(), "gpu").activity, 0.8);
  publish({
    ...event,
    kind: "cooling",
    status: "unavailable",
    activity: undefined,
  });
  publish({
    ...event,
    kind: "telemetry",
    status: "error",
    seq: 2,
    activity: undefined,
  });
  assert.equal(device(source.read(), "gpu").status, "stale");
  publish({ ...event, kind: "telemetry", seq: 3 });
  assert.equal(device(source.read(), "gpu").status, "stale");
  assert.equal(device(source.read(), "gpu").activity, undefined);
  publish({ ...event, seq: 4 });
  assert.equal(device(source.read(), "gpu").status, "available");
  assert.equal(device(source.read(), "cooling").status, "unavailable");
});
test("mode choice honors both preference and system accessibility", () => {
  assert.equal(startup("Auto", false, false), "First Ignition");
  assert.equal(startup(undefined, true, false), "Awakening");
  for (const mode in modes)
    assert.equal(
      startup(mode, true, true),
      mode === "Instant" ? mode : "Reduced motion",
    );
});
test("pose clock is continuous and deterministic, independent of events", () => {
  assert.equal(hits.length, 4);
  assert.equal(cue(0).birth, 0);
  let last = cue(0);
  for (let i = 1; i <= arrival * 60; i++) {
    const c = cue(i / 60);
    assert.deepEqual(c, cue(i / 60));
    assert.ok(Object.values(c).every(Number.isFinite));
    assert.ok(Math.abs(c.height - last.height) < 10);
    assert.ok(Math.abs(c.aim - last.aim) < 7);
    last = c;
  }
  assert.equal(cue(reveal).birth, 1);
  assert.equal(cue(reveal).core, 0);
  assert.equal(last.core, 1);
});
test("engraved alphabet and geometry cover the entire lockup", () => {
  assert.equal(Object.keys(parts).length, 6);
  assert.equal(run("ASTRAL FORGE").width, 1373);
  for (const word of ["OBSERVE.", "UNDERSTAND.", "REFINE.", "TRANSCEND."])
    assert.equal(run(word).letters.length, word.length);
});
