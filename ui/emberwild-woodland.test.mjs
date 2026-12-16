import test from "node:test";
import assert from "node:assert/strict";
import * as T from "three";
import {
  Batch,
  boulder,
  block,
  pier,
  fallenLeaf,
  branch,
  seeded,
  shoot,
  fern,
  tussock,
} from "./universes/emberwild/woodlandForms.js";
import { createWoodland, level } from "./universes/emberwild/woodland.js";
import {
  aperture,
  createOptics,
  sharpDistance,
} from "./universes/emberwild/lens.js";
import { sightline } from "./universes/emberwild/sightline.js";
import { prepareScans, scanPayload } from "./universes/emberwild/fieldLight.js";
import { mount } from "./universes/emberwild/renderer.js";
import {
  canopyProjection,
  surface,
  woodlandSun,
} from "./universes/emberwild/woodlandSurface.js";
import { grove, shelf } from "./universes/emberwild/relics.js";

import { sockets } from "./universes/emberwild/relics-instruments.js";
import { brook, bank, river } from "./universes/emberwild/woodlandAir.js";

test("hidden grove startup waits for both visibility signals and cancels on release", async (t) => {
  const doc = { hidden: true };
  globalThis.document = doc;
  globalThis.cancelAnimationFrame = () => {};
  t.after(() => {
    delete globalThis.document;
    delete globalThis.cancelAnimationFrame;
  });
  let contexts = 0;
  const failures = [];
  const start = () => {
    const canvas = {
      dataset: {},
      closest: () => ({ removeAttribute() {} }),
      getContext() {
        contexts++;
        // End this startup at the software consent boundary.
        return {
          getExtension: () => ({ loseContext() {} }),
          getParameter: () => "SwiftShader",
        };
      },
    };
    const state = { visible: false, preferences: {}, data: {} };
    const fail = (message) => failures.push(message);
    const handle = mount(canvas, state, {}, assert.fail, fail);
    return {
      canvas,
      ...handle,
      show: () => handle.update({ ...state, visible: true }),
    };
  };
  const first = start();
  first.show();
  await new Promise(setImmediate);
  assert.equal(first.canvas.dataset.lifecycle, "suspended");
  assert.equal(contexts, 0);
  doc.hidden = false;
  first.show();
  await new Promise(setImmediate);
  assert.equal(contexts, 1);
  assert.match(failures[0], /Software rendering/);
  const second = start();
  await new Promise(setImmediate);
  assert.equal(contexts, 1);
  second.dispose();
  second.show();
  await new Promise(setImmediate);
  assert.equal(second.canvas.dataset.lifecycle, "released");
  assert.equal(contexts, 1);
  assert.equal(failures.length, 1);
});

test("scan loading can stop before image decode or HDR expansion", async (t) => {
  const image = "data:image/jpeg;base64,AA==";
  globalThis.document = {
    createElement: () => ({ remove() {} }),
    head: {
      append(script) {
        script.maps = { bark: image, stone: image, floor: image, sky: "!" };
        script.onload();
      },
    },
  };
  let decoded = 0;
  globalThis.Image = class {
    width = 1024;
    height = 1024;
    async decode() {
      decoded++;
    }
  };
  t.after(() => {
    delete globalThis.document;
    delete globalThis.Image;
  });
  const budget = { textures: 1 };
  assert.equal(await prepareScans(budget, async () => false), null);
  assert.equal(decoded, 0);
  // The invalid HDR payload would throw if processing proceeded after disposal.
  assert.equal(await prepareScans(budget, async () => decoded === 0), null);
  assert.equal(decoded, 3);
});

test("weathered masonry does not share its lichen shader with forest soil", () => {
  const grain = new T.Texture(),
    scan = { color: new T.Texture() };
  const programs = ["stone", "bark", "floor"].map((kind) => {
    const m = surface({}, grain, kind, { textures: 1 }, null, scan);
    const shader = { ...T.ShaderLib.standard, uniforms: {} };
    m.onBeforeCompile(shader);
    assert.match(shader.fragmentShader, /float moisture/);
    const key = m.customProgramCacheKey();
    m.dispose();
    return { key, code: shader.fragmentShader };
  });
  assert.match(programs[0].code, /float lichen/);
  assert.doesNotMatch(programs[2].code, /float lichen/);
  assert.match(programs[2].code, /float humus/);
  assert.notEqual(programs[2].key, programs[0].key);
  grain.dispose();
  scan.color.dispose();
});

// CPU-side resources only. No WebGL or rasterization claims.
// Samples the text areas of the Sanctuary and Archive tablets in the
// overview camera. The lens aspect has no effect on these world-space rays.
const anchors = [...grove, ...shelf];

test("Footings stay on the dry apron and the stream clears the workbench", () => {
  for (let k = -54; k <= 54; k++) {
    const x = k * 0.1;
    assert.ok(brook(x) - bank(x) * 1.06 > 1.65);
  }
  for (const [x, z] of sockets)
    for (const sign of [-1, 1]) {
      for (const [u, v] of [
        [0, 0],
        [0.37, 0],
        [-0.37, 0],
        [0, 0.37],
        [0, -0.37],
      ]) {
        const y = level(x * sign + u, z + v);
        assert.ok(y >= 0 && y < 0.03);
      }
    }
});

test("water-worn gravel keeps a soft crease between adjoining faces", () => {
  const rock = boulder(0, seeded(16));
  try {
    const { normal, position } = rock.attributes;
    const seams = new Map();
    for (let i = 0; i < position.count; i++) {
      const key = new T.Vector3().fromBufferAttribute(position, i).toArray().join();
      const n = new T.Vector3().fromBufferAttribute(normal, i);
      assert.ok(Math.abs(n.length() - 1) < 1e-5);
      if (!seams.has(key)) seams.set(key, []);
      seams.get(key).push(n);
    }
    assert.equal(seams.size, 12);
    for (const normals of seams.values()) {
      assert.equal(normals.length, 5);
      const cosines = normals.flatMap((a) => normals.map((b) => a.dot(b)));
      const lowest = Math.min(...cosines);
      assert.ok(lowest > 0.8 && lowest < 0.999, "minimum dot " + lowest);
    }
  } finally {
    rock.dispose();
  }
});

test("Distant slopes stay below the middle canopy at coarse spacing", () => {
  for (let z = -40; z <= -8; z += 2)
    for (let x = -26; x <= 26; x += 2) assert.ok(level(x, z) < 3.3);
});

test("Canopy blades reproduce their curved normals within the original face budget", () => {
  for (const tier of [0, 1, 2, 3]) {
    const original = shoot(tier, seeded(327));
    const repeat = shoot(tier, seeded(327));
    try {
      assert.ok(original.index.count / 3 <= [34, 44, 54, 64][tier]);
      for (const key of ["position", "normal", "uv", "color"]) {
        assert.deepEqual(
          original.getAttribute(key).array,
          repeat.getAttribute(key).array,
        );
      }
      const n = original.getAttribute("normal"),
        uv = original.getAttribute("uv");
      const vector = new T.Vector3();
      let cupped = 0;
      for (let i = 0; i < n.count; i++) {
        vector.fromBufferAttribute(n, i);
        assert.ok(Math.abs(vector.length() - 1) < 1e-5);
        // Distinct normals across each pair of margins supply the smooth
        // curvature between the true outline and the centre vein.
        if (uv.getX(i) < 0.49 && uv.getY(i) > 0.01 && uv.getX(i + 1) > 0.51) {
          const opposite = new T.Vector3().fromBufferAttribute(n, i + 1);
          if (vector.dot(opposite) < 0.995) cupped++;
        }
      }
      assert.ok(cupped >= 5);
    } finally {
      original.dispose();
      repeat.dispose();
    }
  }
});

test("Leaf strips keep nonzero area and bounded instance costs", () => {
  const a = new T.Vector3(),
    b = new T.Vector3(),
    c = new T.Vector3();
  for (const tier of [0, 1, 2, 3]) {
    const rand = seeded(780 + tier);
    for (const [geometry, limit] of [
      [shoot(tier, rand), 12 * (tier + 3)],
      [fern(tier, rand), 10 * (tier + 5) * (tier + 4)],
      [tussock(rand), 30],
      [fallenLeaf(), 8],
    ]) {
      try {
        const { position, uv } = geometry.attributes;
        const index = geometry.index.array;
        assert.ok(index.length > 0 && index.length <= limit * 3);
        assert.ok(uv.array.every((v) => v >= 0 && v <= 1));
        for (let i = 0; i < index.length; i += 3) {
          a.fromBufferAttribute(position, index[i]);
          b.fromBufferAttribute(position, index[i + 1]).sub(a);
          c.fromBufferAttribute(position, index[i + 2]).sub(a);
          assert.ok(b.cross(c).lengthSq() > 1e-14);
        }
      } finally {
        geometry.dispose();
      }
    }
  }
});

test("Worn masonry closes both caps and the wrapped wall seam", () => {
  const stone = new Batch();
  block(
    stone,
    seeded(1),
    [0.2, 0.1, 0.4],
    [0.49, 0.17, 0.48],
    new T.Color(0x8a7459),
    0.12,
    0.23,
    0,
    1,
  );
  for (const side of [-1, 1])
    pier(
      stone,
      seeded(13 + side),
      4.43 * side,
      -4.66,
      0.73,
      2.93,
      side,
      new T.Color(0x777460),
    );
  const geometry = stone.geometry();
  try {
    // Count welded edges. A UV seam duplicates positions in the buffer.
    const position = geometry.getAttribute("position");
    const edges = new Map();
    const ids = Array.from({ length: position.count }, (_, i) =>
      new T.Vector3().fromBufferAttribute(position, i).toArray().join(","),
    );
    const index = geometry.index.array;
    for (let i = 0; i < index.length; i += 3) {
      for (let j = 0; j < 3; j++) {
        const a = ids[index[i + j]],
          b = ids[index[i + ((j + 1) % 3)]];
        assert.notEqual(a, b);
        const key = a < b ? a + "|" + b : b + "|" + a;
        edges.set(key, (edges.get(key) ?? 0) + 1);
      }
    }
    for (const count of edges.values()) assert.equal(count, 2);
  } finally {
    geometry.dispose();
  }
});

test("Bark wraps with continuous lighting normals", () => {
  const wood = new Batch();
  const path = [
    [0, 0, 0],
    [0.41, 1, 0.2],
    [0.75, 2, 0.15],
  ];
  const sides = 8;
  branch(wood, path, [1, 0.72, 0.36], sides, new T.Color(0x725440), seeded(16));
  const geometry = wood.geometry();
  try {
    const normal = geometry.getAttribute("normal");
    for (let i = 0; i < path.length; i++) {
      const start = i * (sides + 1);
      const a = new T.Vector3().fromBufferAttribute(normal, start);
      const b = new T.Vector3().fromBufferAttribute(normal, start + sides);
      assert.ok(a.length() > 0.99 && a.distanceTo(b) < 1e-5);
    }
  } finally {
    geometry.dispose();
  }
});

function gravelContacts(scene, ground) {
  const stones = scene.children.find(
    (m) => m.isInstancedMesh && m.material.map?.isDataTexture,
  );
  assert.ok(stones?.count >= 8);
  const matrix = new T.Matrix4();
  const ray = new T.Raycaster(new T.Vector3(), new T.Vector3(0, -1, 0));
  const center = new T.Vector3();
  const scale = new T.Vector3();
  for (let i = 0; i < 8; i++) {
    stones.getMatrixAt(i, matrix);
    center.setFromMatrixPosition(matrix);
    scale.setFromMatrixScale(matrix);
    ray.ray.origin.set(center.x, 20, center.z);
    const [hit] = ray.intersectObject(ground, false);
    assert.ok(
      hit &&
        Math.abs(hit.point.y - center.y - (0.019 + 0.135 * scale.x)) < 0.0001,
    );
  }
  // Check the interpolated channel against the rendered floor, including
  // Eco, where the triangles are coarser than the analytic height field.
  const channel = scene.children.find((m) => m.geometry.attributes.waterDepth);
  const { position, waterDepth } = channel.geometry.attributes;
  const stride = channel.geometry.parameters.widthSegments + 1;
  for (let i = 44; i < position.count; i += stride) {
    ray.ray.origin.set(position.getX(i), 5, position.getZ(i));
    const [hit] = ray.intersectObject(ground, false);
    assert.ok(hit);
    assert.ok(
      Math.abs(position.getY(i) - hit.point.y - waterDepth.getX(i)) < 1e-5,
    );
  }
  const litter = scene.getObjectByName("Leaf litter");
  assert.ok(litter?.isInstancedMesh && litter.count >= 8);
  for (let i = 0; i < litter.count; i++) {
    litter.getMatrixAt(i, matrix);
    center.setFromMatrixPosition(matrix);
    for (const [x, z] of sockets) {
      assert.ok(Math.hypot(Math.abs(center.x) - x, center.z - z) > 0.549);
    }
    if (i % 17 !== 0) continue;
    ray.ray.origin.set(center.x, 20, center.z);
    const [hit] = ray.intersectObject(ground, false);
    assert.ok(hit && Math.abs(hit.point.y + 0.004 - center.y) < 0.0001);
  }
}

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
      const forest = createWoodland(scene, budget);
      try {
        assert.equal(forest.view, null);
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
        const ceiling = [60000, 110000, 210000, 300000][tier];
        assert.ok(
          triangles <= ceiling,
          "Grove triangles " + triangles + " exceed " + ceiling,
        );
        const ground = scene.children.find((m) => m.material.aoMap);
        assert.ok(ground?.material.aoMap.isDataTexture);
        const atlas = ground.material.aoMap.image;
        assert.equal(atlas.width, [128, 256, 384, 512][tier]);
        for (const [x, z] of sockets)
          for (const side of [-1, 1]) {
            const u = Math.floor(((x * side + 10) * atlas.width) / 20);
            const v = Math.floor(((z + 8) * atlas.height) / 14);
            assert.ok(atlas.data[4 * (u + v * atlas.width) + 1] < 65);
          }
        assert.ok(scene.children.every((obj) => !obj.material.alphaTest));
        sightlines(scene);
        gravelContacts(scene, ground);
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
            page: n === 0 ? 0 : 2,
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
            assert.equal(u.socketShade.value, n === 0 ? 1 : 0);
            assert.equal(u.day.value, n);
            assert.equal(u.rain.value, n);
            assert.equal(u.breeze.value, n);
            assert.equal(u.life.value, n);
          }
        }
      } finally {
        forest.dispose();
        assert.equal(forest.particles, 0);
      }
    },
  );
}

test("an incomplete scan script fails before creating any surface textures", () => {
  const url = "data:image/jpeg;base64,AA==";
  const color = { bark: url, floor: url, stone: url, sky: "AA==" };
  const normal = { barkNormal: url, floorNormal: url, stoneNormal: url };
  assert.equal(scanPayload(color, null, false).length, 3);
  assert.equal(scanPayload(color, normal, true).length, 6);
  for (const key of Object.keys(color))
    assert.throws(() => scanPayload({ ...color, [key]: "" }, normal, true));
  for (const key of Object.keys(normal))
    assert.throws(() => scanPayload(color, { ...normal, [key]: null }, true));
  assert.throws(() => scanPayload({ ...color, bark: "not an image" }, null, false));
});

test("software draws opaque instruments before the forest without moving the mist", () => {
  const scene = new T.Scene();
  const instrument = new T.Mesh();
  scene.add(instrument);
  const forest = createWoodland(scene, {
    software: true, tier: 1, detail: 1, plants: 1, particles: 1, textures: 1,
    shadows: false, water: true, reflections: false, occlusion: true,
  });
  try {
    assert.equal(instrument.renderOrder, 0);
    const grove = scene.children.slice(1);
    assert.ok(grove.some((m) => m.isInstancedMesh && m.renderOrder === 1));
    assert.ok(grove.some((m) => m.material.transparent));
    for (const obj of grove) {
      if (obj.material.transparent) assert.equal(obj.renderOrder, 0);
      else if (obj.material.aoMap) assert.equal(obj.renderOrder, 2.5);
      else assert.equal(obj.renderOrder, obj.isInstancedMesh ? 1 : 2);
      if (obj.material.map?.isDataTexture)
        assert.equal(obj.material.map.anisotropy, 1);
    }
  } finally {
    forest.dispose();
  }
});

test("a sun ray reaches one canopy gap across roots and earth", () => {
  const sun = new T.Vector3();
  const gap = (x, y, z) => {
    const t = Math.max(0, 6.5 - y) / sun.y;
    return new T.Vector2(x + t * sun.x, z + t * sun.z);
  };
  for (const west of [0, 0.5, 1]) {
    for (const day of [0, 0.35, 1]) {
      woodlandSun(sun, day, west);
      const ground = gap(0, 0, 1);
      const root = gap(sun.x * 0.03, sun.y * 0.03, 1 + sun.z * 0.03);
      assert.ok(ground.distanceTo(root) < 1e-10);
      assert.equal(Math.sign(ground.x), Math.sign(west - 0.5));
    }
  }
});

test("study lens follows the moving stone and protects the farthest hinge", () => {
  const camera = new T.PerspectiveCamera(42, 1, 0.12, 95);
  const aim = new T.Vector3(1, 3, 0);
  camera.position.set(1, 3, 5);
  camera.lookAt(aim);
  const hinge = new T.Group();
  const stone = new T.Mesh(new T.SphereGeometry(0.5, 12, 8));
  hinge.add(stone);
  hinge.scale.setScalar(1.6);
  hinge.position.set(1, 3, -3);
  assert.ok(sharpDistance(camera, aim, [stone]) >= 8.8);
  hinge.position.z = 0;
  assert.equal(sharpDistance(camera, aim, [stone]), 6.35);
  stone.geometry.dispose();
  stone.material.dispose();
});

test("only a requested close study may allocate the HDR pass", () => {
  const p = { depthOfField: 65 };
  const frame = { page: 0, selected: "cpu", motion: true };
  const high = { tier: 2 };
  const soft = { ...high, software: true };
  assert.equal(aperture(p, frame, high), 0.65);
  assert.equal(aperture(p, frame, soft), 0);
  for (const gpu of [soft, high]) {
    const still = { ...frame, motion: false };
    assert.equal(aperture(p, { ...still, blurred: true }, gpu), 0);
    assert.equal(aperture(p, { ...still, blurred: false }, gpu), 0.65);
  }
  assert.equal(aperture(p, { ...frame, motion: false }, soft), 0.65);
  assert.equal(aperture(p, { ...frame, selected: "", heart: true }, high), 0.65);
  assert.equal(aperture(p, frame, { tier: 1 }), 0);
  assert.equal(aperture({ ...p, contrast: true }, frame, high), 0);
  for (const state of [{ page: 2 }, { selected: "" }, { sheet: "ledger" }])
    assert.equal(aperture(p, { ...frame, ...state }, high), 0);
  let draws = 0;
  const lens = createOptics({
    extensions: { has: () => false },
    render: () => draws++,
  });
  lens.draw({}, {}, 0, 0);
  assert.equal(lens.unavailable, false);
  lens.draw({}, {}, 1, 5);
  assert.equal(draws, 2);
  assert.equal(lens.unavailable, true);
  assert.equal(lens.mib, 0);
  lens.dispose();
});

test("soil and water sample one canopy along the same moving sun ray", () => {
  const scene = new T.Scene();
  const grain = new T.Texture();
  const groveSun = { value: woodlandSun(new T.Vector3(), 0.5, 0) };
  const floor = surface({ groveSun }, grain, "floor", { textures: 1 });
  const shader = { ...T.ShaderLib.standard, uniforms: {} };
  floor.onBeforeCompile(shader);
  river(scene, { groveSun }, grain, { water: true }, null, level);
  const stream = scene.children[0];
  for (const part of [shader, stream.material]) {
    assert.equal(part.uniforms.groveSun, groveSun);
    assert.ok(part.fragmentShader.includes(canopyProjection));
    assert.match(part.fragmentShader, /canopyUv\((grovePos|pool), groveSun\)/);
  }
  assert.equal(floor.map, stream.material.uniforms.grain.value);
  stream.geometry.dispose();
  stream.material.dispose();
  floor.dispose();
  grain.dispose();
});

test("stationary placements keep colors, wind envelopes and upload versions", () => {
  // At x=2.1 the undisturbed point is beyond the right plane. The
  // vertex shader can bend its tip into view from two units up.
  const geometry = new T.BufferGeometry().setAttribute(
    "position",
    new T.Float32BufferAttribute([0, 2, 0, 0.01, 2, 0, 0, 2.01, 0], 3),
  );
  const mesh = new T.InstancedMesh(geometry, new T.MeshBasicMaterial(), 5);
  const xs = [-12, -1.5, 2.1, 11, 0];
  xs.forEach((x, i) => {
    mesh.setMatrixAt(i, new T.Matrix4().makeTranslation(x, -2, 0));
    mesh.setColorAt(i, new T.Color(i / 5, 0.2, 0.3));
  });
  const view = sightline([mesh]);
  const camera = new T.OrthographicCamera(-2, 2, 2, -2, 0.1, 25);
  const matrix = new T.Matrix4();
  const color = new T.Color();
  function inspect(x, expected) {
    camera.position.set(x, 0, 5);
    view.update(camera);
    assert.equal(mesh.count, expected.length);
    assert.equal(view.skipped, xs.length - expected.length);
    for (const [k, id] of expected.entries()) {
      mesh.getMatrixAt(k, matrix);
      mesh.getColorAt(k, color);
      assert.ok(Math.abs(matrix.elements[12] - xs[id]) < 0.00001);
      assert.ok(Math.abs(color.r - id / 5) < 0.00001);
    }
  }
  inspect(0, [1, 2, 4]);
  const version = () => [mesh.instanceColor.version, mesh.instanceMatrix.version];
  const before = version();
  inspect(0, [1, 2, 4]);
  inspect(0.01, [1, 2, 4]);
  assert.deepEqual(version(), before);
  inspect(11, [3]);
  inspect(30, []);
  inspect(-12, [0]);
  inspect(0, [1, 2, 4]);
  assert.ok(view.bytes > 0);
  mesh.castShadow = true;
  assert.equal(sightline([mesh]).bytes, 0);
  view.dispose();
  mesh.dispose();
  mesh.material.dispose();
  geometry.dispose();
});

test("software grove keeps every visible vertex across camera changes", () => {
  for (const occlusion of [false, true]) {
    const scene = new T.Scene();
    const forest = createWoodland(scene, {
      software: true, tier: 1, detail: 1, plants: 1, particles: 1, textures: 1,
      shadows: false, water: true, reflections: false, occlusion,
    });
    const stream = scene.children.find((m) => m.geometry.attributes.waterDepth);
    const floor = scene.children.find((m) => m.renderOrder === 2.5);
    assert.ok(stream.renderOrder < floor.renderOrder && floor.renderOrder < 3);
    const originals = scene.children
      .filter((m) => m.isInstancedMesh && !m.material.transparent)
      .map((mesh) => ({
        mesh,
        matrices: mesh.instanceMatrix.array.slice(),
        colors: mesh.instanceColor.array.slice(),
      }));
    assert.equal(originals.length, 6);
    const camera = new T.PerspectiveCamera(42, 1, 0.12, 95);
    const frustum = new T.Frustum();
    const matrix = new T.Matrix4();
    const point = new T.Vector3();
    const counts = [];
    for (const [aspect, eye, target] of [
      [1.6, [0, 3.25, 10], [0, 2.45, 0]],
      [1, [0.52, 2.37, 6.94], [0, 2.37, 1.94]],
      [2.6, [1.35, 3.47, 7.88], [-1.05, 1.25, 0.61]],
      [1.6, [0, 3.25, 10], [0, 2.45, 0]],
    ]) {
      camera.aspect = aspect;
      camera.position.set(...eye);
      camera.lookAt(...target);
      camera.updateProjectionMatrix();
      forest.view.update(camera);
      counts.push(forest.view.skipped);
      frustum.setFromProjectionMatrix(
        matrix.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse),
      );
      for (const { mesh, matrices, colors } of originals) {
        const position = mesh.geometry.attributes.position;
        let next = 0;
        for (let i = 0; i < matrices.length; i += 16) {
          matrix.fromArray(matrices, i);
          if (next < mesh.count && matrix.equals(new T.Matrix4().fromArray(mesh.instanceMatrix.array, next * 16))) {
            const color = (i / 16) * 3;
            assert.deepEqual(
              mesh.instanceColor.array.subarray(next * 3, next * 3 + 3),
              colors.subarray(color, color + 3),
            );
            next++;
            continue;
          }
          for (let j = 0; j < position.count; j++) {
            point.fromBufferAttribute(position, j).applyMatrix4(matrix);
            assert.ok(!frustum.containsPoint(point), "missing visible vertex");
          }
        }
        assert.equal(next, mesh.count);
      }
    }
    assert.ok(counts[0] > 0 && counts[1] > 0);
    assert.equal(counts[0], counts.at(-1));
    assert.ok(forest.view.bytes < 512 * 1024);
    console.log("Software grove triangle exclusions", counts.join("/"), "bytes", forest.view.bytes);
    forest.dispose();
  }
});
