import * as T from "three";
import {
  add,
  carving,
  granite,
  mineral,
  prism,
  random,
} from "./relics-mesh.js";

const { PI, cos, sin } = Math;
const TAU = 2 * PI;

// Riftsawn oak. Redirect the fibres around two knots, with the smallest
// scratches resolving only near the bench. Linear texture, no external asset.
function oak() {
  const w = 512,
    h = 128,
    bytes = new Uint8ClampedArray(w * h * 4),
    next = random(311);
  for (let i = 0; i < w * h; i++) {
    const x = (i % w) / w,
      y = Math.floor(i / w) / h;
    const d = Math.hypot((x - 0.29) * 4, y - 0.61),
      e = Math.hypot((x - 0.81) * 4, y - 0.21);
    const flow =
      y +
      0.032 * sin(6.28 * x + 7 * y) +
      0.015 * cos(21 * x - 4 * y) +
      0.071 * Math.exp(-12 * d) +
      0.056 * Math.exp(-10 * e);
    const rings = sin(51 * flow + sin(11 * flow + 5 * x) * 2.2);
    const pore = Math.abs(sin(223 * flow + 2 * cos(27 * flow))) < 0.15;
    const knot = 1 - 0.81 * Math.exp(-15 * Math.min(d, e));
    const v =
      (161 +
        36 * rings +
        22 * sin(293 * flow) +
        54 * (next() - 0.5) -
        (pore ? 49 : 0)) *
      knot;
    bytes[i * 4] = v;
    bytes[i * 4 + 1] = v * 0.81;
    bytes[i * 4 + 2] = v * 0.69;
    bytes[i * 4 + 3] = 255;
  }
  const tex = new T.DataTexture(new Uint8Array(bytes.buffer), w, h);
  tex.generateMipmaps = true;
  tex.minFilter = T.LinearMipmapLinearFilter;
  tex.magFilter = T.LinearFilter;
  tex.wrapS = tex.wrapT = T.RepeatWrapping;
  tex.needsUpdate = true;
  return tex;
}
function put(parent, g, m, x, y, z, w = 1, h = w, d = w) {
  const mesh = new T.Mesh(g, m);
  mesh.position.set(x, y, z);
  mesh.scale.set(w, h, d);
  mesh.castShadow = mesh.receiveShadow = true;
  parent.add(mesh);
  return mesh;
}

// Bake static tilted accessories into the larger assembly before instancing.
function flatten(part) {
  const parent = part.parent;
  part.updateMatrix();
  for (const mesh of [...part.children]) {
    mesh.applyMatrix4(part.matrix);
    parent.add(mesh);
  }
  parent.remove(part);
}

// Collapse repeated joinery and tick marks into one draw per material and
// shape within each local frame. Moving assemblies retain their own transforms.
function castings(parent) {
  const batches = new Map();
  for (const obj of parent.children) {
    if (!obj.isMesh) continue;
    const key = obj.material.uuid + "/" + obj.geometry.uuid;
    if (!batches.has(key)) batches.set(key, []);
    batches.get(key).push(obj);
  }
  for (const meshes of batches.values()) {
    if (meshes.length < 2) continue;
    const first = meshes[0];
    const batch = new T.InstancedMesh(
      first.geometry,
      first.material,
      meshes.length,
    );
    batch.castShadow = first.castShadow;
    batch.receiveShadow = first.receiveShadow;
    meshes.forEach((mesh, i) => {
      mesh.updateMatrix();
      batch.setMatrixAt(i, mesh.matrix);
      parent.remove(mesh);
    });
    parent.add(batch);
  }
}

// One enamel face on the oak clock. Its horizontal scale follows the Core
// timestamp in seconds. Neither wheel phase nor render cadence advances it.
function waterClock(parent) {
  const canvas = document.createElement("canvas");
  canvas.width = 1024;
  canvas.height = 400;
  const ctx = canvas.getContext("2d");
  const map = new T.CanvasTexture(canvas);
  map.colorSpace = T.SRGBColorSpace;
  const face = new T.MeshStandardMaterial({
    map,
    color: 0x737668,
    roughness: 0.83,
    emissiveMap: map,
    emissive: 0xe8ecd9,
  });
  put(parent, new T.PlaneGeometry(3.55, 1.395), face, 0, 1.65, 0.151);
  const gold = "#ffcf73",
    light = "#fff0c5",
    mint = "#85ffe5";
  const glaze = ctx.createLinearGradient(0, 0, 100, 400);
  glaze.addColorStop(0, "#183c34");
  glaze.addColorStop(0.6, "#061b20");
  glaze.addColorStop(1, "#0d2926");
  function etch(color, width, path) {
    ctx.beginPath();
    ctx.strokeStyle = color;
    ctx.lineWidth = width;
    path();
    ctx.stroke();
  }
  function line(x1, y1, x2, y2) {
    ctx.moveTo(x1, y1);
    ctx.lineTo(x2, y2);
  }
  function text(word, x, y, color, size, width, align = "center") {
    ctx.textAlign = align;
    ctx.font = "bold " + size + "px Georgia, serif";
    ctx.fillStyle = color;
    ctx.fillText(word, x, y, width);
  }
  function ground() {
    ctx.fillStyle = glaze;
    ctx.fillRect(0, 0, 1024, 400);
    ctx.textBaseline = "middle";
    ctx.lineCap = ctx.lineJoin = "round";
    ctx.strokeStyle = "#c79145";
    ctx.lineWidth = 4;
    ctx.strokeRect(11, 11, 1002, 378);
    etch(gold, 3, () => {
      for (const sx of [-1, 1])
        for (const sy of [-1, 1]) {
          const x = sx === 1 ? 22 : 1002,
            y = sy === 1 ? 22 : 378;
          line(x + sx * 61, y, x + sx * 16, y + sy * 16);
          ctx.lineTo(x, y + sy * 61);
        }
    });
  }

  const left = 146,
    right = 955,
    top = 114,
    floor = 298;
  function plot(samples, end, unit) {
    let lo = 0,
      hi = unit === "%" || unit === "°C" ? 100 : 0;
    for (const p of samples) {
      if (p.value == null) continue;
      lo = Math.min(lo, p.value);
      hi = Math.max(hi, p.value);
    }
    // A labelled, linear scale for rate and power. Keep quiet links legible
    // without rounding nonzero values down to zero.
    if (hi === 0) hi = 1;
    const step = 10 ** Math.floor(Math.log10(hi));
    const ceiling = Math.ceil(hi / step) * step;
    if (Number.isFinite(ceiling) && ceiling >= hi) hi = ceiling;
    lo = Math.floor(lo);
    const X = (age) => right - ((right - left) * age) / 30;
    const Y = (value) => floor - (floor - top) * ((value - lo) / (hi - lo));
    etch("#577257", 2, () => {
      for (let i = 1; i <= 4; i++)
        line(left, floor - 46 * i, right, floor - 46 * i);
      for (let i = 0; i <= 30; i += 5) line(X(i), top, X(i), floor);
    });
    etch(gold, 4, () => {
      line(left - 8, top, left, top);
      ctx.lineTo(left, floor);
      ctx.lineTo(right + 7, floor);
      for (let i = 0; i <= 30; i++)
        line(X(i), floor, X(i), floor + (i % 5 ? 6 : 14));
    });
    text(String(+hi.toPrecision(5)), left - 16, top, gold, 44, 95, "right");
    text(unit, left - 16, 205, light, 40, 102, "right");
    text(String(lo), left - 16, floor, gold, 44, 95, "right");
    text("−30 s", left, 348, light, 44, 180);
    text("−15 s", X(15), 348, light, 44, 155);
    text(
      new Date(end * 1000).toISOString().slice(11, 19) + " UTC",
      right,
      348,
      light,
      42,
      301,
      "right",
    );

    // A solitary reading leaves a point. A break precedes the flagged
    // sample, matching the Astral trace and preserving true zero.
    etch(mint, 8, () => {
      let previous;
      for (const { t, value, gap } of samples) {
        if (value == null) {
          previous = undefined;
          continue;
        }
        const x = X(end - t),
          y = Y(value);
        if (previous == null || gap || t <= previous || t - previous > 2.4) {
          // Canvas implementations may discard a zero-length subpath.
          ctx.fillStyle = mint;
          ctx.fillRect(x - 4, y - 4, 8, 8);
          ctx.moveTo(x, y);
        }
        ctx.lineTo(x, y);
        previous = t;
      }
    });
    etch(gold, 4, () => {
      for (const p of samples) {
        if (!p.gap) continue;
        const x = X(end - p.t);
        line(x - 6, top - 13, x, top - 5);
        ctx.lineTo(x + 6, top - 13);
      }
    });
    const last = samples.at(-1);
    if (last.value != null) {
      const y = Y(last.value);
      etch(light, 7, () => {
        line(right, y - 10, right + 10, y);
        ctx.lineTo(right, y + 10);
        ctx.lineTo(right - 10, y);
        ctx.lineTo(right, y - 10);
      });
    }
  }

  let previousKey,
    priorTrace,
    priorChannel,
    priorMetric,
    priorQuality,
    priorTime;
  return (trace, channel, relic) => {
    const { metric, quality, observed } = relic ?? {};
    // Smoothing can replace the relic wrapper on every draw. The immutable
    // metric and its trace change only at publication or channel selection.
    if (
      previousKey &&
      trace === priorTrace &&
      channel === priorChannel &&
      metric === priorMetric &&
      quality === priorQuality &&
      observed === priorTime
    )
      return;
    priorTrace = trace;
    priorChannel = channel;
    priorMetric = metric;
    priorQuality = quality;
    priorTime = observed;
    const unit = metric?.unit;
    const label = relic?.label ?? channel ?? "Water clock";
    const end = trace?.at(-1)?.t;
    const valid = (n) =>
      Number.isFinite(n) &&
      (unit === "°C" || n >= 0) &&
      (unit !== "%" || n <= 100);
    const trusted = ["Measured", "Derived", "Estimated"].includes(quality);
    const live =
      trusted && unit && Number.isFinite(observed) && valid(metric.value);
    const samples = [];
    if (live && Number.isFinite(end) && Math.abs(end) <= 8.64e12) {
      let breakNext = false;
      for (const row of trace) {
        if (!Number.isFinite(row.t) || row.t < end - 30 || row.t > end) {
          breakNext = true;
          continue;
        }
        samples.push({
          t: row.t,
          gap: row.gap || breakNext,
          value: valid(row[channel]) ? row[channel] : null,
        });
        breakNext = false;
      }
    }
    const key = JSON.stringify([
      channel,
      label,
      quality,
      live && relic.reading,
      unit,
      samples,
    ]);
    if (previousKey === key) return;
    previousKey = key;
    ground();
    if (samples.some((s) => s.value != null)) {
      text(label, 62, 62, gold, 58, 299, "left");
      text(relic.reading, 518, 62, mint, 60, 309);
      text(quality, 962, 62, light, 48, 275, "right");
      plot(samples, end, unit);
    } else {
      text(label + (unit ? " · " + unit : ""), 512, 140, gold, 70, 880);
      text(
        (!trusted && quality) || "Awaiting readings",
        512,
        251,
        light,
        57,
        880,
      );
    }
    map.needsUpdate = true;
  };
}

function panel(parent, x, y, z, width, height, ink, paper, leaf) {
  const canvas = document.createElement("canvas");
  canvas.width = 768;
  canvas.height = 704;
  const ctx = canvas.getContext("2d"),
    h = canvas.height;
  const map = new T.CanvasTexture(canvas);
  map.colorSpace = T.SRGBColorSpace;
  const face = new T.MeshStandardMaterial({
    map,
    roughness: 0.86,
    emissiveMap: map,
    emissive: 0x998975,
  });
  const surface = new T.PlaneGeometry(width, height, 24, 5);
  {
    const p = surface.attributes.position;
    for (let i = 0; i < p.count; i++) {
      const u = 0.5 + (leaf * p.getX(i)) / width;
      const t = p.getY(i) / height;
      p.setZ(
        i,
        0.101 * sin(PI * Math.pow(u, 0.67)) +
          0.023 * t * cos(u * 12) +
          0.02 * u ** 4,
      );
      p.setY(i, p.getY(i) + 0.018 * sin(u * 7 + t));
    }
    surface.computeVertexNormals();
  }
  put(parent, surface, face, x, y, z);
  let previous;
  return (lines) => {
    const key = lines.join("\n");
    if (key === previous) return false;
    previous = key;
    ctx.fillStyle = paper;
    ctx.fillRect(0, 0, 768, h);
    const shade = ctx.createLinearGradient(
      leaf < 0 ? 768 : 0,
      0,
      leaf < 0 ? 0 : 768,
      0,
    );
    for (const [stop, tint] of [
      [0, "#47220692"],
      [0.065, "#48210920"],
      [0.26, "#fff3d42a"],
      [0.79, "#0000"],
      [1, "#59321345"],
    ])
      shade.addColorStop(stop, tint);
    ctx.fillStyle = shade;
    ctx.fillRect(0, 0, 768, h);
    const next = random(leaf === 1 ? 31 : 57);
    ctx.fillStyle = "#70411e19";
    for (let i = 0; i < 530; i++)
      ctx.fillRect(next() * 768, next() * h, next() * 7, 1 + next() * 3);
    ctx.strokeStyle = "#986928";
    ctx.lineWidth = 3;
    ctx.strokeRect(24, 24, 720, h - 48);
    ctx.lineWidth = 1.5;
    ctx.strokeRect(34, 34, 700, h - 68);
    for (const sx of [-1, 1])
      for (const sy of [-1, 1]) {
        const a = sx === 1 ? 41 : 727,
          b = sy === 1 ? 41 : h - 41;
        ctx.beginPath();
        ctx.moveTo(a + sx * 62, b);
        ctx.lineTo(a + sx * 15, b + sy * 15);
        ctx.lineTo(a, b + sy * 62);
        ctx.stroke();
        ctx.fillRect(a + sx * 4, b + sy * 4, 5, 5);
      }
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillStyle = ink;
    lines.forEach((line, i) => {
      ctx.font =
        i === 0
          ? "bold 65px Georgia"
          : i === 1
            ? "italic 60px Georgia"
            : "43px Georgia";
      ctx.fillText(line, 384, h * (0.27 + i * 0.22), 635);
    });
    ctx.font = "52px Georgia";
    ctx.fillStyle = "#96532b";
    ctx.fillText("❧", 384, h * 0.853, 125);
    map.needsUpdate = true;
    return true;
  };
}

// The sluice, lectern and instrument share cast brass fittings and quartered oak.
export function createLandmarks(scene) {
  const group = new T.Group();
  scene.add(group);
  function frame(parent, x = 0, y = 0, z = 0) {
    const child = new T.Group();
    child.position.set(x, y, z);
    parent.add(child);
    return child;
  }
  const river = frame(group),
    book = frame(group),
    bench = frame(group);
  const grain = oak(),
    pits = granite(128);
  function material(
    color,
    metalness = 0,
    roughness = 0.73,
    map = null,
    gleam = 0,
  ) {
    return new T.MeshStandardMaterial({
      color,
      metalness,
      roughness,
      map,
      bumpMap: map,
      bumpScale: metalness ? 0.04 : 0.12,
      emissive: gleam,
    });
  }
  const brass = material(0xeeba66, 0.73, 0.34, pits, 0x34200a),
    bronze = material(0x995837, 0.68, 0.57, pits, 0x1e1307),
    patina = material(0x427260, 0.44, 0.64, pits, 0x08180c),
    wood = material(0xd99460, 0.02, 0.76, grain, 0x140802),
    edge = material(0x885637, 0.03, 0.75, grain, 0x0b0302),
    vellum = material(0xeac899, 0, 0.83, pits, 0x372006),
    leather = material(0x9a3426, 0.05, 0.62, pits, 0x290602);
  const cube = new T.BoxGeometry(),
    ring = new T.TorusGeometry(1, 0.032, 6, 64),
    hoop = new T.TorusGeometry(1, 0.081, 7, 48),
    post = new T.CylinderGeometry(1, 1, 1, 16),
    peg = new T.SphereGeometry(1, 8, 6);
  function plate(parent, m, x, y, z, r, h) {
    const disc = put(parent, post, m, x, y, z, r, h, r);
    disc.rotation.x = PI / 2;
    return disc;
  }
  const crystal = mineral();
  crystal.uniforms.fill.value = 10;
  function gems(parent, x, y, z, forms) {
    const cuts = carving();
    forms.forEach(([u, v, w, r, h, lean, tint, heel = 0], i) =>
      prism(cuts, u, v, w, r, h, lean, tint, i, heel),
    );
    const mesh = add(parent, cuts.geometry(), crystal, true);
    mesh.position.set(x, y, z);
    return mesh;
  }

  // One soft contact texture shared by the legs and tabletop objects.
  const alpha = new Uint8Array(64 * 64 * 4);
  for (let i = 0; i < 4096; i++) {
    const r = Math.hypot((i % 64) - 31.5, Math.floor(i / 64) - 31.5) / 32;
    alpha[4 * i + 3] = 216 * Math.max(0, 1 - r * r) ** 2;
  }
  const mask = new T.DataTexture(alpha, 64, 64);
  mask.magFilter = T.LinearFilter;
  mask.needsUpdate = true;
  const shade = new T.MeshBasicMaterial({
    map: mask,
    transparent: true,
    depthWrite: false,
  });
  const plane = new T.PlaneGeometry();
  function contact(parent, x, y, z, w, d) {
    const spot = put(parent, plane, shade, x, y, z, w, d, 1);
    spot.rotation.x = -PI / 2;
    spot.castShadow = spot.receiveShadow = false;
  }
  // Sixteen buckets dip through the stream. The copper axle and its timber
  // trestles stay fixed as the two iron-bound rims move together.
  const race = frame(river, -3.26, 1.01, 0.76);
  for (const side of [-1, 1]) {
    const z = 0.215 * side;
    put(race, hoop, edge, 0, 0, z, 1.045);
    put(race, ring, bronze, 0, 0, z + side * 0.065, 1.064);
    put(race, ring, brass, 0, 0, z + side * 0.063, 0.999);
    plate(race, wood, 0, 0, z, 0.25, 0.13);
    for (let i = 0; i < 8; i++) {
      const a = (i * TAU) / 8;
      put(
        race,
        cube,
        wood,
        0.595 * cos(a),
        0.595 * sin(a),
        z,
        0.87,
        0.085,
        0.082,
      ).rotation.z = a;
      plate(
        race,
        brass,
        1.04 * cos(a),
        1.04 * sin(a),
        z + side * 0.088,
        0.043,
        0.03,
      );
    }
    const brace = frame(river, -3.26, 0.43, 0.76 + side * 0.45);
    for (const k of [-1, 1])
      put(brace, cube, edge, k * 0.31, -0.06, 0, 1.64, 0.165, 0.17).rotation.z =
        PI / 2 + k * 0.45;
    put(brace, cube, wood, 0, 0.53, 0, 0.63, 0.22, 0.26);
    flatten(brace);
  }
  for (let i = 0; i < 16; i++) {
    const a = (i * TAU) / 16;
    put(
      race,
      cube,
      wood,
      1.098 * cos(a),
      1.098 * sin(a),
      0,
      0.32,
      0.054,
      0.51,
    ).rotation.z = a + 0.28;
    put(
      race,
      cube,
      bronze,
      1.23 * cos(a + 0.039),
      1.23 * sin(a + 0.039),
      0,
      0.049,
      0.071,
      0.52,
    ).rotation.z = a;
  }
  plate(river, bronze, -3.26, 1.01, 0.76, 0.128, 1.45);
  plate(river, brass, -3.26, 1.01, 1.47, 0.22, 0.118);
  plate(river, patina, -3.26, 1.01, 1.55, 0.128, 0.07);
  castings(race);
  for (const x of [-1.97, 1.97]) {
    put(river, post, edge, x, 1, 0, 0.17, 2.82, 0.17);
    for (const y of [0.42, 0.82, 2.34, 2.49])
      put(river, post, brass, x, y, 0, 0.19, 0.071, 0.19);
    put(river, post, bronze, x, 2.42, 0, 0.197, 0.084, 0.197);
    gems(river, x, 2.52, 0, [[0, 0, 0, 0.139, 0.37, 0.03, 0x58e4be]]);
  }
  put(river, cube, edge, 0, 1.65, 0, 3.84, 1.63, 0.22);
  for (const side of [-1, 1]) {
    put(river, cube, wood, 0, 1.65 + side * 0.76, 0.102, 3.7, 0.131, 0.13);
    put(river, cube, brass, 0, 1.65 + side * 0.71, 0.16, 3.52, 0.026, 0.035);
    for (const y of [0.881, 2.42])
      plate(river, brass, side * 1.73, y, 0.17, 0.065, 0.053);
  }
  const clock = waterClock(river);
  castings(river);

  // Gilt signatures follow the curve of the binding. The left page carries
  // the archive device, the right follows the real Echo selection.
  put(book, post, edge, 0, 0.54, -0.18, 0.39, 1.92, 0.39);
  for (const y of [0.32, 0.42, 1.06])
    put(book, post, brass, 0, y, -0.18, 0.41, 0.066, 0.41);
  const lectern = frame(book, 0, 1.65, 0);
  lectern.rotation.x = -0.44;
  put(lectern, cube, edge, 0, 0, -0.255, 4.67, 2.25, 0.22);
  put(lectern, cube, wood, 0, -1.11, -0.012, 4.7, 0.14, 0.535);
  put(lectern, cube, brass, 0, -1.093, 0.261, 4.62, 0.033, 0.026);
  const left = frame(lectern),
    right = frame(lectern);
  let content;
  for (const sign of [-1, 1]) {
    const page = sign < 0 ? left : right;
    page.rotation.y = sign * 0.089;
    put(page, cube, leather, sign * 1.11, 0, -0.035, 2.19, 2.08, 0.177);
    for (let i = 0; i < 5; i++) {
      put(
        page,
        cube,
        i % 2 ? wood : vellum,
        sign * 1.064,
        0,
        0.07 + i * 0.021,
        2.064 - 0.004 * i,
        1.921 - 0.008 * i,
        0.023,
      );
    }
    for (const y of [-0.978, 0.978]) {
      put(page, cube, brass, sign * 2.039, y, 0.064, 0.285, 0.088, 0.07);
      plate(page, brass, sign * 2.149, y, 0.104, 0.058, 0.065);
    }
    const write = panel(
      page,
      sign * 1.056,
      0,
      0.18,
      2.037,
      1.9,
      "#471e12",
      "#f3d9a1",
      sign,
    );
    if (sign > 0) content = write;
    else write(["✦", "The Chronicle", "E C H O"]);
    castings(page);
  }
  put(lectern, cube, leather, 0, 0, 0.148, 0.062, 2.18, 0.127);
  put(lectern, cube, brass, 0, 0, 0.22, 0.018, 2.146, 0.035);
  put(
    lectern,
    cube,
    leather,
    -1.62,
    -1.035,
    0.187,
    0.119,
    0.597,
    0.042,
  ).rotation.z = -0.097;
  plate(lectern, brass, -1.592, -1.287, 0.219, 0.084, 0.028);
  castings(book);
  castings(lectern);
  // The artifice bench. Four turned legs, cross rails, wedged timber and
  // pinned bronze bindings support a working model of the light direction.
  const leg = new T.LatheGeometry(
    [
      [0.146, -0.42],
      [0.162, 0.12],
      [0.214, 0.17],
      [0.209, 0.23],
      [0.124, 0.31],
      [0.108, 0.48],
      [0.174, 0.57],
      [0.17, 0.617],
      [0.141, 0.662],
      [0.205, 0.724],
      [0.192, 0.927],
    ].map(([r, y]) => new T.Vector2(r, y)),
    16,
  );
  for (const side of [-1, 1]) {
    const x = side * 1.882;
    for (const z of [-0.823, 0.823]) {
      put(bench, leg, wood, x, 0, z);
      for (const y of [0.204, 0.593, 0.773])
        put(
          bench,
          post,
          bronze,
          x,
          y,
          z,
          y < 0.3 ? 0.221 : 0.192,
          0.038,
          y < 0.3 ? 0.221 : 0.192,
        );
      put(bench, post, brass, x, 0.63, z, 0.174, 0.023, 0.174);
      contact(bench, x, 0.148, z, 1.07, 0.89);
    }
    put(bench, cube, edge, x, 0.377, 0, 0.147, 0.133, 1.723);
    put(
      bench,
      cube,
      wood,
      side * 1.618,
      0.63,
      0.82,
      0.82,
      0.127,
      0.111,
    ).rotation.z = -side * 0.64;
  }
  put(bench, cube, edge, 0, 0.465, -0.813, 3.83, 0.187, 0.18);
  put(bench, cube, edge, 0, 0.8, 0.83, 3.91, 0.265, 0.225);
  contact(bench, 0, 0.132, 0, 5.85, 3.08);
  for (let i = -3; i <= 3; i++) {
    put(
      bench,
      cube,
      i % 2 ? wood : edge,
      0,
      1,
      i * 0.352,
      4.71 - 0.012 * cos(i * 3),
      0.24,
      0.343,
    ).rotation.y = i % 2 ? PI : 0;
  }
  // Carved valance with a copper keyline and alternating leaf cuts.
  for (const y of [0.908, 1.09])
    put(bench, cube, brass, 0, y, 1.232, 4.66, 0.018, 0.024);
  for (let i = -9; i <= 9; i++) {
    const x = i * 0.235;
    plate(bench, i % 2 ? bronze : brass, x, 1, 1.235, 0.035, 0.028);
    for (const side of [-1, 1])
      put(
        bench,
        cube,
        bronze,
        x + 0.068 * side,
        1,
        1.236,
        0.125,
        0.031,
        0.02,
      ).rotation.z = side * 0.67;
  }
  for (const sign of [-1, 1]) {
    put(bench, cube, bronze, sign * 2.21, 1, 1.234, 0.17, 0.252, 0.041);
    put(bench, cube, bronze, sign * 2.21, 1.119, 0, 0.17, 0.022, 2.455);
    plate(bench, brass, sign * 2.21, 1, 1.263, 0.051, 0.026);
  }

  const axis = frame(bench, 0, 2.32, -0.08);
  for (const [y, r, h, m] of [
    [1.158, 0.71, 0.071, edge],
    [1.216, 0.657, 0.062, brass],
    [1.269, 0.576, 0.064, patina],
    [1.31, 0.488, 0.029, bronze],
  ]) {
    put(bench, post, m, 0, y, -0.08, r, h, r);
  }
  contact(bench, 0, 1.133, -0.08, 2.02, 1.864);
  put(axis, hoop, bronze, 0, 0, 0, 1.025);
  for (const r of [0.956, 1.068]) put(axis, ring, brass, 0, 0, 0.055, r);
  put(axis, ring, patina, 0, 0, -0.077, 0.884);
  put(axis, ring, brass, 0, 0, 0, 0.743).rotation.y = 0.732;
  const arm = frame(axis);
  put(arm, ring, brass, 0, 0, 0, 0.885);
  put(arm, ring, bronze, 0, 0, 0, 0.823);
  for (let i = 0; i < 48; i++) {
    const a = (i * TAU) / 48;
    const major = i % 4 === 0;
    const x = cos(a),
      y = sin(a);
    put(
      axis,
      cube,
      major ? brass : bronze,
      0.938 * x,
      0.938 * y,
      0.071,
      major ? 0.237 : 0.098,
      0.023,
      0.051,
    ).rotation.z = a;
    if (major) {
      plate(axis, patina, 1.01 * x, 1.01 * y, 0.086, 0.064, 0.03);
      plate(axis, brass, 1.01 * x, 1.01 * y, 0.105, 0.029, 0.032);
      put(arm, peg, brass, 0.856 * x, 0.856 * y, 0, 0.044);
    }
  }
  for (const side of [-1, 1]) {
    put(axis, peg, brass, 0.987 * side, 0, 0, 0.119);
    put(
      axis,
      post,
      brass,
      side * 0.659,
      -0.767,
      0,
      0.044,
      0.546,
      0.044,
    ).rotation.z = side * 0.273;
    put(axis, post, bronze, 0, side * 0.683, 0, 0.036, 0.514, 0.036);
    put(axis, post, brass, 0, side * 0.492, 0, 0.119, 0.092, 0.119);
  }
  const lens = gems(axis, 0, 0, 0, [
    [0, -0.486, 0, 0.225, 0.986, 0.017, 0xf4bc55, 0.406],
    [-0.178, -0.246, -0.01, 0.115, 0.522, -0.08, 0x57d6c6, 0.143],
    [0.178, -0.246, -0.01, 0.115, 0.522, 0.08, 0x8feaef, 0.143],
  ]);
  castings(axis);
  castings(arm);

  // Three rolled leaves of vellum bound with leather and wired seals.
  for (let i = 0; i < 3; i++) {
    const x = -1.896 + i * 0.259,
      y = 1.258,
      z = -0.207 + 0.143 * i;
    contact(bench, x, 1.125, z, 0.54, 2.01);
    const scroll = frame(bench, x, y, z);
    scroll.rotation.y = -0.119 - i * 0.033;
    plate(scroll, vellum, 0, 0, 0, 0.125, 1.172);
    plate(scroll, leather, 0, 0, 0, 0.134, 0.159);
    for (const side of [-1, 1])
      plate(scroll, brass, 0, 0, 0.073 * side, 0.138, 0.028);
    for (const r of [0.103, 0.069, 0.037])
      put(scroll, hoop, wood, 0, 0, 0.589, r);
    put(scroll, peg, bronze, 0, 0.115, 0.003, 0.046);
    flatten(scroll);
  }
  // Mineral assay cups and a pair of brass dividers laid over a work slip.
  for (let i = 0; i < 2; i++) {
    const x = 1.274 + i * 0.529,
      z = -0.28 + 0.246 * i;
    contact(bench, x, 1.125, z, 0.741, 0.733);
    put(bench, post, bronze, x, 1.177, z, 0.245, 0.091, 0.245);
    put(bench, post, brass, x, 1.226, z, 0.224, 0.042, 0.224);
    gems(bench, x, 1.226, z, [
      [0, 0, 0, 0.115, 0.626 + 0.24 * i, 0.067, 0x68daca],
      [-0.103, 0, 0.025, 0.074, 0.412, -0.091, 0x53b996],
      [0.092, 0, 0.061, 0.085, 0.323, 0.065, 0x99dbff],
      [-0.012, 0, 0.105, 0.05, 0.313, -0.027, 0xc0eade],
    ]);
  }
  const work = frame(bench, 1.206, 1.131, 0.719);
  work.rotation.y = -0.105;
  put(work, cube, vellum, 0, 0, 0, 1.346, 0.014, 0.678);
  for (const r of [0.221, 0.169, 0.081])
    put(work, ring, bronze, -0.216, 0.011, 0, r).rotation.x = PI / 2;
  for (const side of [-1, 1]) {
    put(
      work,
      cube,
      brass,
      0.023,
      0.038,
      side * 0.116,
      0.866,
      0.044,
      0.044,
    ).rotation.y = -side * 0.279;
    put(
      work,
      cube,
      bronze,
      0.466,
      0.038,
      side * 0.242,
      0.193,
      0.03,
      0.027,
    ).rotation.y = -side * 0.279;
  }
  put(work, post, bronze, -0.393, 0.058, 0, 0.076, 0.073, 0.076);
  put(work, post, brass, -0.393, 0.103, 0, 0.039, 0.027, 0.039);
  flatten(work);
  castings(bench);

  let turn = 1,
    target;
  return {
    update({
      page,
      time,
      weather,
      data,
      chapter,
      motion,
      dt,
      sheet,
      trace,
      channel = "busy",
    }) {
      group.visible = page >= 2;
      river.visible = page === 2;
      book.visible = page === 3 && sheet !== "book";
      bench.visible = page === 4;
      target = river.visible
        ? river
        : book.visible
          ? lectern
          : bench.visible
            ? axis
            : null;
      if (!group.visible) return;
      const sun = weather.sun;
      crystal.uniforms.time.value = time;
      crystal.uniforms.heat.value = 0.29 * sun;
      crystal.uniforms.energy.value = 0.48 + 0.17 * sun;
      if (river.visible) {
        race.rotation.z = time * 0.23;
        clock(
          trace,
          channel,
          data.relics.find((r) => r.id === channel),
        );
      }
      if (book.visible) {
        const changed = content(
          chapter
            ? [chapter.name, chapter.line, chapter.stamp]
            : ["Echo", "Select a window", "Recorded readings"],
        );
        if (changed) turn = 0;
        turn = motion ? Math.min(1, turn + 3.2 * (dt ?? 0)) : 1;
        right.rotation.y = 0.089 - 0.116 * sin(turn * PI);
      }
      if (bench.visible) {
        arm.rotation.x = sun * 2.4 + 0.22;
        lens.rotation.y = time * 0.35;
      }
    },
    pick(ray) {
      return !!(target && ray && ray.intersectObject(target, true).length);
    },
    dispose() {
      target = null;
    },
  };
}
