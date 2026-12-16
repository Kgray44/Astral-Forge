import test from "node:test";
import assert from "node:assert/strict";
import * as T from "three";
import { brook } from "./universes/emberwild/woodlandAir.js";
import { createLandmarks } from "./universes/emberwild/landmarks.js";

// Synthetic display inputs and recorded Canvas2D commands. Geometry, texture
// versions, transforms and visibility use Three.js without starting a GPU.
function canvas() {
  const noop = () => {};
  const image = { words: [], writes: 0, strokes: [], getContext: () => ctx };
  let path;
  const ctx = {
    fillRect(x, y, w, h) {
      if (x === 0 && y === 0 && w === image.width && h === image.height) {
        image.words.length = 0;
        image.strokes.length = 0;
        image.marks = 0;
      }
      if (this.fillStyle === "#85ffe5" && w === 8 && h === 8) image.marks++;
    },
    fillText(value, x, y) {
      assert.ok(x >= 0 && x <= image.width && y >= 0 && y <= image.height);
      image.words.push(value);
      image.writes++;
    },
    strokeRect: noop,
    moveTo(x, y) {
      path.push(["M", x, y]);
    },
    lineTo(x, y) {
      path.push(["L", x, y]);
    },
    beginPath() {
      path = [];
    },
    stroke() {
      for (const [, x, y] of path)
        assert.ok(Number.isFinite(x) && Number.isFinite(y));
      image.strokes.push({ ink: this.strokeStyle, path });
    },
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
    return { visible, panels, pick: landmarks.pick };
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

test("Seven oak boards share grain and each contact ring matches a seated foot", (t) => {
  const show = sceneFor(t);
  const { visible } = show(4);
  const boards = visible.find((m) => m.material.name === "Worn oak boards");
  assert.ok(
    boards.isInstancedMesh && boards.castShadow && boards.receiveShadow,
  );
  assert.equal(boards.count, 7);
  const mat = boards.material;
  assert.equal(mat.emissive.getHex(), 0);
  assert.equal(mat.bumpMap, mat.map);
  const supports = visible.filter(
    (m) =>
      m.geometry === boards.geometry &&
      m.material.map === mat.map &&
      m !== boards,
  );
  assert.equal(supports.length, 1);
  assert.equal(supports[0].count, 6);
  const shader = { ...T.ShaderLib.standard, uniforms: {} };
  mat.onBeforeCompile(shader);
  const seats = shader.uniforms.seats.value;
  assert.equal(seats.length, 3);
  const bases = [];
  const matrix = new T.Matrix4();
  let top;
  for (let i = 0; i < boards.count; i++) {
    boards.getMatrixAt(i, matrix);
    const y = matrix.elements[13] + matrix.elements[5] / 2;
    if (i === 0) top = y;
    assert.equal(top, y);
  }
  for (const m of visible) {
    if (m.parent !== boards.parent || m.geometry.type !== "CylinderGeometry")
      continue;
    for (let i = 0; i < (m.isInstancedMesh ? m.count : 1); i++) {
      if (m.isInstancedMesh) m.getMatrixAt(i, matrix);
      else matrix.copy(m.matrix);
      const a = matrix.elements;
      if (Math.abs(a[13] - a[5] / 2 - top) < 1e-5)
        bases.push(new T.Vector3(a[12], a[14], a[0]));
    }
  }
  assert.equal(bases.length, 3);
  for (const foot of seats)
    assert.ok(bases.some((b) => foot.distanceTo(b) < 1e-5));
  const version = mat.map.version;
  show(0);
  const again = show(4).visible;
  assert.ok(again.includes(boards));
  assert.equal(again.length, visible.length);
  assert.equal(mat.map.version, version);
});

const reading = (
  id,
  label,
  value,
  quality = "Measured",
  unit = "%",
  observed = 30000,
) => ({
  id,
  label,
  metric: { value, unit },
  reading: value == null ? "—" : value + " " + unit,
  quality,
  observed,
});

const line = (image) => image.strokes.find((s) => s.ink === "#85ffe5")?.path;

test("River clock selects one actual signal, including zero, and repaints only on change", (t) => {
  const show = sceneFor(t);
  const frame = {
    channel: "busy",
    trace: [{ t: 30, busy: 0, gpu: 31 }],
    data: {
      relics: [reading("gpu", "GPU", 31, "Derived"), reading("busy", "CPU", 0)],
    },
  };
  const clock = show(2, frame).panels[0],
    image = clock.image;
  assert.deepEqual(image.words.slice(0, 3), ["CPU", "0 %", "Measured"]);
  assert.ok(
    image.words.includes("−30 s") && image.words.includes("00:00:30 UTC"),
  );
  assert.deepEqual(line(image).at(-1), ["L", 955, 298]);
  const v = clock.version,
    writes = image.writes;
  show(2, frame);
  show(2, structuredClone(frame));
  assert.equal(clock.version, v);
  assert.equal(image.writes, writes);
  frame.channel = "gpu";
  show(2, frame);
  assert.equal(clock.version, v + 1);
  assert.deepEqual(image.words.slice(0, 3), ["GPU", "31 %", "Derived"]);
  frame.data.relics[0].quality = "Estimated";
  show(2, frame);
  assert.ok(image.words.includes("Estimated"));
  assert.equal(clock.version, v + 2);
  frame.trace = [{ t: 29, gpu: 24 }, ...frame.trace];
  show(2, frame);
  assert.equal(clock.version, v + 3);
});

test("The engraved trace uses UTC spacing and breaks at gaps, missing samples, clock regressions and long pauses", (t) => {
  const show = sceneFor(t);
  const trace = [
    [-1, 50],
    [0, 0],
    [1, 25],
    [2, 50, true],
    [3, null],
    [4, 75],
    [8, 51],
    [7, 90],
    [8, NaN],
    [9, 0],
    [10, 101],
    [11, 26],
    [30, 100],
  ].map(([t, busy, gap]) => ({ t, busy, gap }));
  const [{ image }] = show(2, {
    trace,
    data: { relics: [reading("busy", "CPU", 100)] },
  }).panels;
  const path = line(image);
  assert.equal(image.marks, 8);
  assert.deepEqual(
    path
      .filter(([op]) => op === "M")
      .map(([, x]) => Math.round((30 * (x - 146)) / 809)),
    [0, 2, 4, 8, 7, 9, 11, 30],
  );
  assert.deepEqual(
    path
      .filter(([op]) => op === "L")
      .map(([, , y]) => Math.round((100 * (298 - y)) / 184)),
    [0, 25, 50, 75, 51, 90, 0, 26, 100],
  );
  assert.ok(Math.abs(path[2][1] - (146 + 809 / 30)) < 1e-6);
});

test("The clock clears stale ink and never substitutes another channel or an unobserved reading", (t) => {
  const show = sceneFor(t);
  const channel = "disk.8.read";
  const data = {
    relics: [
      reading("busy", "CPU", 11),
      reading(channel, "Disk 8 read", 0.25, "Derived", "MiB/s"),
    ],
  };
  const trace = [{ t: 30, busy: 11, [channel]: 0.25 }];
  const [{ image }] = show(2, { trace, channel, data }).panels;
  assert.ok(
    image.words.includes("0.25 MiB/s") && image.words.includes("MiB/s"),
  );
  assert.ok(line(image));
  for (const [value, quality, observed] of [
    [null, "Stale", 30000],
    [1, "Measured", null],
    [1, "Paused", 30000],
  ]) {
    data.relics[1] = reading(
      channel,
      "Disk 8 read",
      value,
      quality,
      "MiB/s",
      observed,
    );
    show(2, { trace, channel, data });
    assert.ok(
      image.words.includes(observed == null ? "Awaiting readings" : quality),
    );
    assert.equal(line(image), undefined);
  }
  show(2, { trace, channel: "absent", data });
  assert.ok(!image.words.includes("11 %"));
  assert.equal(line(image), undefined);
});

test("The wheel crosses the waterline and the clock retracts its index when a reading expires", (t) => {
  const show = sceneFor(t);
  const sample = (busy) =>
    show(2, {
      trace: [{ t: 30, busy }],
      data: {
        relics: [
          reading("busy", "CPU", busy, busy == null ? "Stale" : "Measured"),
        ],
      },
    }).visible;
  const zero = sample(0);
  const race = zero.find((m) => m.parent.name === "Mill rotor")?.parent;
  assert.ok(race);
  const bounds = new T.Box3().setFromObject(race);
  const origin = race.getWorldPosition(new T.Vector3());
  assert.ok(Math.abs(origin.z - brook(origin.x)) < 1e-5);
  assert.ok(bounds.min.y < -0.12 && bounds.max.y > 2);
  const index = zero.find((m) => m.name === "Clock needle");
  assert.ok(index);
  const low = index.getWorldPosition(new T.Vector3()).y;
  assert.ok(sample(100).includes(index));
  assert.ok(index.getWorldPosition(new T.Vector3()).y > low + 0.5);
  assert.ok(!sample(null).includes(index));
});

test("Only visible wheel, clock, lectern and sundial geometry accepts a pick", (t) => {
  const show = sceneFor(t);
  const towards = (x, y, z = 0) => {
    const eye = new T.Vector3(1.35, 3.47, 7.88);
    return new T.Raycaster(eye, new T.Vector3(x, y, z).sub(eye).normalize());
  };
  const { pick } = show(2);
  const wheel = towards(-2.65, 1.015, brook(-2.65) + 0.86),
    face = towards(0, 1.65, 0.151);
  assert.equal(pick(wheel), true);
  assert.equal(pick(face), true);
  assert.equal(pick(towards(9, 6)), false);
  assert.equal(pick(null), false);
  show(3);
  const leaf = towards(1, 1.65, 0.2);
  assert.equal(pick(leaf), true);
  assert.equal(pick(wheel), false);
  const open = show(3, { sheet: "book" });
  assert.equal(open.panels.length, 0);
  assert.equal(pick(leaf), false);
  show(4, { sheet: "bench" });
  assert.equal(pick(towards(1.025, 2.32, -0.08)), true);
  assert.equal(pick(towards(1.85, 0.45, 0.8)), false);
  show(0);
  assert.equal(pick(face), false);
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

test("Sanctuary and Archive defer downstream construction and picking", (t) => {
  const scene = new T.Scene();
  const landmarks = createLandmarks(scene);
  t.after(() => landmarks.dispose());
  for (const page of [0, 1, 0]) {
    landmarks.update({ page });
    assert.equal(landmarks.pick(new T.Raycaster()), false);
    assert.equal(scene.children.length, 0);
  }
});
