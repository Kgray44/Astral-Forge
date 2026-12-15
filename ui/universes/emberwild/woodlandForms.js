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
      const a = (2 * PI * j) / sides + 0.078 * i;
      const f = flutes[j % sides];
      const r =
        radii[i] *
        f *
        (0.955 + (j === 0 || j === sides ? seam : rand()) * 0.09);
      const dx = r * cos(a),
        dz = r * sin(a);
      const idx = batch.vertex(
        p.x + axis.x * dx + other.x * dz,
        p.y + axis.y * dx + other.y * dz,
        p.z + axis.z * dx + other.z * dz,
        color,
        (0.66 + 1.11 * (f - 0.77)) * (i === 0 ? 0.48 : 1),
        (j / sides) * Math.max(1, Math.round(radii[0] * 3.3)) +
          0.025 * sin(i * 0.79),
        distance * 0.69 + 0.022 * cos(a * 2),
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

// Two branching stems with folded, individually angled blades. The two
// faces meet at the midrib, so leaves still have depth at a grazing angle.
export function shoot(tier, rand) {
  const batch = new Batch();
  const twig = new T.Color(0x786441);
  const blade = new T.Color(0xffffff);
  const nodes = 3 + tier;
  for (const fork of [-1, 1]) {
    let previous;
    for (let j = 0; j <= nodes; j++) {
      const s = j / nodes;
      const x = fork * 0.19 * s * s;
      const y = s * (fork < 0 ? 0.81 : 0.7);
      const z = fork * 0.073 * sin(s * 4.2);
      const radius = 0.008 - 0.005 * s;
      const stem = batch.vertex(x - radius, y, z, twig, 0.56, 0, 0);
      batch.vertex(x + radius, y, z, twig, 0.79, 1, 0);
      if (!j) {
        previous = stem;
        continue;
      }
      batch.quad(previous, previous + 1, stem + 1, stem);
      previous = stem;
      for (const side of [-1, 1]) {
        const a = fork * 1.17 + j * 1.46 + rand() * 0.43;
        const dx = side * cos(a),
          dz = side * sin(a);
        const len = 0.12 + rand() * 0.105;
        const height = 0.055 + 0.094 * rand();
        const c = (0.4 + 0.52 * s) * (0.78 + 0.66 * rand());
        const base = batch.vertex(x, y, z, blade, c * 0.74, 0.5, 0);
        batch.vertex(
          x + dx * len,
          y + height,
          z + dz * len,
          blade,
          c * 1.52,
          0.5,
          1,
        );
        for (const k of [-1, 1]) {
          const half = len * (0.48 + 0.08 * k);
          const width = len * k * 0.225;
          batch.vertex(
            x + dx * half - dz * width,
            y + height * 0.45 - 0.023 + k * len * 0.062,
            z + dz * half + dx * width,
            blade,
            c * (1.04 + k * 0.18),
            0.5 + 0.5 * k,
            0.45,
          );
        }
        batch.indices.push(base, base + 3, base + 1, base, base + 1, base + 2);
      }
    }
  }
  return batch.geometry();
}

export function fern(detail, rand) {
  const batch = new Batch();
  const fronds = 5 + detail;
  const teeth = 6 + detail * 2;
  const stem = new T.Color(0x99ae54);
  const color = new T.Color();
  for (let j = 0; j < fronds; j++) {
    const a = (TAU * j) / fronds + rand() * 0.39;
    const dx = cos(a),
      dz = sin(a);
    const reach = 0.52 + rand() * 0.48;
    const rise = 0.48 + rand() * 0.33;
    color.setHSL(
      0.219 + rand() * 0.079,
      0.32 + rand() * 0.16,
      0.224 + rand() * 0.093,
      T.SRGBColorSpace,
    );
    for (let k = 0; k <= teeth; k++) {
      const t = k / teeth;
      const x = reach * dx * t,
        z = reach * dz * t,
        y = rise * sin(t * (2.11 + 0.49 * reach));
      const r = 0.014 - 0.011 * t;
      const light = 0.24 + 1.21 * t;
      const i = batch.vertex(x - dz * r, y, z + dx * r, stem, light, 0, t);
      batch.vertex(x + dz * r, y, z - dx * r, stem, light, 1, t);
      if (!k) continue;
      batch.quad(i - 2, i, i + 1, i - 1);
      for (const sign of [-1, 1]) {
        const len =
          sign * (0.035 + 0.175 * sin(PI * t)) * (0.84 + rand() * 0.27);
        const mid = k === teeth ? 0.135 : 0.085;
        const fall = (rand() - 0.61) * 0.077;
        const width = (0.016 + 0.032 * sin(t * PI)) * (1 - detail * 0.076);
        const tip = batch.vertex(
          x + dz * len + dx * mid,
          y + fall,
          z - dx * len + dz * mid,
          color,
          light * 1.37,
          0.5,
          1,
        );
        for (const side of [-1, 1]) {
          const m = mid * 0.5 + side * width;
          batch.vertex(
            x + dz * len * 0.43 + dx * m,
            y + 0.028 + fall * 0.42,
            z - dx * len * 0.43 + dz * m,
            color,
            light,
            0.5 + side * 0.5,
            0.5,
          );
        }
        if (sign > 0) batch.quad(i, tip + 1, tip, tip + 2);
        else batch.quad(i, tip + 2, tip, tip + 1);
      }
    }
  }
  return batch.geometry();
}

export function tussock(rand) {
  const batch = new Batch();
  const c = new T.Color();
  for (let j = 0; j < 10; j++) {
    const a = rand() * TAU,
      dx = cos(a),
      dz = sin(a);
    const x = dx * rand() * 0.21,
      z = dz * rand() * 0.21;
    const h = 0.2 + rand() * 0.61,
      r = 0.008 + rand() * 0.019;
    c.setHSL(
      0.17 + rand() * 0.11,
      0.38,
      0.19 + rand() * 0.14,
      T.SRGBColorSpace,
    );
    const p = batch.vertex(x - dz * r, 0, z + dx * r, c, 0.17, 0, 0);
    batch.vertex(x + dz * r, 0, z - dx * r, c, 0.17, 1, 0);
    batch.vertex(
      x + dx * 0.09 + dz * r * 0.63,
      h * 0.71,
      z + dz * 0.09 - dx * r * 0.63,
      c,
      0.9,
      1,
      0.5,
    );
    batch.vertex(
      x + dx * 0.09 - dz * r * 0.63,
      h * 0.71,
      z + dz * 0.09 + dx * r * 0.63,
      c,
      0.9,
      0,
      0.5,
    );
    batch.vertex(x + dx * 0.28, h, z + dz * 0.28, c, 1.5, 0.5, 1);
    batch.quad(p, p + 1, p + 2, p + 3);
    batch.indices.push(p + 2, p + 4, p + 3);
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
