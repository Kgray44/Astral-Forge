import test from "node:test";
import assert from "node:assert/strict";
import {
  frameClock,
  pacingWindow,
  sameStill,
} from "./universes/emberwild/still.ts";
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
  presentationSettings,
  storageKey,
  profiles,
  routes,
  seasons,
  universes,
} from "./universes/registry.ts";

test("Reports and duplicate polls leave still scenes alone without hiding data changes", () => {
  const scene = {
    preferences: defaults,
    motion: false,
    page: 0,
    selected: "",
    data: {
      activity: 0,
      warnings: [],
      relics: [
        {
          id: "busy",
          reading: "0%",
          quality: "Measured",
          observed: 1,
          metric: { device: "CPU" },
          details: [{ key: "core", reading: "1%", metric: { name: "Core" } }],
        },
      ],
    },
  };
  const next = {
    ...structuredClone(scene),
    preferences: defaults,
    select() {},
    trace: [],
  };
  const r = next.data.relics[0];
  r.observed++;
  assert.equal(sameStill(scene, next), true);
  for (const patch of [
    { quality: "Stale" },
    { reading: "1%" },
    { warning: "Warm" },
    { level: 1 },
    { incoming: 0 },
    { metric: { device: "Another CPU" } },
  ]) {
    assert.equal(
      sameStill(scene, {
        ...next,
        data: { ...next.data, relics: [{ ...r, ...patch }] },
      }),
      false,
    );
  }
  assert.equal(sameStill(scene, { ...next, motion: true }), false);
  assert.equal(sameStill({ ...scene, page: 2 }, { ...next, page: 2 }), false);
  scene.selected = next.selected = "busy";
  assert.equal(sameStill(scene, next), false);
  r.observed--;
  assert.equal(sameStill(scene, next), true);
  r.details[0].reading = "2%";
  assert.equal(sameStill(scene, next), false);
});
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
test("Presentation edits compose and persist before a reload without startup writes", () => {
  const values = new Map();
  const open = () =>
    presentationSettings(() => ({
      getItem: (key) => values.get(key) ?? null,
      setItem: (key, value) => values.set(key, value),
    }));
  const first = open();
  assert.equal(values.size, 0);
  first.update({ universe: "emberwild", season: "Winter" });
  const saved = first.update({ profile: "Gaming" });
  assert.equal(saved.failure, false);
  assert.equal(values.get(storageKey), JSON.stringify(saved.p));
  assert.deepEqual(open().initial, {
    p: {
      ...defaults,
      universe: "emberwild",
      season: "Winter",
      profile: "Gaming",
    },
    failure: false,
  });
});

test("Inaccessible settings stay temporary and cannot erase an unread choice", () => {
  let writes = 0;
  const temporary = presentationSettings(() => ({
    getItem() {
      throw new Error("unavailable");
    },
    setItem() {
      writes++;
    },
  }));
  assert.deepEqual(temporary.initial, { p: defaults, failure: true });
  assert.equal(temporary.update({ contrast: true }).failure, true);
  assert.equal(temporary.update({ scale: 120 }).p.contrast, true);
  assert.equal(writes, 0);
});

test("A deliberate edit retries a failed save with all session changes", () => {
  let stored = null;
  let blocked = true;
  const settings = presentationSettings(() => ({
    getItem: () => stored,
    setItem(key, value) {
      if (blocked) throw new Error("quota");
      stored = value;
    },
  }));
  assert.equal(settings.update({ universe: "emberwild" }).failure, true);
  assert.equal(stored, null);
  blocked = false;
  const saved = settings.update({ hour: "Sunset" });
  assert.equal(saved.failure, false);
  assert.deepEqual(parsePreferences(stored), {
    ...defaults,
    universe: "emberwild",
    hour: "Sunset",
  });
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
  for (const p of chosen) {
    assert.equal(minimumInterval(p, false, true), minimumInterval(p, false));
    if (cadence(p) > 0) assert.equal(minimumInterval(p, true, true), 1000);
  }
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

test("Daylight travels across the stream in fixed, local and cycling skies", () => {
  const expected = [0, 0.5, 1, 0.4];
  for (const [i, hour] of hours.slice(0, 4).entries()) {
    const fixed = atmosphere({ ...defaults, hour }, 0, 0);
    assert.equal(fixed.west, expected[i]);
    assert.equal(
      atmosphere({ ...defaults, hour: "Local time" }, (6 + 6 * i) % 24, 0).west,
      fixed.west,
    );
    assert.equal(
      atmosphere({ ...defaults, hour: "Cycle" }, 0, i * 180).west,
      fixed.west,
    );
  }
  assert.equal(atmosphere({ ...defaults, hour: "Cycle" }, 0, 90).west, 0.25);
});

test("non-divisible display refresh and cap pairs keep phase for ten seconds", () => {
  for (const hz of [60, 90, 120, 144, 165, 240]) {
    for (const cap of [10, 15, 24, 30, 60, 90, 120]) {
      const timer = frameClock();
      let last = 0;
      let count = 0;
      for (let i = 0; i < hz * 10; i++) {
        const t = (i * 1000) / hz;
        if (!timer.ready(t)) continue;
        if (count) {
          const ticks = i - last;
          assert.ok(ticks >= Math.max(1, Math.floor(hz / cap)));
          assert.ok(ticks <= Math.ceil(hz / cap));
        }
        timer.step(t, 1000 / cap, ((i - last) * 1000) / hz, false);
        count++;
        last = i;
      }
      assert.equal(count, 10 * Math.min(hz, cap), `${hz} Hz, ${cap} fps`);
    }
  }
});

test("a busy fence retries at the next refresh without spending a frame", () => {
  const timer = frameClock();
  const refresh = 1000 / 165;
  const period = 1000 / 60;
  timer.step(0, period, 0, false);
  assert.equal(timer.ready(2 * refresh), false);
  assert.ok(timer.ready(3 * refresh));
  timer.busy(3 * refresh, false);
  assert.equal(timer.due, period);
  assert.ok(timer.ready(4 * refresh));
  assert.equal(timer.step(4 * refresh, period, 4 * refresh, false), 4 / 165);
  assert.equal(timer.due, period * 2);
  assert.equal(timer.ready(5 * refresh), false);
  assert.ok(timer.ready(6 * refresh));
});

test("stalls limit animation travel and a missed slot never causes a burst", () => {
  const timer = frameClock();
  timer.step(100, 20, 0, false);
  assert.equal(timer.step(600, 20, 500, false), 0.05);
  assert.equal(timer.due, 620);
  assert.equal(timer.ready(610), false);
  assert.equal(timer.step(621, 100, 21, false), 0.021);
  assert.equal(timer.due, 721);
  assert.equal(timer.step(721, 100, 100, false), 0.1);
  timer.due = 0;
  assert.equal(timer.step(808, 100, 0, false), 0);
  assert.equal(timer.due, 908);
  assert.equal(timer.step(1100, 500, 500, true), 0.35);
  assert.equal(timer.due, 1600);
  timer.busy(1600, true);
  assert.equal(timer.ready(1700), false);
  assert.equal(timer.due, 1720);
});

test("pacing drops hidden time, paused intervals and the first gap at each new cap", () => {
  const p = pacingWindow();
  assert.equal(p.add(33, 0, true), true);
  p.add(33, 34, false);
  assert.deepEqual(p.intervals, [34]);
  p.add(0, 500, false);
  p.add(0, 1000, false);
  p.add(33, 42000, false);
  assert.deepEqual(p.intervals, []);
  p.add(33, 35, false);
  assert.equal(p.add(67, 50, false), true);
  p.add(67, 68, false);
  assert.deepEqual(p.intervals, [68]);
  p.add(67, 100, true);
  assert.equal(p.intervals.length, 0);
  for (let i = 1; i < 100; i++) p.add(67, i, false);
  assert.equal(p.intervals.length, 90);
  p.add(67, 0, false);
  assert.equal(p.intervals.length, 0);
});

test("still Workshop and Chronicle ignore hidden dials but preserve weather and ink", () => {
  for (const page of [3, 4]) {
    const frame = {
      preferences: defaults,
      page,
      motion: false,
      selected: "",
      data: { wind: 0.2, cpu: 0, activity: 0, warnings: [], relics: [] },
      chapter: { name: "Point", line: "32%", stamp: "09:00" },
    };
    const next = { ...frame, data: { ...frame.data, cpu: 1, activity: 1 } };
    assert.equal(sameStill(frame, next), true);
    next.data.wind = 0.5;
    assert.equal(sameStill(frame, next), false);
    next.data.wind = 0.2;
    next.chapter = { ...frame.chapter, line: "68%" };
    assert.equal(sameStill(frame, next), page === 4);
    next.preferences = { ...defaults, rain: true };
    assert.equal(sameStill(frame, next), false);
  }
});

test("exposure and background focus have bounded independent preferences", () => {
  assert.equal(defaults.depthOfField, 0);
  const raw = JSON.stringify({ depthOfField: 65, exposure: 115 });
  const p = parsePreferences(raw);
  assert.equal(p.depthOfField, 65);
  assert.equal(p.exposure, 115);
  const bad = parsePreferences('{"depthOfField":110,"exposure":3}');
  assert.equal(bad.depthOfField, 0);
  assert.equal(bad.exposure, 100);
});

test("blur releases a still inspection lens even without a new sample", () => {
  const frame = {
    preferences: { ...defaults, depthOfField: 60 },
    page: 0,
    motion: false,
    heart: true,
    blurred: false,
    data: {},
  };
  const away = { ...frame, blurred: true };
  assert.equal(sameStill(frame, away), false);
  assert.equal(sameStill(away, frame), false);
  assert.equal(sameStill(away, away), true);
});
