import test from "node:test";
import assert from "node:assert/strict";
import * as T from "three";
import { createWoodland } from "./universes/emberwild/woodland.js";

// Geometry only. No WebGL or rasterization claims. Treat every leaf spray as
// opaque in this test so alpha cutouts cannot conceal a broken sightline.
function canopyStub() {
  const context = new Proxy({}, { get: () => () => {} });
  return { getContext: () => context };
}

// Samples the text areas of the Sanctuary and Archive tablets in the
// overview camera. The lens aspect has no effect on these world-space rays.
const anchors = [
  [2.52, 4.36],
  [4.08, 3.26],
  [4, 1.59],
  [2.32, 0.86],
  [1.97, 3.75],
  [4.36, 3.75],
  [1.97, 1.57],
  [4.36, 1.57],
];
function sightlines(scene) {
  const origin = new T.Vector3(0, 3.25, 10);
  const opaque = scene.children.filter(
    (node) => node.isMesh && !node.material.transparent,
  );
  scene.updateMatrixWorld(true);
  const ray = new T.Raycaster();
  const point = new T.Vector3();
  for (const [x, y] of anchors)
    for (const sign of [-1, 1]) {
      for (const [u, v] of [
        [0, 0],
        [0, -0.26],
        [0.62, -0.25],
        [0.76, 0.23],
        [-0.76, 0.23],
        [-0.62, -0.25],
      ]) {
        point.set((x + u) * sign, y + v, 0.72);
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
        }
      } finally {
        forest.dispose();
        assert.equal(forest.particles, 0);
        assert.equal(canvas.width, 1);
      }
    },
  );
}
