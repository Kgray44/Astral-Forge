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
      const f =
        0.95 +
        (flutes[j % sides] - 0.94) * (trunk ? 0.63 : 0.4) +
        (trunk ? 0.113 : 0.047) * ridge;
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
  const edge = Math.min(height, width, depth) * 0.058;
  const notch = [
    -height / 2,
    -height / 2 + edge,
    height / 2 - edge,
    height / 2,
  ];
  const shape = outline.map(([u, v]) => [
    u * (0.96 + rand() * 0.066),
    v * (0.96 + rand() * 0.07),
  ]);
  const lichen = new T.Color(0x839453);
  for (let row = 0; row < 4; row++) {
    const bevel = row === 0 || row === 3 ? edge : 0;
    for (let j = 0; j <= 8; j++) {
      const [u, v] = shape[j % 8];
      const h = notch[row] + edge * (rand() - 0.5) * 0.63;
      const w = u * (width / 2 - bevel + h * flare);
      const d = v * (depth / 2 - bevel);
      const a = w * ct - h * st;
      const idx = batch.vertex(
        x + a * cy + d * sy,
        y + h * ct + w * st,
        z + d * cy - a * sy,
        row === 3 && rand() < 0.56 && ct > 0.3 ? lichen : color,
        (row === 0 ? 0.48 : row === 3 ? 1.17 : 0.96) * (0.75 + rand() * 0.36),
        baseU + (row === 3 ? w : j * (width + depth) * 0.25),
        baseV + (row === 3 ? d : h),
      );
      if (j && row) batch.quad(idx - 10, idx - 1, idx, idx - 9);
    }
  }
  for (let j = 1; j < 7; j++) {
    batch.indices.push(
      start,
      start + j,
      start + j + 1,
      start + 27,
      start + j + 28,
      start + j + 27,
    );
  }
}

const TAU = PI * 2;
const moss = new T.Color(0x718056);
const lithic = new T.Color(0x6f736c);
export function boulder(detail, random) {
  const geo = new T.IcosahedronGeometry(1, detail);
  const pos = geo.getAttribute("position");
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
  const radial = normals.array.slice();
  geo.computeVertexNormals();
  for (let i = 0; i < normals.count; i++) {
    point.fromArray(radial, 3 * i);
    point.y *= 1.24;
    point
      .addScaledVector(new T.Vector3().fromBufferAttribute(normals, i), 0.31)
      .normalize();
    normals.setXYZ(i, point.x, point.y, point.z);
  }
  return geo;
}

// Each leaf is a bent strip. Offset shoulders, a raised back and a
// curling point give it a silhouette even when viewed from the side.
// u is the distance across the blade, v follows the midrib.
function blade(batch, color, light, root, reach, width, curl, twist) {
  const [x, y, z] = root;
  const [dx, dy, dz] = reach;
  const span = Math.hypot(dx, dz);
  const wx = (-dz * width) / span,
    wz = (dx * width) / span;
  const foot = batch.vertex(x, y, z, color, light * 0.53, 0.5, 0);
  for (const t of [0.28, 0.64]) {
    for (const sign of [-1, 1]) {
      const s = t + sign * (t < 0.5 ? 0.043 : -0.024);
      const edge = sign * (t < 0.5 ? 0.95 : 0.79);
      batch.vertex(
        x + dx * s + wx * edge,
        y + dy * s + curl * 4 * s * (1 - s) + edge * twist,
        z + dz * s + wz * edge,
        color,
        light * (0.85 + 0.34 * s + 0.086 * sign),
        0.5 + edge * 0.5,
        s,
      );
    }
  }
  const tip = batch.vertex(x + dx, y + dy, z + dz, color, light * 1.14, 0.5, 1);
  batch.indices.push(foot, foot + 2, foot + 1);
  batch.quad(foot + 1, foot + 2, foot + 4, foot + 3);
  batch.indices.push(foot + 3, foot + 4, tip);
}

// Alternate leaves around two asymmetrical twigs. Spending four faces
// on one leaf keeps the old cost of two diamond-shaped leaves per node.
export function shoot(tier, rand) {
  const batch = new Batch();
  const twig = new T.Color(0x796341);
  const color = new T.Color(0xffffff);
  const nodes = 3 + tier;
  for (const fork of [-1, 1]) {
    let previous;
    const phase = rand() * PI;
    for (let j = 0; j <= nodes; j++) {
      const t = j / nodes;
      const x = fork * (0.235 * t * t + 0.038 * sin(t * 5.2));
      const y = t * (fork < 0 ? 0.77 : 0.67);
      const z = fork * 0.113 * sin(t * 3.76);
      const radius = 0.008 - 0.006 * t;
      const stem = batch.vertex(x - radius, y, z, twig, 0.56, 0, 0);
      batch.vertex(x + radius, y, z, twig, 0.79, 1, 0);
      if (j) {
        batch.quad(previous, previous + 1, stem + 1, stem);
        const angle = phase + j * 2.4 + rand() * 0.31;
        const length = (0.19 + rand() * 0.103) * (1.12 - 0.28 * t);
        const lift = 0.012 + rand() * 0.093 + 0.038 * t;
        const gain = (0.47 + 0.42 * t) * (0.81 + 0.39 * rand());
        blade(
          batch,
          color,
          gain,
          [x, y, z],
          [cos(angle) * length, lift, sin(angle) * length],
          length * (0.278 + 0.085 * rand()),
          length * (0.092 + 0.16 * rand()),
          length * (rand() - 0.5) * 0.27,
        );
      }
      previous = stem;
    }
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
