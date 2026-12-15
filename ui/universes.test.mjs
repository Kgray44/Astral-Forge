import test from "node:test";
import assert from "node:assert/strict";
import {
  atmosphere,
  bufferScale,
  budget,
  cadence,
  defaults,
  hours,
  minimumInterval,
  softwareBudget,
  softwareCap,
  parsePreferences,
  profiles,
  routes,
  seasons,
  universes,
} from "./universes/registry.ts";

test("Adaptive scale lowers the bounded buffer even above the pixel ceiling", () => {
  for (const [sw, w, h, limit] of [
    [true, 1440, 800, 390000],
    [false, 3840, 2160, 1700000],
  ]) {
    const scale = (a, dynamic = true) =>
      bufferScale({ ...defaults, dynamic }, 1, sw, w, h, 2, a);
    assert.ok(Math.abs(scale(1) ** 2 * w * h - limit) < 1);
    assert.equal(scale(0.6), scale(1) * 0.6);
    assert.equal(scale(0), scale(0.6));
    assert.equal(scale(0.6, false), scale(1));
  }
});
test("Both universes expose all routes and an accessible non-spatial mode", () => {
  for (const manifest of Object.values(universes)) {
    assert.deepEqual(Object.keys(manifest.pages), routes);
    assert.equal(manifest.fallback, manifest.modes[1]);
    assert.ok(manifest.assets.length > 0);
  }
});
test("Broken or future preferences cannot override defaults with unsafe settings", () => {
  assert.deepEqual(parsePreferences("{"), defaults);
  assert.deepEqual(parsePreferences(null), defaults);
  assert.deepEqual(
    parsePreferences(
      '{"universe":"unknown","cap":0,"resolution":10000,"sound":"true","season":"spring","constructor":3}',
    ),
    defaults,
  );
  const chosen = {
    ...defaults,
    universe: "emberwild",
    flat: true,
    hour: "Local time",
    ambient: 0,
    cap: 27,
    particles: 0,
    profile: "Immersive",
    fog: 100,
    rain: true,
  };
  assert.deepEqual(parsePreferences(JSON.stringify(chosen)), chosen);
});
test("Profile and operator limits can only lower the effective ceiling", () => {
  const chosen = profiles.map((profile) => ({
    ...defaults,
    profile,
    cap: 120,
  }));
  assert.deepEqual(chosen.map(cadence), [15, 30, 60, 120, 0]);
  assert.equal(minimumInterval(chosen.at(-1), false), 100);
  assert.deepEqual(chosen.map(softwareCap), [2, 2, 1, 1, 2]);
  assert.deepEqual(
    chosen.map((p) => minimumInterval(p, true)),
    [500, 500, 1000, 1000, 500],
  );
  assert.deepEqual(
    chosen.map((p) => budget(p).tier),
    [0, 1, 2, 3, 0],
  );
  for (const p of chosen) {
    assert.ok(cadence({ ...p, cap: 10 }) <= 10);
    const b = budget({ ...p, plants: 0, shadows: false });
    assert.equal(b.plants, 0);
    assert.equal(b.shadows, false);
    for (const k of ["detail", "particles", "textures"])
      assert.ok(b[k] <= b.tier);
  }
});
test("Local light is continuous at midnight and compatible with simulated seasons and weather", () => {
  for (const season of seasons)
    for (const hour of hours)
      for (const rain of [true, false]) {
        const p = { ...defaults, season, hour, rain };
        for (let i = 0; i < 48; i++) {
          const w = atmosphere(p, i / 2, i * 45);
          for (const v of Object.values(w)) assert.ok(v >= 0 && v <= 1);
          assert.equal(w.rain, +rain);
          assert.equal(w.snow, +(season === "Winter"));
        }
      }
  const p = { ...defaults, hour: "Local time" };
  assert.deepEqual(
    atmosphere(p, 0, 0),
    atmosphere({ ...p, hour: "Night" }, 0, 0),
  );
  assert.ok(atmosphere(p, 23.999, 0).sun < 0.001);
  assert.equal(atmosphere(p, 12, 0).sun, 1);
});

test("Software 3D preserves the maps and caps workload independently of telemetry", () => {
  for (const profile of profiles) {
    const settings = {
      ...defaults,
      profile,
      detail: 3,
      plants: 3,
      particles: 3,
      textures: 3,
    };
    const high = budget(settings);
    const soft = softwareBudget(high);
    assert.deepEqual(high, budget(settings));
    assert.equal(soft.textures, high.textures);
    assert.equal(soft.shadows || soft.reflections, false);
    assert.equal(soft.detail, Math.min(high.detail, high.tier === 3 ? 2 : 1));
    for (const k of ["plants", "particles"])
      assert.equal(soft[k], Math.min(high[k], 1));
    const disabled = softwareBudget(
      budget({ ...settings, detail: 0, plants: 0, particles: 0 }),
    );
    assert.equal(disabled.detail + disabled.plants + disabled.particles, 0);
    if (high.tier >= 2) {
      const pixels = (sw) =>
        bufferScale(settings, high.tier, sw, 3840, 2160, 2, 1) ** 2 *
        3840 *
        2160;
      assert.ok(pixels(true) <= 440001 && pixels(false) > 3000000);
    }
  }
});
