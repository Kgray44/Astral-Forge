import test from "node:test";
import assert from "node:assert/strict";
import * as T from "three";
import { createRelics } from "./universes/emberwild/relics.js";

// Synthetic readings. Exercise real geometry, raycasts and texture invalidation.
// Capture drawing commands in place of a DOM. No GPU or font claims here.
function canvas() {
  const words = [];
  const noop = () => {};
  const ctx = {
    fillText: (text) => words.push(text),
    strokeText: noop,
    fillRect: noop,
    clearRect: () => {
      words.length = 0;
    },
    createRadialGradient: () => ({ addColorStop: noop }),
    setTransform: noop,
    beginPath: noop,
    moveTo: noop,
    bezierCurveTo: noop,
    stroke: noop,
    save: noop,
    restore: noop,
    scale: noop,
  };
  return { words, getContext: () => ctx };
}
const frame = () => ({
  motion: false,
  weather: { sun: 1, rain: 0, snow: 0 },
  page: 0,
  dt: 1 / 60,
  time: 0,
  intensity: 0.5,
  selected: "",
  data: {
    activity: 0.32,
    cpu: 0.2,
    thermal: 0.6,
    wind: 0.1,
    warnings: [],
    relics: [
      "cpu",
      "gpu",
      "memory",
      "storage",
      "network",
      "igpu",
      "battery",
      "thermal",
    ].map((family, i) => ({
      id: String(i),
      family,
      label: family,
      metric: {
        name: "Sample",
        source: "Synthetic",
        value: 1,
        quality: "Measured",
      },
      level: 0.2,
      incoming: i === 3 ? 0.2 : null,
      outgoing: i === 3 ? 0.33 : null,
      reading: "1.0 %",
      quality: "Measured",
      details: [],
    })),
  },
});
const camera = new T.PerspectiveCamera(42, 16 / 9, 0.12, 95);
camera.position.set(0, 3.25, 10);
camera.lookAt(0, 2.45, 0);
camera.updateMatrixWorld();
function create(tier) {
  const scene = new T.Scene(),
    ray = new T.Raycaster();
  const input = frame();
  const relics = createRelics(scene, {
    tier,
    detail: tier,
    textures: tier,
    particles: tier,
  });
  function update() {
    relics.update(input);
    scene.updateMatrixWorld(true);
  }
  function pick(id) {
    const focus = relics.focus(id);
    assert.ok(focus);
    const ndc = focus.clone().project(camera);
    assert.ok(Math.abs(ndc.x) < 1 && Math.abs(ndc.y) < 1);
    ray.setFromCamera(ndc, camera);
    return relics.pick(ray);
  }
  update();
  return { scene, relics, input, update, pick };
}

test("Emberwild relics", async (t) => {
  const previous = globalThis.document;
  globalThis.document = { createElement: canvas };
  t.after(() => {
    if (previous) globalThis.document = previous;
    else delete globalThis.document;
  });
  await t.test(
    "each supported tier exposes eight distinct targets in both arrangements",
    () => {
      for (let tier = 0; tier < 4; tier++) {
        const { scene, relics, input, update, pick } = create(tier);
        for (const page of [0, 1]) {
          input.page = page;
          update();
          for (const row of input.data.relics)
            assert.equal(pick(row.id), row.id);
          scene.traverseVisible((obj) => {
            if (obj.isMesh)
              assert.ok(
                obj.geometry.attributes.position.array.every(Number.isFinite),
              );
          });
        }
        input.data.relics.length = 1;
        update();
        assert.equal(relics.focus("1"), null);
        relics.dispose();
      }
    },
  );
  await t.test(
    "inlay refreshes preserve the mesh and repeated frames reuse the texture",
    () => {
      const { scene, relics, input, update } = create(1);
      const plate = scene
        .getObjectsByProperty("type", "Mesh")
        .find((m) => m.userData.relicId === "0");
      const {
        geometry,
        material: { emissiveMap: mask },
      } = plate;
      const v = mask.version;
      update();
      assert.equal(mask.version, v);
      input.data.relics[0].reading = "42.1 %";
      update();
      assert.ok(mask.image.words.includes("42.1 %"));
      assert.equal(plate.geometry, geometry);
      Object.assign(input.data.relics[0], {
        reading: "—",
        quality: "Stale",
        level: null,
      });
      update();
      assert.ok(mask.image.words.includes("Stale"));
      assert.ok(!mask.image.words.includes("42.1 %"));
      let released = 0;
      geometry.addEventListener("dispose", () => released++);
      input.data.relics[0].family = "cooling";
      update();
      assert.equal(released, 1);
      relics.dispose();
    },
  );
  await t.test(
    "heat belongs to one identified adapter and expires with its sensor",
    () => {
      const { scene, relics, input, update } = create(1);
      const gpu = scene
        .getObjectsByProperty("type", "Mesh")
        .find((m) => m.userData.relicId === "1");
      const heat = gpu.parent.children.find((m) => m.material.uniforms?.heat)
        .material.uniforms.heat;
      const sensor = input.data.relics[7];
      sensor.id = "temp";
      input.data.relics[1].metric.device = "adapter-a";
      sensor.metric.device = "adapter-b";
      update();
      assert.equal(heat.value, 0);
      sensor.metric.device = "adapter-a";
      update();
      assert.equal(heat.value, sensor.level);
      sensor.level = null;
      update();
      assert.equal(heat.value, 0);
      relics.dispose();
    },
  );
  await t.test(
    "physical cores come from explicit IDs and ungrouped LPs stay unassigned",
    () => {
      const { scene, relics, input, update } = create(1);
      const logical = (index, name) => ({
        key: "lp.0," + index,
        metric: {
          name: name + " · LP 0," + index,
          unit: "%",
          value: 12,
          quality: "Measured",
        },
        reading: "12.0 %",
      });
      input.selected = "0";
      input.data.relics[0].details = [
        logical(0, "Core 10"),
        logical(1, "Core 10"),
        logical(2, "Processor"),
        logical(3, "Core 31"),
      ];
      update();
      const tablet = scene
        .getObjectsByProperty("type", "Mesh")
        .find((m) => m.material.emissiveMap && !m.userData.relicId);
      const words = tablet.material.emissiveMap.image.words;
      assert.ok(words.includes("Core 10") && words.includes("Core 31"));
      assert.ok(words.some((w) => w.includes("0,1")));
      assert.ok(words.every((w) => !w.includes("0,2")));
      relics.dispose();
    },
  );
  await t.test(
    "receive and transmit lanes travel opposite directions and stop without reallocation",
    () => {
      const { scene, relics, input, update } = create(1);
      input.motion = true;
      update();
      const points = scene.getObjectByProperty("type", "Points");
      const { position, color } = points.geometry.attributes;
      const toward = 18,
        away = 24;
      const a = position.getX(toward),
        b = position.getX(away);
      input.time += 0.1;
      update();
      assert.ok(position.getX(toward) > a && position.getX(away) < b);
      input.data.relics[3].incoming = 0;
      update();
      assert.equal(color.getX(toward), 0);
      assert.ok(color.getX(away) > 0);
      assert.equal(points.geometry.attributes.position, position);
      input.page = 2;
      update();
      assert.equal(relics.particles, 0);
      relics.dispose();
    },
  );
});
