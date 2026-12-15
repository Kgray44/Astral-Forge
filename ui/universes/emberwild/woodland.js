import * as T from "three";
import { canopy } from "./fieldLight.js";
import {
  Batch,
  block,
  branch,
  fern,
  shoot,
  tussock,
  boulder,
  instances,
  seeded,
} from "./woodlandForms.js";
import { grainMap, contactMap, surface } from "./woodlandSurface.js";
import { brook, bank, river, shafts, falling } from "./woodlandAir.js";

import { sockets } from "./relics-instruments.js";

const { PI, sin, cos, abs, max, min, hypot } = Math;
const TAU = PI * 2;
const clamp = (v) => min(1, max(0, v));
export function level(x, z) {
  const shore = clamp(1.06 - abs(z - brook(x)) / bank(x));
  const hill = max(0, abs(x) * 0.69 - z - 3.3);
  const relief =
    0.078 * sin(x * 2.31 + z) +
    0.041 * sin(z * 3.7 + x) +
    0.022 * cos(z * 5.6 + x * 3.4);
  const ridge = hill * (0.145 + 0.09 * sin(0.6 * x) + 0.055 * cos(z * 0.67));
  // The instruments stand on the surviving course of the foundation.
  const exposed = clamp(max(abs(x) - 5.45, -z - 1.48, z - 1.65));
  const bed = 0.014 + 0.053 * relief + exposed * (0.087 + relief + ridge);
  return bed * (1 - shore) - shore * 0.55;
}

// Bake contact darkening into the terrain once. Scale the footprint to
// the pediment or root flare without an extra screen-space pass.
function contactShade(x, z) {
  const dx = abs(x);
  const pedestal = hypot(x, z) - 0.65;
  const gate = hypot(dx - 4.43, z + 4.66 - 0.35 * Math.sign(x)) - 0.57;
  const trunks = hypot(dx - 7, z + 0.87) - 0.83;
  const glade = min(pedestal, gate, trunks);
  return 0.41 + 0.59 * clamp(glade * 0.82);
}

function floor(batch, budget) {
  const step = [0.36, 0.245, 0.19, 0.145][budget.detail];
  // Keep a fine stream bed and relax the tessellation over the far slopes.
  const rows = [];
  for (let z = 8; z > -47; z -= step * (1 + max(-z - 2, z - 4, 0) * 0.55))
    rows.push(z);
  const cols = [];
  for (let x = -41; x < 42; x += step * (1 + max(abs(x) - 7, 0) * 0.52))
    cols.push(x);
  const moss = new T.Color(0x535e3e),
    loam = new T.Color(0x483722);
  const slate = new T.Color(0x3f4138),
    c = new T.Color();
  const rand = seeded(0x371a8);
  rows.forEach((z, r) =>
    cols.forEach((x, col) => {
      const y = level(x, z);
      const patch =
        0.5 +
        0.36 * cos(z * 1.68 + x * 0.81) * sin(x * 1.2) +
        (rand() - 0.5) * 0.4;
      const edge = clamp((abs(z - brook(x)) / bank(x) - 0.7) * 2.3);
      c.copy(slate)
        .lerp(loam, edge)
        .lerp(moss, clamp(patch) * edge);
      const contact = budget.occlusion ? contactShade(x, z) : 1;
      const i = batch.vertex(
        x,
        y,
        z,
        c,
        contact * (0.68 + 0.47 * rand()),
        x * 0.76,
        z * 0.76,
      );
      if (col && r) batch.quad(i - cols.length - 1, i - cols.length, i, i - 1);
    }),
  );

  // Keep small gravel and plants in contact even on the coarse banks.
  // Sample the exact triangle emitted by Batch.quad along its a-c diagonal.
  return (x, z) => {
    let i = 0,
      j = 0;
    while (i < cols.length - 2 && cols[i + 1] < x) i++;
    while (j < rows.length - 2 && rows[j + 1] > z) j++;
    const u = clamp((x - cols[i]) / (cols[i + 1] - cols[i]));
    const v = clamp((z - rows[j]) / (rows[j + 1] - rows[j]));
    const a = (i + j * cols.length) * 3 + 1;
    const d = a + 3 * cols.length;
    const heights = batch.xyz;
    return (
      heights[a] * (1 - max(u, v)) +
      heights[d + 3] * min(u, v) +
      (u > v ? heights[a + 3] * (u - v) : heights[d] * (v - u))
    );
  };
}

function ruins(stone, bark, sprays, budget) {
  const rand = seeded(0x81254);
  const base = new T.Color(0x777460),
    edge = new T.Color(0x92876b),
    dark = new T.Color(0x45483c);
  // The highest course fell on the left. Keep the central break open to daylight.
  const r = 4.43,
    height = 3.23;
  for (const side of [-1, 1]) {
    const x = r * side,
      z = -4.66 + 0.35 * side;
    for (let i = 0; i < 7; i++) {
      const y = -0.22 + i * 0.54;
      const w = i === 0 || i === 6 ? 1.53 : 1.12;
      block(
        stone,
        rand,
        [x + rand() * 0.03, y, z],
        [w, 0.56, w * 1.16],
        i === 6 ? edge : base,
        0,
        rand() * 0.06,
      );
    }
    block(stone, rand, [x, 2.67, z], [1.36, 0.12, 1.57], dark);
    block(stone, rand, [x, 3.36, z], [1.59, 0.17, 1.85], edge);
    // A crown of hart's tongue fern spills over the damp lintel.
    const cress = seeded(side + 138);
    for (let j = 0; j < 12; j++) {
      const u = x + cress() * 1.47 - 0.74,
        v = 3.43 + cress() * 0.18;
      const length = 0.41 + cress() ** 2 * 1.09;
      sprays.push([
        u,
        v,
        z + 0.89,
        0.29 + length * 0.53,
        length,
        1,
        cress() * 0.91 - 0.48,
        0.07,
        Math.PI + cress() * 0.8 - 0.4,
        0x80974a,
      ]);
    }
    // Remnants of the second aisle.
    for (let k = 0; k < 3; k++) {
      const sx = side * (6.59 + k * 1.96),
        sz = z - 1.47 * k;
      const layers = side === 1 ? 8 - k * 2 : 3 + k * 2;
      for (let j = 0; j < layers; j++) {
        block(
          stone,
          rand,
          [sx, j * 0.65, sz],
          [1.21, 0.65, 1.44],
          base,
          rand() * 0.045,
          rand() * 0.08,
        );
      }
    }
  }
  for (let j = 0; j < 23; j++) {
    if (j >= 12 && j <= 15) continue;
    const a = (PI * (j + 0.5)) / 23,
      x = r * cos(a),
      y = height + r * sin(a),
      z = -4.66 + 0.35 * cos(a);
    const t = a - PI / 2;
    const thick = j === 11 ? 1.54 : 1.04 + rand() * 0.15;
    block(stone, rand, [x, y, z], [0.591, thick, 1.46], base, t, -0.08, 0.066);
    block(
      stone,
      rand,
      [x - cos(a) * 0.41, y - sin(a) * 0.41, z + 0.71],
      [0.527, 0.14, 0.15],
      edge,
      t,
      -0.08,
      0.066,
    );
    if (j === 11 || j === 16 || (budget.plants && rand() > 0.72)) {
      const n = 3 + budget.plants;
      for (let k = 0; k < n; k++) {
        const u = x + (rand() - 0.5) * 0.95,
          v = y + rand() * 0.27,
          len = 0.38 + rand() * 1.68;
        const path = [
          [u, v, z + 0.85],
          [u + 0.16, v - len * 0.44, z + 0.98],
          [u - 0.04, v - len, z + 1.06],
        ];
        branch(bark, path, [0.028, 0.022, 0.004], 4, dark, rand);
        sprays.push([
          u,
          v,
          z + 0.98,
          0.54,
          len,
          1,
          0,
          0,
          PI + rand() * 0.48 - 0.24,
          0x8eab50,
        ]);
      }
    }
  }
  // A submerged first course circles the dais. Missing stones open to water.
  for (let i = 0; i < 22; i++) {
    const a = (i * TAU) / 22,
      x = 1.81 * sin(a),
      z = 1.81 * cos(a);
    if (z > 1.08 || i === 9 || i === 18) continue;
    block(
      stone,
      rand,
      [x, 0.042, z],
      [0.47, 0.176, 0.55],
      base,
      rand() * 0.05,
      a,
    );
  }
  // Mossed rubble, gathered against the doorway rather than a uniform scatter.
  for (let i = 0; i < 13; i++) {
    const x = -3.66 - rand() * 2.26,
      z = -3.46 + rand() * 1.71;
    block(
      stone,
      rand,
      [x, level(x, z) + 0.26, z],
      [0.77, 0.68, 1.17],
      base,
      rand(),
      rand() * PI,
    );
  }
}

function trees(bark, sprays, budget) {
  const timber = new T.Color(0x503c2e),
    ash = new T.Color(0x71634e),
    vine = new T.Color(0x40331f);
  function oak(x, z, r, lean, index, near) {
    const random = seeded(1990 + index);
    const y = level(x, z) - 0.39;
    const layers = near ? 10 : 5;
    const sides = near ? 10 + budget.detail * 3 : 5 + budget.detail;
    const height = (near ? 11.1 : 16.4) + random() * 7;
    const tone = timber.clone().lerp(ash, random() * 0.76);
    const pts = [],
      radii = [];
    for (let j = 0; j <= layers; j++) {
      const t = j / layers,
        p = t * t * 0.64 + t * 0.36;
      const dx = (sin(t * 7 + index) * 0.43 + lean) * p;
      pts.push([
        x + dx + r * sin(t * 12) * 0.18,
        y + p * height,
        z + sin(index + 5 * t) * p,
      ]);
      radii.push(r * (0.96 - t * 0.69 + 0.71 * Math.exp(-t * 16)));
    }
    branch(bark, pts, radii, sides, tone, random);
    if (near) {
      for (let j = 0; j < 8; j++) {
        const a = (j * TAU) / 8 + random() * 0.61,
          dx = cos(a) * r,
          dz = sin(a) * r;
        const path = [0.44, 1.1, 1.83, 2.71, 3.72].map((rr, k) => {
          let u = x + dx * rr + sin(k * 2.14) * 0.21;
          const v = z + dz * rr + cos(k * 2.76) * 0.19;
          if (index < 2 && v > -1.65 && v < 1.82)
            u = Math.sign(x) * max(abs(u), 5.72 + 0.13 * sin(k));
          return [u, level(u, v) + [1.75, 0.82, 0.3, 0.12, -0.06][k] * r, v];
        });
        branch(
          bark,
          path,
          [0.53, 0.48, 0.36, 0.22, 0.035].map((v) => v * r),
          7,
          tone,
          random,
        );
      }
      for (let j = 0; j < 5; j++) {
        const start = random() * TAU;
        const path = Array.from({ length: 12 }, (_, k) => {
          const angle = start + k * 0.32 + 0.27 * sin(k * 0.73);
          const radius = r * (0.8 + 0.34 * Math.exp(-k * 0.71));
          const t = k * 0.64;
          return [
            x + cos(angle) * radius + (lean * t) / height,
            y + t,
            z + sin(angle) * radius,
          ];
        });
        branch(
          bark,
          path,
          path.map((_, i) => 0.079 - 0.004 * i),
          4,
          vine,
          random,
        );
      }
    }
    const count = near ? 4 + budget.plants : 2;
    for (let j = 0; j < count; j++) {
      const start = near ? 5 + (j % 4) : 2 + (j % 3);
      const [sx, sy, sz] = pts[start];
      const dx = (j % 2 ? -1 : 1) * (2.3 + random() * 2.3),
        dz = random() * 3.1 - (index < 2 ? 3.05 : 1.55);
      const h = 1.3 + random() * 2.51;
      const path = [
        [sx, sy, sz],
        [sx + dx * 0.31, sy + 1.13, sz + dz * 0.43],
        [sx + dx * 0.71, sy + h * 0.63, sz + dz * 0.78],
        [sx + dx, sy + h, sz + dz],
      ];
      // A near bough bends continuously up from its socket. Keep the
      // distant silhouette inexpensive with the four guide points alone.
      const limb = near
        ? new T.CatmullRomCurve3(path.map((p) => new T.Vector3(...p)))
            .getPoints(6)
            .map((p) => p.toArray())
        : path;
      branch(
        bark,
        limb,
        (near
          ? [0.39, 0.33, 0.28, 0.21, 0.13, 0.06, 0.009]
          : [0.34, 0.23, 0.107, 0.013]
        ).map((v) => v * r),
        near ? 7 : 4,
        tone,
        random,
      );
      const spraysPerLimb = near
        ? 2 + budget.plants
        : 1 + Number(budget.plants > 0);
      const foliage = seeded(7811 + index * 77 + j * 71);
      for (let k = 0; k < spraysPerLimb; k++) {
        // Every shoot begins on the actual branch centerline.
        const u = (0.59 + 0.41 * foliage()) * (limb.length - 1);
        const n = Math.floor(u);
        const p = limb[n].map((v, i) => v + (limb[n + 1][i] - v) * (u - n));
        const size = (near ? 1.16 : 2.2) + foliage() * 1.62;
        const tilt =
          (k % 2 ? -1 : 1) * (0.68 + foliage() * (index < 2 ? 0.65 : 1.5));
        const shade = [0x7f9444, 0x3d633a, 0x9aab59, 0x467e53][
          Math.floor(foliage() * 4)
        ];
        sprays.push([
          ...p,
          size,
          size,
          size,
          foliage() * 2.4 - 1.2,
          foliage() - 0.5,
          tilt,
          shade,
        ]);
      }
    }
  }
  // These six trunks determine the principal sightlines. Distant rows
  // get lower radial resolution and no buttress or vine geometry.
  const old = [
    [-6.87, -0.87, 0.97, 1.4],
    [7.12, -0.86, 1.18, -1.4],
    [-8.2, -5.4, 1.35, 2.8],
    [7.5, -6.6, 1.42, -1.84],
    [-3.54, -9.8, 0.81, -1.6],
    [3.36, -9.58, 0.85, 1.41],
  ];
  old.forEach((tree, i) => oak(...tree, i, true));
  const rand = seeded(0xb38f);
  for (let i = 0; i < 31 + budget.detail * 14; i++) {
    const z = -8.3 - rand() * 32;
    const x = (rand() - 0.5) * (12 - z * 1.31);
    oak(x, z, 0.13 + rand() * 0.53, rand() * 4 - 2.01, i + 10, false);
  }
  // Two close boughs frame the gate. Fine forks and drooping leaves
  // follow the underside and stop above the instruments at both sides.
  for (const side of [-1, 1]) {
    const wood = seeded(8998 + side);
    const p =
      side < 0
        ? [
            [-6.57, 4.24, -0.89],
            [-5.7, 5.33, -0.44],
            [-4.17, 5.98, -0.74],
            [-2.87, 6.72, -0.92],
            [-1.25, 6.84, -1.37],
          ]
        : [
            [6.76, 4.36, -0.81],
            [5.71, 5.2, -0.71],
            [5.05, 6.14, -0.88],
            [3.63, 6.38, -1.2],
            [2.39, 7.13, -1.66],
          ];
    const bough = new T.CatmullRomCurve3(p.map((q) => new T.Vector3(...q)));
    const curve = bough.getPoints(10).map((q) => q.toArray());
    branch(
      bark,
      curve,
      curve.map((_, k) => 0.018 + 0.32 * (1 - k / 10) ** 1.52),
      8,
      ash,
      wood,
    );
    const forks = 6 + budget.plants * 2;
    for (let j = 0; j < forks; j++) {
      const at = bough.getPoint(0.4 + (0.55 * (j + wood() * 0.6)) / forks);
      const tip = at
        .clone()
        .add(
          new T.Vector3(
            side * (wood() - 0.54) * 2.43,
            wood() * 0.61 - 0.39,
            wood() * 1.94 - 1.16,
          ),
        );
      const knot = at.clone().lerp(tip, 0.47);
      knot.y += wood() * 0.25;
      branch(
        bark,
        [at.toArray(), knot.toArray(), tip.toArray()],
        [0.064, 0.033, 0.006],
        4,
        ash,
        wood,
      );
      for (let k = 0; k < 3 + budget.plants; k++) {
        const root = knot.clone().lerp(tip, wood());
        const length = min(max(root.y - 5.15, 0.12), 0.49 + wood() * 0.88);
        sprays.push([
          ...root.toArray(),
          length,
          length,
          length,
          wood() * PI,
          wood() * 0.86 - 0.43,
          (k % 2 ? -1 : 1) * (1.49 + wood() * 1.62),
          wood() < 0.47 ? 0x59793c : 0x8b9b4b,
        ]);
      }
    }
  }
  // Fallen trunk beyond the left aisle.
  branch(
    bark,
    [
      [-8.1, 0.49, -1.72],
      [-6.58, 0.66, -1.4],
      [-4.78, 0.36, -2.14],
      [-3.98, 0.09, -2.32],
    ],
    [0.37, 0.36, 0.23, 0.14],
    8,
    ash,
    rand,
  );
}

function undergrowth(
  scene,
  rockMaterial,
  plantMaterial,
  oakMaterial,
  sprays,
  budget,
  contacts,
  terrainHeight,
) {
  const stones = [],
    fernbeds = [],
    sedges = [];
  const rand = seeded(0xccc7);
  const stone = (x, z, r) => {
    if (abs(x) < 5.58 + r && z > -1.57 - r && z < 1.67 + r) return;
    contacts?.stamp(x, z, 1.52 * r, 1.43 * r, 0.94);
    stones.push([
      x,
      terrainHeight(x, z) - 0.019 - r * 0.135,
      z,
      r,
      r * (0.6 + 0.54 * rand()),
      r * (0.7 + 0.46 * rand()),
      rand() * PI,
      rand() * 0.23,
      rand() * 0.41,
      rand() < 0.5 ? 0xe7ddc1 : 0xccd8cd,
    ]);
  };
  for (let i = 0; i < 143 + budget.detail * 56; i++) {
    const x = (rand() - 0.5) * 21,
      z = brook(x) + (rand() < 0.5 ? -1 : 1) * bank(x) * (0.52 + 0.73 * rand());
    stone(x, z, 0.044 + rand() ** 3 * 0.37);
  }
  for (let i = 0; i < 88 + budget.detail * 18; i++) {
    const x = (rand() - 0.5) * 28,
      z = -11 + rand() * 14;
    if (hypot(x, z) < 3.6) continue;
    stone(x, z, 0.19 + rand() ** 2 * min(2.56, hypot(x, z) * 0.16));
  }
  const plant = (list, x, z, r) => {
    contacts?.stamp(x, z, r * 0.54, r * 0.44, 0.81);
    list.push([
      x,
      terrainHeight(x, z) - 0.034,
      z,
      r,
      r * (0.86 + rand() * 0.25),
      r,
      rand() * TAU,
      rand() * 0.19,
      rand() * 0.28,
      rand() < 0.5 ? 0xf6edb7 : 0xc1e9c9,
    ]);
  };
  for (const [x, z, r] of [
    [-4.38, 2.94, 1.14],
    [4.38, 2.97, 1.2],
    [-2.71, -2.24, 1.21],
    [2.74, -2.41, 1.14],
    [-4.68, -2.61, 1.27],
    [4.99, -2.36, 1.51],
    [1.98, -2, 1.32],
    [-1.89, -2.61, 1.21],
  ])
    plant(fernbeds, x, z, r);
  for (let i = 0; i < 92 + budget.plants * 61; i++) {
    const x = (rand() - 0.5) * 18,
      z = -8.3 + rand() * 12.2;
    if (
      hypot(x, z) < 1.68 ||
      abs(z - brook(x)) < bank(x) * 0.89 ||
      (abs(x) < 5.87 && z > -1.97)
    )
      continue;
    const r = 0.37 + rand() * 0.68;
    if (i % 3 === 0) plant(fernbeds, x, z, r * 1.12);
    for (let j = 0; j < 3 + budget.plants; j++) {
      const u = x + rand() * 1.48 - 0.74,
        v = z + rand() * 1.25 - 0.66;
      if (abs(u) > 5.7 || v < -1.7)
        plant(sedges, u, v, r * (0.52 + rand() * 0.62));
    }
  }
  // New growth behind the ferns and on damp gravel at the water's edge.
  const buds = seeded(0x40ab);
  for (let i = 0; i < 80 + budget.plants * 29; i++) {
    const x = buds() * 15 - 7.5;
    const z = i % 3 ? -1.94 - buds() * 4.9 : brook(x) + bank(x) * 0.94;
    if (hypot(x, z) < 1.64) continue;
    const r = (z > 0 ? 0.23 : 0.43 + buds() * 0.84) * (0.73 + buds() * 0.36);
    sprays.push([
      x,
      terrainHeight(x, z) - 0.04,
      z,
      r,
      r,
      r,
      buds() * 1.61 - 0.7,
      buds() * 0.6 - 0.3,
      buds() * 1.38 - 0.69,
      buds() > 0.58 ? 0x778a39 : 0x4e783e,
    ]);
  }
  const sprayGeo = shoot(budget.plants, buds);
  instances(
    scene,
    boulder(budget.detail >= 2 ? 1 : 0, rand),
    rockMaterial,
    stones,
    budget.shadows,
  );
  instances(
    scene,
    fern(budget.plants, rand),
    plantMaterial,
    fernbeds,
    budget.shadows,
  );
  instances(scene, tussock(rand), plantMaterial, sedges);
  instances(scene, sprayGeo, oakMaterial, sprays, budget.shadows);
}

/** @param {T.Scene} scene @param {import("./types").Budget} budget */
export function createWoodland(scene, budget, scans) {
  const uniforms = Object.fromEntries(
    [
      "groveTime",
      "day",
      "rain",
      "snow",
      "autumn",
      "breeze",
      "life",
      "warmth",
      "haze",
      "socketShade",
      "heartGlow",
    ].map((k) => [k, { value: 0 }]),
  );
  const grain = grainMap(budget.textures, seeded(0x7020));
  const contacts = budget.occlusion ? contactMap(budget.textures) : null;
  if (contacts) {
    for (const side of [-1, 1]) {
      for (const [x, z] of sockets)
        contacts.stamp(x * side, z, 0.81, 0.73, 0.98, 1);
      contacts.stamp(4.43 * side, -4.66 + side * 0.35, 1.52, 1.43, 0.95);
      contacts.stamp(7 * side, -0.87, 2.05, 1.94, 0.98);
    }
    contacts.stamp(0, 0, 1.85, 1.71, 0.97);
  }
  const material = (kind, atlas) =>
    surface(uniforms, grain, kind, budget, atlas, scans?.[kind]);
  const rock = material("stone");
  const ground = new Batch(),
    stone = new Batch(),
    bark = new Batch(),
    sprays = [];
  const terrainHeight = floor(ground, budget);
  ruins(stone, bark, sprays, budget);
  trees(bark, sprays, budget);
  for (const [batch, mat] of [
    [ground, material("floor", contacts)],
    [stone, rock],
    [bark, material("bark")],
  ]) {
    const mesh = new T.Mesh(batch.geometry(), mat);
    mesh.castShadow = budget.shadows && batch !== ground;
    mesh.receiveShadow = true;
    scene.add(mesh);
  }
  undergrowth(
    scene,
    rock,
    material("fern"),
    material("oak"),
    sprays,
    budget,
    contacts,
    terrainHeight,
  );
  if (scans) canopy(scene, uniforms, scans.sky);
  river(scene, uniforms, grain, budget, scans?.sky);
  shafts(scene, uniforms, budget, seeded(0x16b), grain);
  const pool = falling(scene, uniforms, budget, seeded(0x88e));
  let active = 0,
    contact;
  return {
    get particles() {
      return active;
    },
    /** @param {import("./types").Frame} frame */
    update({
      time,
      weather,
      data,
      intensity,
      page = 0,
      dt = 0,
      motion = false,
    }) {
      const target = page === 0 ? 1 : 0;
      contact =
        !motion || contact == null
          ? target
          : contact + (target - contact) * (1 - Math.exp(-dt * 8));
      uniforms.socketShade.value = contact;
      uniforms.heartGlow.value = page === 0 ? 1 : page === 1 ? 0.45 : 0;
      uniforms.groveTime.value = time;
      uniforms.day.value = weather.sun;
      uniforms.rain.value = weather.rain;
      uniforms.snow.value = weather.snow;
      uniforms.autumn.value = weather.autumn;
      uniforms.breeze.value = (data.wind ?? 0) * intensity;
      uniforms.life.value = (data.activity ?? 0) * intensity;
      uniforms.warmth.value = weather.warmth;
      uniforms.haze.value = weather.fog;
      active =
        pool.motes +
        (weather.autumn > 0.001 ? pool.leaves : 0) +
        (max(weather.snow, weather.rain) > 0.001 ? pool.drops : 0);
    },
    dispose() {
      // The renderer owns all scene-attached geometry, instances and maps.
      active = 0;
    },
  };
}
