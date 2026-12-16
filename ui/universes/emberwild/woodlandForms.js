import * as T from "three";

const { sin, cos, PI } = Math;
const Y = new T.Vector3(0, 1, 0),
  X = new T.Vector3(1, 0, 0);
export function seeded(seed) {
  return () => {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    return seed / 4294967296;
  };
}

// One indexed draw per surface family, including the small cut stones.
export class Batch {
  xyz = [];
  rgb = [];
  uv = [];
  indices = [];
  seams = [];
  surfaceNormals = [];
  vertex(x, y, z, color, gain, u, v) {
    this.xyz.push(x, y, z);
    this.rgb.push(color.r * gain, color.g * gain, color.b * gain);
    this.uv.push(u, v);
    return this.xyz.length / 3 - 1;
  }
  quad(a, b, c, d) {
    this.indices.push(a, b, c, c, d, a);
  }
  geometry() {
    const geo = new T.BufferGeometry();
    geo.setAttribute("position", new T.Float32BufferAttribute(this.xyz, 3));
    geo.setAttribute("color", new T.Float32BufferAttribute(this.rgb, 3));
    geo.setAttribute("uv", new T.Float32BufferAttribute(this.uv, 2));
    geo.setIndex(this.indices);
    geo.computeVertexNormals();
    // Use the blade derivatives at narrow leaf tips. Blend the radial
    // direction into broad trunks while retaining the fluted relief.
    if (this.surfaceNormals.length) {
      const n = geo.getAttribute("normal");
      const blended = new T.Vector3();
      for (const [index, normal, weight] of this.surfaceNormals) {
        const value = weight
          ? blended
              .fromBufferAttribute(n, index)
              .lerp(normal, weight)
              .normalize()
          : normal;
        n.setXYZ(index, value.x, value.y, value.z);
      }
    }
    // A wrapped bark UV needs two vertices but only one lighting normal.
    if (this.seams.length) {
      const normals = geo.getAttribute("normal");
      const n = new T.Vector3(),
        mate = new T.Vector3();
      for (const [a, b] of this.seams) {
        n.fromBufferAttribute(normals, a)
          .add(mate.fromBufferAttribute(normals, b))
          .normalize();
        normals.setXYZ(a, n.x, n.y, n.z);
        normals.setXYZ(b, n.x, n.y, n.z);
      }
    }
    geo.computeBoundingSphere();
    return geo;
  }
}

// Parallel transport a ring along the branch. Raised flutes run the length
// of the trunk and broaden into the buttress roots at its base.
export function branch(batch, path, radii, sides, color, rand) {
  const pts = path.map(([x, y, z]) => new T.Vector3(x, y, z));
  const tangent = new T.Vector3(),
    axis = new T.Vector3(),
    other = new T.Vector3();
  const flutes = Array.from({ length: sides }, () => 0.77 + 0.34 * rand());
  const trunk = radii[0] > 0.47;
  const grainPhase = flutes[0] * 13;
  let distance = 0;
  for (let i = 0; i < pts.length; i++) {
    const p = pts[i];
    if (i) distance += p.distanceTo(pts[i - 1]);
    tangent
      .subVectors(pts[Math.min(i + 1, pts.length - 1)], pts[Math.max(i - 1, 0)])
      .normalize();
    if (!i) axis.copy(Math.abs(tangent.y) > 0.9 ? X : Y);
    axis.addScaledVector(tangent, -axis.dot(tangent)).normalize();
    other.crossVectors(axis, tangent);
    const seam = rand();
    const start = batch.xyz.length / 3;
    batch.seams.push([start, start + sides]);
    for (let j = 0; j <= sides; j++) {
      const angle = (2 * PI * j) / sides;
      const a = angle + 0.047 * i + 0.093 * sin(i * 0.82 + grainPhase);
      // Long ridges fork and drift with the trunk. Preserve the seam
      // position through the full turn and soften narrow branch joints.
      const ridge = sin(3 * a + 0.64 * i + grainPhase) * cos(2 * a - 0.33 * i);
      const raw = flutes[j % sides] - 0.94;
      // Broad, continuous lobes at the cambium. Neighbouring sections
      // carry part of each ridge around the circumference.
      const lobe = trunk
        ? 0.5 * raw +
          0.25 *
            (flutes[(j + sides - 1) % sides] + flutes[(j + 1) % sides] - 1.88)
        : raw;
      const f = 0.95 + 0.43 * lobe + (trunk ? 0.096 : 0.039) * ridge;
      const r =
        radii[i] *
        f *
        (0.977 + (j === 0 || j === sides ? seam : rand()) * 0.046);
      const dx = r * cos(a),
        dz = r * sin(a);
      const idx = batch.vertex(
        p.x + axis.x * dx + other.x * dz,
        p.y + axis.y * dx + other.y * dz,
        p.z + axis.z * dx + other.z * dz,
        color,
        (0.87 + 0.94 * (f - 0.95)) * (i === 0 ? 0.48 : 1),
        (j / sides) * Math.max(1, Math.round(radii[0] * 3.3)) +
          0.037 * sin(i * 0.84 + angle + grainPhase),
        distance * 0.76 + 0.053 * cos(a * 2 + grainPhase),
      );
      if (trunk) {
        const before = Math.max(0, i - 1),
          after = Math.min(i + 1, pts.length - 1);
        const taper =
          (radii[before] - radii[after]) /
          Math.max(0.001, pts[before].distanceTo(pts[after]));
        const n = axis
          .clone()
          .multiplyScalar(cos(a))
          .addScaledVector(other, sin(a))
          .addScaledVector(tangent, taper)
          .normalize();
        batch.surfaceNormals.push([idx, n, 0.42]);
      }
      if (i && j) batch.quad(idx - sides - 2, idx - 1, idx, idx - sides - 1);
    }
  }
}

const outline = [
  [-0.82, -1],
  [0.79, -1],
  [1, -0.77],
  [1, 0.74],
  [0.72, 1],
  [-0.8, 1],
  [-1, 0.76],
  [-1, -0.71],
];
// Tapered chamfered masonry with a chipped top edge. The same profile
// serves as a radial voussoir or flat coping stone.
export function block(
  batch,
  rand,
  center,
  size,
  color,
  tilt = 0,
  yaw = 0,
  flare = 0,
  wear = 0.32,
) {
  const [x, y, z] = center,
    [width, height, depth] = size;
  const start = batch.xyz.length / 3;
  const baseU = rand(),
    baseV = rand();
  const ct = cos(tilt),
    st = sin(tilt),
    cy = cos(yaw),
    sy = sin(yaw);
  const edge = Math.min(height, width, depth) * (0.061 + 0.091 * wear);
  const notch = [
    -height / 2,
    -height / 2 + edge,
    height / 2 - edge,
    height / 2,
  ];
  // Cut one arris back more deeply. A common footprint for the four
  // rings keeps the two ends of the UV seam closed even on worn coping.
  const weathered = Math.floor(rand() * 8);
  const shape = outline.map(([u, v], i) => {
    const chip = wear * (i === weathered ? 0.24 : rand() * 0.08);
    return [
      u * (1 - chip + wear * (rand() - 0.5) * 0.14),
      v * (1 - chip + wear * (rand() - 0.5) * 0.11),
      wear * (rand() - 0.5) * 0.24,
      chip,
    ];
  });
  const lichen = new T.Color(0x73774d);
  const tiltX = (rand() - 0.5) * wear * 0.16;
  const tiltZ = (rand() - 0.5) * wear * 0.2;
  for (let row = 0; row < 4; row++) {
    const cap = row === 0 || row === 3;
    for (let j = 0; j <= 8; j++) {
      const [u, v, slip, chip] = shape[j % 8];
      const bevel = cap ? edge * (1 + chip) : 0;
      const h =
        notch[row] +
        Math.min(height, width, depth) * (u * tiltX + v * tiltZ + slip) -
        (row === 3 ? chip * edge * 1.8 : 0);
      const w = u * (width * 0.5 - bevel + h * flare);
      const d = v * (depth * 0.5 - bevel);
      const a = w * ct - h * st;
      const idx = batch.vertex(
        x + a * cy + d * sy,
        y + h * ct + w * st,
        z + d * cy - a * sy,
        row === 3 && slip > -0.012 && ct > 0.3 ? lichen : color,
        (row === 0 ? 0.48 : row === 3 ? 1.06 : 0.88) * (1 + slip - chip),
        baseU + (cap ? w : j * (width + depth) * 0.25),
        baseV + (cap ? d : h),
      );
      if (j && row) batch.quad(idx - 10, idx - 1, idx, idx - 9);
    }
  }
  // A recessed centre keeps the cap watertight around a chipped corner.
  for (const sign of [-1, 1]) {
    const h = sign * height * (0.5 - wear * 0.052);
    const centre = batch.vertex(
      x - h * st * cy,
      y + h * ct,
      z + h * st * sy,
      color,
      sign > 0 ? 0.95 : 0.49,
      baseU,
      baseV,
    );
    const offset = sign > 0 ? start + 27 : start;
    for (let j = 0; j < 8; j++) {
      const a = offset + j,
        b = a + 1;
      if (sign > 0) batch.indices.push(centre, b, a);
      else batch.indices.push(centre, a, b);
    }
  }
}

// The pier was cut from one stone. A recessed face and a pair of raised
// shoulders survive below the capital, interrupted by a diagonal fault.
export function pier(batch, rand, x, z, bottom, top, side, color) {
  const section = [
    [-0.78, -1],
    [0.71, -1],
    [1, -0.68],
    [1, 0.57],
    [0.86, 0.92],
    [0.62, 1],
    [0.55, 0.86],
    [0.45, 0.77],
    [0.28, 0.75],
    [0.22, 0.81],
    [-0.23, 0.81],
    [-0.35, 0.75],
    [-0.52, 0.78],
    [-0.61, 0.94],
    [-0.87, 0.91],
    [-1, 0.69],
    [-1, -0.65],
  ];
  const height = top - bottom;
  const split = side < 0 ? 0.42 : 0.68;
  const edges = section.map(([u, v]) => ({
    u: u * (0.965 + 0.067 * rand()),
    v: v * (0.97 + 0.053 * rand()),
    fault: 0.084 * side * u + 0.027 * (rand() - 0.5),
    chip: 0.027 + 0.068 * rand(),
  }));
  const rings = [
    [0, 1.16, 0.55],
    [0.116, 1.09, 0.93],
    [0.16, 1.02, 1],
    [split - 0.029, 1, 0.82],
    [split, 0.95, 0.35],
    [split + 0.018, 0.992, 0.72],
    [0.84, 0.965, 1],
    [0.915, 1.13, 0.74],
    [1, 1.18, 0.46],
  ];
  const start = batch.xyz.length / 3;
  const stride = edges.length + 1;
  for (const [i, [t, scale, light]] of rings.entries()) {
    const crack = i >= 3 && i <= 5;
    for (let j = 0; j < stride; j++) {
      const { u, v, fault, chip } = edges[j % edges.length];
      const r = scale - (i === 4 ? chip : 0);
      const y = t + (crack ? fault : 0);
      const idx = batch.vertex(
        x + u * r * 0.559 + side * (0.051 * t + (i > 4 ? 0.027 : 0)),
        bottom + height * y,
        z + v * r * 0.693,
        color,
        light * (v > 0 && v < 0.85 ? 0.67 : 1),
        j * 0.24,
        y * height * 0.8,
      );
      if (i && j) batch.quad(idx - stride - 1, idx - 1, idx, idx - stride);
    }
  }
  const foot = batch.vertex(x, bottom, z, color, 0.38, 0.5, 0.5);
  const cap = batch.vertex(x, top, z, color, 0.7, 0.5, 0.5);
  const upper = start + stride * (rings.length - 1);
  for (let i = 0; i < edges.length; i++) {
    batch.indices.push(
      foot,
      start + i,
      start + i + 1,
      cap,
      upper + i + 1,
      upper + i,
    );
  }
}

// A curled, shed leaf. The low central fold rests on the soil. Both
// margins and the bent tip rise above it and cast their own silhouette.
export function fallenLeaf() {
  const batch = new Batch(),
    color = new T.Color(0xffffff);
  const base = batch.vertex(-0.5, 0.011, 0, color, 0.49, 0.5, 0);
  for (const [x, width, lift] of [
    [-0.25, 0.19, 0.075],
    [0.12, 0.21, 0.046],
  ]) {
    batch.vertex(x + 0.028, lift, width, color, 0.88, 1, x + 0.5);
    batch.vertex(x, 0, 0.013, color, 1.08, 0.5, x + 0.5);
    batch.vertex(
      x - 0.038,
      lift * 1.54,
      -width * 0.86,
      color,
      0.69,
      0,
      x + 0.5,
    );
  }
  const end = batch.vertex(0.5, 0.117, -0.05, color, 1.09, 0.5, 1);
  batch.indices.push(base, 1, 2, base, 2, 3);
  batch.quad(1, 4, 5, 2);
  batch.quad(2, 5, 6, 3);
  batch.indices.push(4, end, 5, 5, end, 6);
  return batch.geometry();
}

// Small overlapping bracket fungi grow from damp bark. The concentric
// ridges turn under the narrow lip and return inside the parent trunk.
export function bracket(batch, root, yaw, radius, phase) {
  const [x, y, z] = root;
  const ribs = [
    [0.37, 0.077, 0x483422],
    [0.68, 0.193, 0x914829],
    [0.88, 0.126, 0x87553a],
    [1, 0.082, 0xc99759],
    [0.98, 0.023, 0xe8cd95],
    [0.37, -0.117, 0x73543d],
  ];
  for (const [i, [distance, rise, tone]] of ribs.entries()) {
    const color = new T.Color(tone);
    for (let j = 0; j <= 7; j++) {
      const t = (j / 7 - 0.5) * 1.84;
      const wave = sin(phase + t * 8.3);
      const d = radius * distance * (1 + 0.059 * wave);
      const u = d * cos(t),
        v = d * sin(t) * 0.79;
      const idx = batch.vertex(
        x + u * cos(yaw) - v * sin(yaw),
        y +
          radius *
            (rise + 0.043 * wave - 0.11 * t * t + 0.088 * t * sin(phase)),
        z + v * cos(yaw) + u * sin(yaw),
        color,
        0.53 + 0.52 * distance,
        distance * 0.34,
        t * 0.27,
      );
      if (i && j) batch.quad(idx - 9, idx - 8, idx, idx - 1);
    }
  }
}

const TAU = PI * 2;
const moss = new T.Color(0x718056);
const lithic = new T.Color(0x6f736c);
export function boulder(detail, random) {
  const geo = new T.IcosahedronGeometry(1, detail);
  const pos = geo.getAttribute("position");
  // Detail zero supplies one flat normal per face. The original positions
  // give the shared radial direction even at the lowest gravel tier.
  const radial = pos.array.slice();
  const colors = [],
    uv = [];
  const point = new T.Vector3();
  for (let i = 0; i < pos.count; i++) {
    point.fromBufferAttribute(pos, i);
    const { x, y, z } = point;
    const variation =
      0.08 * sin(5 * x + 3 * y) * cos(4 * z) + 0.09 * cos(8 * y + 4 * z);
    const c = y + variation > 0.37 ? moss : lithic;
    const light = (0.64 + 0.51 * y) * (0.87 + random() * 0.23);
    colors.push(c.r * light, c.g * light, c.b * light);
    point.multiplyScalar(0.92 + variation);
    pos.setXYZ(i, point.x, point.y * 0.83, point.z);
    uv.push(x + y * 0.13, z + y * 0.71);
  }
  geo.setAttribute("color", new T.Float32BufferAttribute(colors, 3));
  geo.setAttribute("uv", new T.Float32BufferAttribute(uv, 2));
  // Blend the faceted normal with the original ellipsoid. Lower edges
  // stay in the soil and the upper surface catches the broken sky.
  const normals = geo.getAttribute("normal");
  const facet = new T.Vector3();
  geo.computeVertexNormals();
  for (let i = 0; i < normals.count; i++) {
    point.fromArray(radial, 3 * i);
    point.y *= 1.24;
    point
      .addScaledVector(facet.fromBufferAttribute(normals, i), 0.31)
      .normalize();
    normals.setXYZ(i, point.x, point.y, point.z);
  }
  return geo;
}

// Three cross-sections give the blade a rounded shoulder and a narrowing
// nose. Fern pinnae retain their smaller two-section profile. The same
// opaque geometry defines the silhouette in both light and shadow.
const oval = [0.146, 0.4, 0.702];
const lance = [0.225, 0.59];
function blade(
  batch,
  color,
  light,
  root,
  reach,
  width,
  curl,
  twist,
  profile = lance,
) {
  const [x, y, z] = root;
  const [dx, dy, dz] = reach;
  const span = Math.hypot(dx, dz);
  const ux = -dz / span,
    uz = dx / span;
  const lean = twist * 0.42;
  const cup = width * (profile === oval ? 0.24 : 0.155);
  const roll = twist / width;
  function point(t, edge) {
    const arch = 4 * t * (1 - t);
    const offset = lean * arch + edge * width;
    const fold = cup * edge * edge;
    const index = batch.vertex(
      x + dx * t + ux * offset,
      y + dy * t + curl * arch + fold + twist * edge * (0.36 + t),
      z + dz * t + uz * offset,
      color,
      light * (0.63 + 0.48 * t + 0.17 * arch - 0.12 * edge * edge),
      0.5 + 0.5 * edge,
      t,
    );
    // Surface tangents along the midrib and across the curled margins.
    // Their cross product varies smoothly through the blade's twist.
    const slope = 4 - 8 * t;
    const tangent = new T.Vector3(
      dx + ux * lean * slope,
      dy + curl * slope + twist * edge,
      dz + uz * lean * slope,
    );
    const normal = new T.Vector3(
      ux,
      (2 * cup * edge) / width + roll * (0.36 + t),
      uz,
    )
      .cross(tangent)
      .normalize();
    batch.surfaceNormals.push([index, normal]);
    return index;
  }
  const base = point(0, 0);
  let previous;
  for (const t of profile) {
    const left = t - 0.018 - 0.018 * roll,
      right = t + 0.024 - 0.018 * roll;
    // A soft, asymmetrical ovate profile with the widest part below
    // the midpoint. Fold and taper are independent of projected size.
    const outline = (s) => Math.sqrt(4 * s * (1 - s)) * (1 - 0.32 * s);
    const a = point(left, -outline(left));
    const b = point(right, outline(right));
    if (previous == null) batch.indices.push(base, b, a);
    else batch.quad(previous, previous + 1, b, a);
    previous = a;
  }
  const tip = point(1, 0);
  batch.indices.push(previous, previous + 1, tip);
}

// Allocate the same face budget to fewer, fuller leaves. Attach each
// petiole along the actual stem segments and turn the next one toward
// the light through the golden angle.
export function shoot(tier, rand) {
  const batch = new Batch(),
    twig = new T.Color(0x786342);
  const color = new T.Color();
  const sections = [2, 3, 3, 4][tier];
  const leaves = [5, 6, 8, 9][tier];
  const phase = rand() * TAU;
  const stem = [];
  for (let j = 0; j <= sections; j++) {
    const t = j / sections;
    const x = 0.115 * t * t + 0.028 * sin(t * 5.8);
    const y = 0.46 * t - 0.063 * t * t;
    const z = 0.068 * sin(t * 4.24);
    const radius = 0.006 - 0.0047 * t;
    const index = batch.vertex(x - radius, y, z, twig, 0.53, 0, 0);
    batch.vertex(x + radius, y, z, twig, 0.72, 1, 0);
    if (j) batch.quad(index - 2, index - 1, index + 1, index);
    stem.push([x, y, z]);
  }
  for (let j = 0; j < leaves; j++) {
    const t = j / (leaves - 1);
    const u = (0.16 + 0.84 * t) * sections;
    const n = Math.min(sections - 1, Math.floor(u));
    const node = stem[n].map((v, i) => v + (stem[n + 1][i] - v) * (u - n));
    const angle = phase + j * 2.39996 + 0.31 * (rand() - 0.5);
    const length = (0.163 + 0.071 * rand()) * (1.11 - 0.43 * t * t);
    const lift = length * (0.65 * t + 0.46 * rand() - 0.29);
    const gain = (0.55 + 0.43 * t) * (0.85 + 0.29 * rand());
    color.setRGB(0.83 + 0.17 * t, 0.94 + 0.06 * rand(), 0.8 + 0.2 * rand());
    blade(
      batch,
      color,
      gain,
      node,
      [cos(angle) * length, lift, sin(angle) * length],
      length * (0.26 + 0.118 * rand()),
      length * (0.105 + 0.072 * rand()),
      length * (rand() - 0.5) * 0.215,
      oval,
    );
  }
  return batch.geometry();
}

export function fern(detail, rand) {
  const batch = new Batch();
  const fronds = 5 + detail;
  const teeth = 4 + detail;
  const stem = new T.Color(0x72853d);
  const color = new T.Color();
  for (let j = 0; j < fronds; j++) {
    const angle = (TAU * j) / fronds + rand() * 0.47;
    const reach = 0.52 + rand() * 0.43;
    const rise = 0.42 + rand() * 0.31;
    const curve = (rand() - 0.5) * 0.54;
    color.setHSL(
      0.215 + rand() * 0.076,
      0.32 + rand() * 0.16,
      0.217 + rand() * 0.079,
      T.SRGBColorSpace,
    );
    let previous;
    for (let k = 0; k <= teeth; k++) {
      const t = k / teeth;
      const dx = cos(angle + curve * t),
        dz = sin(angle + curve * t);
      const x = dx * reach * t,
        z = dz * reach * t;
      const y = rise * sin(t * (2.03 + 0.64 * reach));
      const r = 0.013 - 0.01 * t;
      const light = 0.26 + 1.02 * t;
      const start = batch.vertex(x - dz * r, y, z + dx * r, stem, light, 0, t);
      batch.vertex(x + dz * r, y, z - dx * r, stem, light, 1, t);
      if (k) {
        batch.quad(previous, start, start + 1, previous + 1);
        for (const sign of [-1, 1]) {
          const len =
            sign * (0.041 + 0.184 * sin(PI * t)) * (0.84 + rand() * 0.27);
          const run = k === teeth ? 0.113 : 0.086;
          const width = (0.023 + 0.047 * sin(t * PI)) * (1 - detail * 0.094);
          blade(
            batch,
            color,
            light,
            [x, y, z],
            [
              dz * len + dx * run,
              (rand() - 0.64) * 0.082,
              dx * -len + dz * run,
            ],
            width,
            0.016 + rand() * 0.018,
            sign * 0.015,
          );
        }
      }
      previous = start;
    }
  }
  return batch.geometry();
}

// Taper from an upright base into an outward arch at the tip.
export function tussock(rand) {
  const batch = new Batch();
  const color = new T.Color();
  for (let j = 0; j < 6; j++) {
    const angle = j * 2.4 + rand() * 0.39;
    const dx = cos(angle),
      dz = sin(angle);
    const base = rand() * 0.14;
    const height = 0.23 + rand() * 0.45;
    const reach = 0.19 + rand() * 0.29;
    const width = 0.014 + rand() * 0.024;
    color.setHSL(
      0.188 + rand() * 0.094,
      0.36,
      0.225 + rand() * 0.112,
      T.SRGBColorSpace,
    );
    let previous;
    for (const t of [0, 0.36, 0.71, 1]) {
      const r = width * (1 - t * t);
      const d = base + reach * t * t;
      const y = height * sin(t * 2.13);
      const i = batch.vertex(
        dx * d - dz * r,
        y,
        dz * d + dx * r,
        color,
        0.19 + t,
        0.5 - 0.5 * (1 - t * t),
        t,
      );
      if (t === 1) {
        batch.indices.push(previous, previous + 1, i);
      } else {
        batch.vertex(
          dx * d + dz * r,
          y,
          dz * d - dx * r,
          color,
          0.21 + 1.08 * t,
          0.5 + 0.5 * (1 - t * t),
          t,
        );
        if (t) batch.quad(previous, previous + 1, i + 1, i);
      }
      previous = i;
    }
  }
  return batch.geometry();
}

export function instances(scene, geo, material, placements, shadows = false) {
  const mesh = new T.InstancedMesh(geo, material, placements.length);
  const stamp = new T.Object3D();
  const tint = new T.Color();
  placements.forEach(([x, y, z, w, h, d, yaw, pitch, roll, color], i) => {
    stamp.position.set(x, y, z);
    stamp.scale.set(w, h, d);
    stamp.rotation.set(pitch, yaw, roll, "YXZ");
    stamp.updateMatrix();
    mesh.setMatrixAt(i, stamp.matrix);
    mesh.setColorAt(i, tint.set(color ?? 0xffffff));
  });
  mesh.castShadow = shadows;
  mesh.receiveShadow = true;
  scene.add(mesh);
  return mesh;
}
