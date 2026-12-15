import test from "node:test";
import assert from "node:assert/strict";
import * as T from "three";
import { createLandmarks } from "./universes/emberwild/landmarks.js";

// Synthetic display inputs and recorded Canvas2D commands. Geometry, texture
// versions, transforms and visibility use Three.js without starting a GPU.
function canvas() {
  const noop = () => {};
  const image = { words: [], writes: 0, getContext: () => ctx };
  const ctx = {
    fillRect(x, y, w, h) {
      if (x === 0 && y === 0 && w === image.width && h === image.height)
        image.words.length = 0;
    },
    fillText(value, x, y) {
      assert.ok(x >= 0 && x <= image.width && y >= 0 && y <= image.height);
      image.words.push(value);
      image.writes++;
    },
    strokeRect: noop,
    moveTo: noop,
    lineTo: noop,
    beginPath: noop,
    stroke: noop,
    createLinearGradient: () => ({ addColorStop: noop }),
  };
  return image;
}

function sceneFor(t) {
  const before = globalThis.document;
  globalThis.document = { createElement: canvas };
  t.after(() => {
    if (before === undefined) delete globalThis.document;
    else globalThis.document = before;
  });
  const scene = new T.Scene();
  const landmarks = createLandmarks(scene);
  t.after(() => landmarks.dispose());
  let time = 0;
  return (page, fields = {}) => {
    landmarks.update({
      page,
      time: (time += 1 / 30),
      dt: 1 / 30,
      motion: true,
      weather: { sun: 0.62 },
      data: { relics: [] },
      ...fields,
    });
    scene.updateMatrixWorld(true);
    const visible = [];
    scene.traverseVisible((node) => {
      if (node.isMesh) visible.push(node);
    });
    const panels = visible
      .map((m) => m.material.map)
      .filter((map) => map?.isCanvasTexture);
    return { visible, panels };
  };
}

test("Landmarks have finite, noncollapsed surfaces and only appear on their own routes", (t) => {
  const show = sceneFor(t);
  const instance = new T.Matrix4();
  const valid = (matrix) => {
    assert.ok(matrix.elements.every(Number.isFinite));
    assert.notEqual(matrix.determinant(), 0);
  };
  for (const page of [0, 1, 2, 3, 4, 3, 2, 0]) {
    const { visible, panels } = show(page);
    assert.equal(visible.length > 0, page >= 2);
    assert.equal(panels.length, [0, 0, 1, 2, 0][page]);
    for (const mesh of visible) {
      // A missing default scale previously left the book and clock at NaN.
      valid(mesh.matrixWorld);
      for (const attr of Object.values(mesh.geometry.attributes))
        assert.ok(attr.array.every(Number.isFinite));
      if (mesh.isInstancedMesh)
        for (let i = 0; i < mesh.count; i++) {
          mesh.getMatrixAt(i, instance);
          valid(instance);
        }
    }
  }
});

const reading = (label, value, quality, observed = 1000) => ({
  label,
  metric: { value },
  reading: value == null ? "—" : value + " %",
  quality,
  observed,
});

test("The river keeps real zero and quality, drops unobserved or missing values and repaints only on change", (t) => {
  const show = sceneFor(t);
  const cpu = reading("CPU", 0, "Measured"),
    gpu = reading("GPU", 31, "Derived");
  const data = {
    relics: [
      reading("Stale", null, "Stale"),
      reading("No timestamp", 1, "Measured", null),
      cpu,
      gpu,
    ],
  };
  const [{ image }] = show(2, { data }).panels;
  assert.deepEqual(image.words, [
    "Present signals",
    "CPU   0 % · Measured",
    "GPU   31 % · Derived",
  ]);
  const clock = show(2, { data }).panels[0];
  const v = clock.version,
    writes = image.writes;
  show(2, { data: structuredClone(data) });
  assert.equal(clock.version, v);
  assert.equal(image.writes, writes);
  gpu.quality = "Estimated";
  show(2, { data });
  assert.equal(clock.version, v + 1);
  assert.ok(image.words.includes("GPU   31 % · Estimated"));
  data.relics = [reading("Unavailable", null, "Unsupported")];
  show(2, { data });
  assert.deepEqual(image.words, ["Present signals", "Awaiting readings"]);
  assert.equal(clock.version, v + 2);
});

test("Chronicle selection changes only the recorded leaf, including when motion is off", (t) => {
  const show = sceneFor(t);
  const panels = show(3).panels;
  const title = panels.find((p) => p.image.words.includes("The Chronicle"));
  const record = panels.find((p) => p.image.words.includes("Select a window"));
  assert.ok(title && record);
  const v = record.version,
    cover = title.version;
  const chapter = {
    name: "CPU",
    line: "33 % · Derived",
    stamp: "12:03:00 UTC",
  };
  show(3, { chapter });
  assert.deepEqual(record.image.words.slice(0, 3), Object.values(chapter));
  assert.equal(record.version, v + 1);
  const writes = record.image.writes;
  show(3, { chapter: { ...chapter } });
  assert.equal(record.version, v + 1);
  assert.equal(record.image.writes, writes);
  show(4);
  chapter.stamp = "12:04:00 UTC";
  show(3, { chapter, motion: false });
  assert.equal(record.version, v + 2);
  assert.ok(record.image.words.includes(chapter.stamp));
  show(3);
  assert.equal(record.version, v + 3);
  assert.ok(record.image.words.includes("Select a window"));
  assert.ok(!record.image.words.includes(chapter.line));
  assert.equal(title.version, cover);
});
