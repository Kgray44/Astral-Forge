import test from "node:test";
import assert from "node:assert/strict";
import * as T from "three";
import { millSite, river } from "./universes/emberwild/woodlandAir.js";
import { createLandmarks } from "./universes/emberwild/landmarks.js";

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
    river(scene, {}, null, { water, reflections: false });
    const stream = scene.children[0];
    const { turning, beat } = stream.material.uniforms;
    const landmarks = createLandmarks(scene);
    const rotor = scene.getObjectByName("Mill rotor");
    const wakes = scene.getObjectByName("Paddle wakes");
    const positions = wakes.geometry.getAttribute("position");
    assert.equal(wakes.material.uniforms.beat, beat);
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
    const start = beat.value.clone();
    assert.equal(turning.value, 1);
    const level = stream.geometry.getAttribute("position").getY(0);
    const wakeHeight = wakes.getWorldPosition(new T.Vector3()).y;
    assert.ok(Math.abs(level - wakeHeight) < 1e-6);
    assert.ok(
      Math.abs(
        Math.hypot(millSite.shaft - level, millSite.crossing) -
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
    landmarks.dispose();
    assert.equal(turning.value, 0);
  }
});
