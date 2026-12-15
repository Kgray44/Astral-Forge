import test from "node:test";
import assert from "node:assert/strict";
import * as T from "three";
import { createWoodland } from "./universes/emberwild/woodland.js";
import { grove, shelf } from "./universes/emberwild/relics.js";

// CPU-side resources only. No WebGL or rasterization claims. Treat every leaf spray as
// opaque in this test so alpha cutouts cannot conceal a broken sightline.
function canopyStub() {
  const context = new Proxy({}, { get: () => () => {} });
  return { getContext: () => context };
}

// Samples the text areas of the Sanctuary and Archive tablets in the
// overview camera. The lens aspect has no effect on these world-space rays.
const anchors = [
  ...grove.map(([x, y], pair) => [x, y, 0.5 + 0.15 * Math.cos(pair * 2)]),
  ...shelf.map(([x, y]) => [x, y, 0.56]),
];
function sightlines(scene) {
  const origin = new T.Vector3(0, 3.25, 10);
  const opaque = scene.children.filter(
    (node) => node.isMesh && !node.material.transparent,
  );
  scene.updateMatrixWorld(true);
  const ray = new T.Raycaster();
  const point = new T.Vector3();
  for (const [x, y, z] of anchors)
    for (const sign of [-1, 1]) {
      for (const [u, v] of [
        [0, 0],
        [0, -0.26],
        [0.62, -0.25],
        [0.76, 0.23],
        [-0.76, 0.23],
        [-0.62, -0.25],
      ]) {
        point.set((x + u) * sign, y + v, z + 0.16);
        ray.far = point.distanceTo(origin);
        ray.set(origin, point.sub(origin).normalize());
        assert.equal(
          ray.intersectObjects(opaque, false).length,
          0,
          "Grove obstructs tablet at " +
            x * sign +
            ", " +
            y +
            " (offset " +
            [u, v] +
            ")",
        );
      }
    }
}
for (const tier of [0, 1, 2, 3]) {
  test(
    "Woodland tier " +
      tier +
      " keeps sightlines and bounded seasonal resources",
    () => {
      const scene = new T.Scene();
      const canvas = canopyStub();
      const budget = {
        tier,
        detail: tier,
        plants: tier,
        particles: tier,
        textures: tier,
        shadows: tier > 0,
        water: true,
        reflections: tier > 0,
        occlusion: true,
      };
      const forest = createWoodland(scene, budget, canvas);
      try {
        assert.ok(scene.children.length <= 12);
        const original = scene.children.map((obj) => obj.geometry.uuid);
        let triangles = 0;
        for (const obj of scene.children) {
          const g = obj.geometry;
          for (const attr of Object.values(g.attributes))
            assert.ok(attr.array.every(Number.isFinite));
          if (g.index)
            assert.ok(
              g.index.array.every((i) => i < g.attributes.position.count),
            );
          if (obj.isInstancedMesh)
            assert.ok(obj.instanceMatrix.array.every(Number.isFinite));
          if (obj.isMesh)
            triangles +=
              ((g.index?.count ?? g.attributes.position.count) *
                (obj.count ?? 1)) /
              3;
        }
        assert.ok(triangles <= [60000, 110000, 210000, 300000][tier]);
        sightlines(scene);
        // The rock and tree shaders should receive distinct height fields
        // from the same texture. Verify binding before any GPU submission.
        const surfaces = new Set(
          scene.children
            .map((node) => node.material)
            .filter((m) => m.map?.isDataTexture),
        );
        assert.equal(new Set([...surfaces].map((m) => m.map)).size, 1);
        const inputs = [...surfaces].map((m) => {
          const shader = { ...T.ShaderLib.standard, uniforms: {} };
          m.onBeforeCompile(shader);
          return shader.uniforms;
        });
        assert.deepEqual(
          new Set(inputs.map((u) => u.fluted.value)),
          new Set([0, 1]),
        );
        for (const n of [0, 1, 0.5, 0]) {
          forest.update({
            time: n,
            weather: { sun: n, rain: n, snow: n, autumn: n, warmth: n, fog: n },
            data: { wind: n, activity: n },
            intensity: 1,
          });
          assert.deepEqual(
            scene.children.map((obj) => obj.geometry.uuid),
            original,
          );
          assert.ok(forest.particles <= [0, 360, 780, 1500][tier]);
          for (const u of inputs) {
            assert.equal(u.day.value, n);
            assert.equal(u.rain.value, n);
            assert.equal(u.breeze.value, n);
            assert.equal(u.life.value, n);
          }
        }
      } finally {
        forest.dispose();
        assert.equal(forest.particles, 0);
        assert.equal(canvas.width, 1);
      }
    },
  );
}
