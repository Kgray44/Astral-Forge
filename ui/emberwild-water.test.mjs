import test from "node:test";
import assert from "node:assert/strict";
import * as T from "three";
import { millSite, river, shafts } from "./universes/emberwild/woodlandAir.js";
import { level } from "./universes/emberwild/woodland.js";
import { createLandmarks } from "./universes/emberwild/landmarks.js";

test("Current follows the bend, with matching distances on both banks", () => {
  const scene = new T.Scene();
  const contact = new T.Texture();
  const floor = new T.Mesh(
    new T.PlaneGeometry(),
    new T.MeshStandardMaterial({ aoMap: contact }),
  );
  scene.add(floor);
  for (const occlusion of [true, false]) {
    river(
      scene,
      {},
      null,
      { water: true, reflections: false, occlusion },
      null,
      level,
    );
    const stream = scene.children.at(-1);
    const { uv, position, waterDepth } = stream.geometry.attributes;
    const width = stream.geometry.parameters.widthSegments + 1;
    const far = position.count - width;
    const center = (i) => (position.getZ(i) + position.getZ(i + far)) / 2;
    assert.equal(waterDepth.count, position.count);
    assert.ok(position.count <= 595);
    for (let i = 0; i < position.count; i++) {
      const bed = level(position.getX(i), position.getZ(i));
      assert.ok(Math.abs(position.getY(i) - bed - waterDepth.getX(i)) < 1e-5);
    }
    assert.ok(waterDepth.array.some((d) => d < 0));
    assert.ok(waterDepth.array.some((d) => d > 0.4));
    let length = 0;
    for (let i = 0; i < width; i++) {
      if (i)
        length += Math.hypot(
          position.getX(i) - position.getX(i - 1),
          center(i) - center(i - 1),
        );
      assert.equal(uv.getX(i), uv.getX(i + far));
      assert.ok(Math.abs(uv.getX(i) - length) < 1e-4);
    }
    assert.ok(length > position.getX(width - 1) - position.getX(0));
    assert.equal(
      stream.material.uniforms.footprints.value,
      occlusion ? contact : null,
    );
  }
});

test("Light shafts and low mist share the original plane budget at all detail levels", () => {
  for (let detail = 0; detail <= 3; detail++) {
    const scene = new T.Scene();
    const haze = { value: 0.55 };
    shafts(scene, { haze }, { detail }, () => 0.5, null);
    assert.equal(scene.children.length, 1);
    const layers = scene.children[0];
    assert.equal(layers.count, 4 + 2 * detail);
    assert.equal(layers.material.uniforms.haze, haze);
    assert.equal(layers.material.depthWrite, false);
    assert.equal(layers.material.depthTest, true);
    const matrix = new T.Matrix4();
    for (let i = 0; i < layers.count; i++) {
      layers.getMatrixAt(i, matrix);
      assert.ok(matrix.elements.every(Number.isFinite));
      assert.ok(matrix.determinant() > 0);
      if (i >= layers.material.defines.SHAFT_COUNT)
        assert.ok(matrix.elements[13] < 2.2);
    }
  }
});

// Exercise the actual transforms and uniforms. The clock face is a stub,
// and this CPU-side check does not compile shaders or claim GPU coverage.
test("Paddle crests follow the rotor and disappear on leaving the River", (t) => {
  const previous = globalThis.document;
  const noop = () => {};
  const ctx = {
    createLinearGradient: () => ({ addColorStop: noop }),
    beginPath: noop,
    stroke: noop,
    moveTo: noop,
    lineTo: noop,
    fillRect: noop,
    fillText: noop,
    strokeRect: noop,
  };
  globalThis.document = { createElement: () => ({ getContext: () => ctx }) };
  t.after(() => {
    if (previous === undefined) delete globalThis.document;
    else globalThis.document = previous;
  });
  for (const water of [true, false]) {
    const scene = new T.Scene();
    river(scene, {}, null, { water, reflections: false }, null, level);
    const stream = scene.children[0];
    const { turning, beat } = stream.material.uniforms;
    const landmarks = createLandmarks(scene);
    assert.equal(scene.getObjectByName("Mill rotor"), undefined);
    assert.equal(scene.getObjectByName("Paddle wakes"), undefined);
    const step = (time, page = 2) => {
      landmarks.update({
        page,
        time,
        weather: { sun: 0.8 },
        data: { relics: [] },
      });
      scene.updateMatrixWorld(true);
    };
    step(0);
    const rotor = scene.getObjectByName("Mill rotor");
    const wakes = scene.getObjectByName("Paddle wakes");
    const positions = wakes.geometry.getAttribute("position");
    assert.equal(wakes.material.uniforms.beat, beat);
    const start = beat.value.clone();
    assert.equal(turning.value, 1);
    const waterY = stream.geometry.getAttribute("position").getY(0);
    const wakeHeight = wakes.getWorldPosition(new T.Vector3()).y;
    assert.ok(Math.abs(waterY - wakeHeight) < 1e-6);
    assert.ok(
      Math.abs(
        Math.hypot(millSite.shaft - waterY, millSite.crossing) -
          (millSite.lipRadius + millSite.lipDepth / 2),
      ) < 1e-6,
    );
    for (const side of [-1, 1]) {
      let high = -Infinity,
        low = Infinity;
      for (let i = 0; i < positions.count; i++) {
        if (Math.sign(positions.getX(i)) !== side) continue;
        high = Math.max(high, positions.getY(i));
        low = Math.min(low, positions.getY(i));
      }
      assert.ok(low < 0 && high > 0);
    }
    step(1);
    assert.equal(rotor.rotation.z > 0, water);
    for (const axis of ["x", "y"])
      assert.ok(
        Math.abs(
          beat.value[axis] - start[axis] - rotor.rotation.z * millSite.blades,
        ) < 1e-6,
      );
    assert.equal(wakes.geometry.getAttribute("position"), positions);
    step(2, 0);
    assert.equal(turning.value, 0);
    step(3);
    assert.equal(scene.getObjectByName("Mill rotor"), rotor);
    assert.equal(scene.getObjectByName("Paddle wakes"), wakes);
    landmarks.dispose();
    assert.equal(turning.value, 0);
  }
});
