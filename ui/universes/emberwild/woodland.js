import * as T from "three";
import { sightline } from "./sightline.js";
import { canopy } from "./fieldLight.js";
import {
  Batch,
  block,
  pier,
  fallenLeaf,
  bracket,
  branch,
  fern,
  shoot,
  tussock,
  boulder,
  instances,
  seeded,
} from "./woodlandForms.js";
import { grainMap, contactMap, surface, woodlandSun } from "./woodlandSurface.js";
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
  // Bound the skyline. A distant ridge sampled by the coarse grid should
  // roll behind the trunks, even at the widest spacing of the Eco mesh.
  const ridge =
    (1 - Math.exp(-hill * 0.115)) *
    (1.85 + 0.64 * sin(x * 0.29 - z * 0.11) + 0.43 * cos(z * 0.24 + x * 0.17));
  // The instruments stand on the surviving course of the foundation.
  const edge = clamp(max(abs(x) - 5.45, -z - 1.48, z - 1.65));
  const exposed = edge * edge * (3 - 2 * edge);
  const bed = 0.014 + 0.053 * relief + exposed * (0.087 + relief + ridge);
  return bed * (1 - shore) - shore * 0.55;
}

// Bake contact darkening into the terrain once. Scale the footprint to
// the pediment or root flare without an extra screen-space pass.
function contactShade(x, z) {
  const dx = abs(x);
  const pedestal = hypot(x, z) - 0.26;
  const gate = hypot(dx - 4.43, z + 4.66 - 0.35 * Math.sign(x)) - 0.57;
  const trunks = hypot(dx - 7, z + 0.87) - 0.83;
  const glade = min(pedestal, gate, trunks);
  return 0.61 + 0.39 * clamp(glade * 0.9);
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
      const crossing = abs(z - brook(x)) / bank(x);
      const edge = clamp((crossing - 0.7) * 2.3);
      // Capillary darkening follows the wetted margin on either bank.
      const damp = clamp(1.4 - crossing) * clamp((0.08 - y) * 7.4);
      c.copy(slate)
        .lerp(loam, edge)
        .lerp(moss, clamp(patch) * edge);
      const contact = budget.occlusion ? contactShade(x, z) : 1;
      const i = batch.vertex(
        x,
        y,
        z,
        c,
        contact * (0.85 + 0.29 * rand()) * (1 - 0.72 * damp),
        x * 1.08 + 0.027 * sin(z * 2.8),
        z * 1.08 + 0.025 * sin(x * 2.3),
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

function ruins(stone, bark, sprays, budget, terrainHeight, contacts) {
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
    // Seat the lower moulding in the bank on either side of the breach.
    // The foundation, split shafts and splayed capitals carry the arch.
    const ground = terrainHeight(x, z + 0.7);
    const plinth = min(1.36, ground + 0.28);
    const bed = seeded(side + 0x8ad0);
    block(
      stone,
      bed,
      [x, plinth - 0.29, z],
      [1.81, 0.69, 1.88],
      dark,
      0.021 * side,
      -0.06,
      -0.17,
      0.79,
    );
    block(
      stone,
      bed,
      [x, plinth + 0.056, z],
      [1.51, 0.17, 1.71],
      edge,
      0.019 * side,
      -0.06,
      0,
      0.67,
    );
    pier(stone, bed, x, z, plinth + 0.086, 2.93, side, base);
    block(
      stone,
      bed,
      [x, 2.86, z],
      [1.46, 0.156, 1.58],
      dark,
      0,
      -0.06,
      0.21,
      0.59,
    );
    block(
      stone,
      bed,
      [x, 3.094, z],
      [1.51, 0.432, 1.69],
      base,
      0.022 * side,
      -0.062,
      0.39,
      0.55,
    );
    block(
      stone,
      bed,
      [x, 3.36, z],
      [1.72, 0.195, 1.89],
      edge,
      0.018 * side,
      -0.059,
      0,
      0.73,
    );
    // Old stems have taken hold behind the lip and down the fault.
    const creeper = [
      [x + 0.71 * side, 3.39, z + 0.81],
      [x + 0.62 * side, 3.13, z + 0.98],
      [x + 0.59 * side, 2.73, z + 0.87],
      [x + 0.36 * side, 2.46, z + 0.68],
      [x + 0.42 * side, 2.22, z + 0.69],
      [x + 0.4 * side, plinth + 0.38, z + 0.65],
      [x + 0.65 * side, plinth + 0.04, z + 0.89],
    ];
    branch(
      bark,
      creeper,
      [0.039, 0.041, 0.034, 0.031, 0.024, 0.019, 0.005],
      4,
      dark,
      bed,
    );
    for (const j of [1, 2, 4, 5]) {
      sprays.push([
        ...creeper[j],
        0.64,
        0.71,
        0.7,
        bed() * 0.69,
        0.14,
        PI + side * (j % 2 ? 0.73 : -0.33),
        j % 2 ? 0x547146 : 0x66713b,
      ]);
    }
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
      const rise = (side === 1 ? 7.5 - k * 2 : 2.78 + k * 2) * 0.65;
      const foot = terrainHeight(sx, sz) - 0.21;
      if (rise <= foot + 0.42) continue;
      const shoulder = foot + (rise - foot) * 0.54;
      block(
        stone,
        bed,
        [sx, (foot + shoulder) / 2, sz],
        [1.39, shoulder - foot + 0.08, 1.51],
        dark,
        0.032 * side,
        0.093,
        -0.035,
        0.74,
      );
      block(
        stone,
        bed,
        [sx + 0.03 * side, (rise + shoulder) / 2, sz],
        [1.2, rise - shoulder, 1.34],
        base,
        0.047 * side,
        0.08,
        -0.044,
        0.96,
      );
      block(
        stone,
        bed,
        [sx + 0.078 * side, rise, sz],
        [1.32, 0.223, 1.38],
        edge,
        0.135 * side,
        0.21,
        0,
        1,
      );
    }
  }
  for (let j = 0; j < 23; j++) {
    if (j >= 12 && j <= 15) continue;
    const a = (PI * (j + 0.5)) / 23,
      x = r * cos(a),
      y = height + r * sin(a),
      z = -4.66 + 0.35 * cos(a);
    const t = a - PI / 2;
    const broken = j === 11 || j === 16;
    // Hanging vegetation varies by quality. Keep the stones identical
    // regardless of the number of shoots on the preceding voussoir.
    const mason = seeded(0x8100 + j);
    const thick = j === 11 ? 1.54 : 1.04 + mason() * 0.15;
    block(
      stone,
      mason,
      [x, y, z],
      [0.62, thick, broken ? 1.32 : 1.46],
      base,
      t,
      -0.08,
      0.066,
      broken ? 1 : 0.53,
    );
    block(
      stone,
      mason,
      [x - cos(a) * 0.41, y - sin(a) * 0.41, z + 0.71],
      [broken ? 0.31 : 0.56, broken ? 0.11 : 0.173, 0.18],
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
        const path = Array.from({ length: 5 }, (_, i) => {
          const t = i / 4;
          return [
            u + 0.091 * sin(k + t * 6),
            v - len * t,
            z + 0.65 + 0.32 * sin(t * 2.38),
          ];
        });
        branch(bark, path, [0.026, 0.019, 0.014, 0.009, 0.002], 3, dark, rand);
        const length = min(1.4, len);
        sprays.push([
          ...path[1],
          0.58,
          length,
          0.79,
          k,
          0.27,
          PI + rand() * 0.48 - 0.24,
          0x778745,
        ]);
        if (k === 0 || k === 2)
          sprays.push([
            ...path[3],
            0.48,
            0.59,
            0.51,
            -k,
            0.16,
            PI - 0.34,
            0x6e8341,
          ]);
      }
    }
  }
  // Eroded paving around the sill. Set each slab on the same triangles
  // as the stream bank and let the shattered outer edge sink into loam.
  const fracture = seeded(0x6c43);
  for (let i = 0; i < 22; i++) {
    const a = (i * TAU) / 22,
      radius = 1.76 + fracture() * 0.126;
    const x = radius * sin(a),
      z = radius * cos(a);
    if (z > 1.08 || i === 9 || i === 18) continue;
    const y = terrainHeight(x, z);
    const depth = 0.36 + fracture() * 0.25;
    const rise = 0.11 + fracture() * 0.084;
    contacts?.stamp(x, z, 0.43, 0.44, 0.84);
    block(
      stone,
      fracture,
      [x, y + 0.017, z],
      [0.49, rise, depth],
      base,
      (fracture() - 0.5) * 0.23,
      a + 0.19 * (fracture() - 0.5),
      0.03,
      0.94,
    );
    if (i % 3 === 1) {
      const px = x * 1.16,
        pz = z * 1.16;
      block(
        stone,
        fracture,
        [px, terrainHeight(px, pz), pz],
        [0.33, 0.127, 0.28],
        dark,
        -0.28,
        a + 0.42,
        0,
        1,
      );
      sprays.push([
        px,
        terrainHeight(px, pz) - 0.02,
        pz,
        0.35,
        0.31,
        0.27,
        a,
        -0.24,
        0.53,
        0x677948,
      ]);
    }
  }
  for (let i = 0; i < 13; i++) {
    const x = -3.66 - rand() * 2.26,
      z = -3.46 + rand() * 1.71;
    const w = 0.37 + 0.62 * rand();
    contacts?.stamp(x, z, w, 0.9 * w, 0.91);
    block(
      stone,
      rand,
      [x, terrainHeight(x, z) + w * 0.22, z],
      [w, w * (0.41 + 0.39 * rand()), w * 1.23],
      base,
      rand() * 0.69,
      rand() * PI,
      0,
      0.98,
    );
  }
}

function trees(bark, stone, sprays, budget, terrainHeight, contacts) {
  const timber = new T.Color(0x503c2e),
    ash = new T.Color(0x71634e),
    vine = new T.Color(0x40331f);
  function oak(x, z, r, lean, index, near) {
    const random = seeded(1990 + index);
    const y = terrainHeight(x, z) - 0.32;
    const frame = index < 2;
    const layers = near ? 11 : 7;
    const sides = near ? 11 + budget.detail * 3 : 5 + budget.detail;
    const height = (near ? 9.6 : 11.3) + random() * 5.4;
    // The taller field of view in narrow windows exposes the tops of
    // distant trees. Continue the crown above it without lifting the forks
    // along the bank or spending extra triangles on invisible sections.
    const crown = max(0, 3.3 + 0.72 * (10 - z) - y - height);
    const bend = frame ? 0.24 : 0.54 + random() * 0.66;
    const phase = index * 2.399;
    const windward = sin(phase * 2.1);
    if (near) contacts?.stamp(x, z, r * 2, r * 1.89, 0.94);
    const tone = timber.clone().lerp(ash, random() * 0.76);
    const pts = [],
      radii = [];
    for (let j = 0; j <= layers; j++) {
      const t = j / layers,
        p = t * t * 0.64 + t * 0.36;
      // Tall, distant leaders split toward the light. The extra
      // crown span bends as it rises and narrows to a fine silhouette.
      const top = clamp((t - 0.46) / 0.54);
      const sweep =
        top * top * (1.45 * windward + 0.18 * crown * sin(phase + 1.6)) +
        top * bend * sin(phase + 11 * t);
      const drift =
        bend * sin(t * (6.1 + 1.3 * windward) + phase) * sin(t * PI) + sweep;
      pts.push([
        x + lean * p + drift + r * sin(t * 12) * 0.13,
        y + p * height + crown * max(0, (t - 0.57) / 0.43) ** 2,
        z + bend * sin(phase + 5 * t) * sin(t * PI) + sin(index) * p,
      ]);
      radii.push(
        r *
          (0.94 - t * 0.68 + 0.46 * Math.exp(-t * 16)) *
          (1 - 0.79 * top * top),
      );
    }
    branch(bark, pts, radii, sides, tone, random);
    if (near) {
      if (frame) {
        const offset = index ? 2.71 : 0.49;
        const position = index ? 2.15 : 3.77;
        for (const [j, growth] of [0.79, 0.97, 0.81, 0.95].entries()) {
          const at = position + j * 0.197;
          const n = Math.floor(at),
            f = at - n;
          const p = pts[n].map((v, i) => v + (pts[n + 1][i] - v) * f);
          const radius = radii[n] * (1 - f) + radii[n + 1] * f;
          const angle = offset + 0.29 * sin(j * 1.98 + index);
          p[0] += 0.42 * radius * cos(angle);
          p[2] += 0.42 * radius * sin(angle);
          bracket(stone, p, angle, radius * growth, phase + j * 3.72);
        }
      }
      // Sink the flare into the drawn triangles. Let each tapered root
      // reappear once above the moss before it passes below the soil.
      for (let j = 0; j < 6; j++) {
        const a = (j * TAU) / 6 + random() * 0.53;
        const span = (2.2 + random() * 1.47) * r;
        const path = [[...pts[2]]];
        const widths = [0.42, 0.32, 0.24, 0.16, 0.092, 0.02].map((w) => w * r);
        for (let k = 1; k <= 5; k++) {
          const d = (0.14 + k * 0.172) * span;
          const turn = a + 0.135 * sin(j + k * 1.62);
          let u = x + cos(turn) * d;
          const v = z + sin(turn) * d;
          if (frame && v > -1.8 && v < 1.92)
            u = Math.sign(x) * max(abs(u), 5.67 + 0.055 * k);
          const width = widths[k];
          path.push([
            u,
            terrainHeight(u, v) + width * (k === 1 ? 0.82 : 0.18) - 0.018 * k,
            v,
          ]);
          contacts?.stamp(u, v, width * 1.8 + 0.13, width * 1.8 + 0.13, 0.78);
        }
        branch(bark, path, widths, 7, tone, random);
      }
      // Follow the taper and bends of the actual trunk, then bury the
      // tips. Smaller leaves gather where the climbing stems catch light.
      const ivy = seeded(2023 + index);
      for (let j = 0; j < 3; j++) {
        const path = [];
        const start = ((j + 0.24) * TAU) / 3;
        for (let k = 0; k <= 12; k++) {
          const u = k * 0.5;
          const n = Math.floor(u);
          const p = pts[n].map((v, i) => v + (pts[n + 1][i] - v) * (u - n));
          const angle = start + 0.29 * k + 0.3 * sin(k * 0.74 + j);
          const radius =
            (k === 12 ? 0.25 : 0.98) *
            (radii[n] + (radii[n + 1] - radii[n]) * (u - n));
          p[0] += cos(angle) * radius;
          p[2] += sin(angle) * radius;
          path.push(p);
          if (k > 1 && k < 12 && sin(angle) > 0.02 && (frame || k % 2)) {
            const size = 0.47 + ivy() * 0.53;
            sprays.push([
              ...p,
              size,
              size,
              size,
              ivy() * 1.3 - 0.65,
              ivy() * 0.7,
              (k % 2 ? -1 : 1) * (0.95 + ivy() * 1.54),
              ivy() < 0.56 ? 0x66793e : 0x47613a,
            ]);
          }
        }
        branch(
          bark,
          path,
          path.map((_, i) => 0.049 - i * 0.0037),
          4,
          vine,
          random,
        );
      }
    }
    const count = near ? 3 + budget.plants : 2;
    for (let j = 0; j < count; j++) {
      // Offset distant crowns vertically to break up the band of bare
      // trunks seen behind the arch when inspecting a relic.
      const start = near
        ? (frame ? 6 : 4) + (j % 3)
        : (j ? 5 : 2) - (index % 2);
      const [sx, sy, sz] = pts[start];
      const dx = (j % 2 ? -1 : 1) * (2.3 + random() * 2.3),
        dz = random() * 3.1 - (index < 2 ? 3.05 : 1.55);
      const h = (near ? 0.88 : 1.46) + random() * 1.97;
      const bow = sin(phase + 2.34 * j) * 0.52;
      const path = [
        [sx, sy, sz],
        [sx + dx * 0.29, sy + h * 0.49 + bow, sz + dz * 0.39 - bow],
        [sx + dx * 0.69, sy + h * 0.68 + bow * 0.72, sz + dz * 0.74 + bow],
        [sx + dx, sy + h, sz + dz],
      ];
      // Wind-shaped shoulders blend into finer, upturned tips.
      const steps = near ? 7 : 5;
      const limb = new T.CatmullRomCurve3(path.map((p) => new T.Vector3(...p)))
        .getPoints(steps)
        .map((p) => p.toArray());
      const widths = limb.map(
        (_, i) => r * (0.009 + (near ? 0.33 : 0.29) * (1 - i / steps) ** 1.56),
      );
      branch(bark, limb, widths, near ? 6 : 4, tone, random);
      // A shorter lateral grows from the shoulder of each prominent
      // bough. Its leaves follow the secondary stem through the bend.
      if (frame || (near && j === 0)) {
        const joint = limb[2];
        const side = sin(phase + j * 1.7) > 0.0 ? 1 : -1;
        const elbow = [
          joint[0] + dx * 0.112,
          joint[1] + 0.32,
          joint[2] + side * 0.32,
        ];
        const tip = [
          joint[0] + dx * 0.34,
          joint[1] + 0.49 + bow,
          joint[2] + side * 0.65,
        ];
        const fork = [joint, elbow, tip];
        branch(
          bark,
          fork,
          [0.102, 0.051, 0.009],
          5,
          tone,
          seeded(164 + index + j),
        );
        for (const [i, root] of [elbow, tip].entries()) {
          sprays.push([
            ...root,
            1.43,
            1.24,
            1.35,
            j * 1.21,
            0.12,
            side * (i ? 1.3 : -0.82),
            i ? 0x597441 : 0x70854a,
          ]);
        }
      }
      const spraysPerLimb = near
        ? 2 + budget.plants
        : 1 + Number(budget.plants > 0);
      const foliage = seeded(7811 + index * 77 + j * 71);
      for (let k = 0; k < spraysPerLimb; k++) {
        // Every shoot begins on the actual branch centerline.
        const u =
          (0.39 +
            0.61 * ((k + 0.16 + 0.78 * foliage()) / spraysPerLimb) ** 0.78) *
          (limb.length - 1);
        const n = Math.floor(u);
        const p = limb[n].map((v, i) => v + (limb[n + 1][i] - v) * (u - n));
        const size = (near ? 1.09 : 2.26) + foliage() * (near ? 1.03 : 1.28);
        const tilt =
          (k % 2 ? -1 : 1) * (0.68 + foliage() * (index < 2 ? 0.65 : 1.5));
        const shade = [0x80934c, 0x426644, 0x91a052, 0x52794b][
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
    [-6.87, -0.87, 0.81, 1.4],
    [7.12, -0.86, 0.95, -1.4],
    [-8.2, -5.4, 0.94, 2.8],
    [7.5, -6.6, 0.83, -1.84],
    [-3.67, -10.8, 0.49, -3.36],
    [4.34, -10.18, 0.57, 2.14],
  ];
  old.forEach((tree, i) => oak(...tree, i, true));
  const rand = seeded(0xb38f);
  // The river camera looks across the western bank. Place three trunks
  // along that bank instead of scattering every distant tree behind the gate.
  const west = [
    [-11.8, -1.64],
    [-14.1, -4.8],
    [-18.9, -6.3],
  ];
  for (let i = 0; i < 22 + budget.detail * 12; i++) {
    const z = -8.3 - rand() * 28;
    const x = (rand() - 0.5) * (12 - z * 1.31);
    const side = west[i];
    oak(
      side?.[0] ?? x,
      side?.[1] ?? z,
      (side ? 0.36 : 0.1) + rand() * 0.36,
      rand() * 6.5 - 3.25,
      i + 10,
      false,
    );
  }
  // Coppiced hazel occupies the open band below the high canopy.
  // Thin, leaning forks keep gaps for the distant shafts of daylight.
  const sapling = seeded(0x8521);
  for (const [x, z, h] of [
    [-6.1, -3.69, 2.4],
    [-2.36, -7.9, 3.6],
    [2.7, -6.47, 2.76],
    [5.97, -3.14, 2.34],
    [-0.95, -13.3, 3.8],
    [-10.1, -2.4, 2.69],
  ]) {
    const ground = terrainHeight(x, z);
    contacts?.stamp(x, z, 0.49, 0.45, 0.63);
    for (let j = 0; j < 3; j++) {
      const dx = (j - 1) * (0.95 + sapling() * 0.77);
      const dz = sapling() * 1.48 - 0.74;
      const rise = h * (1 - abs(j - 1) * 0.21 + sapling() * 0.19);
      const stem = [
        [x, ground - 0.13, z],
        [x + 0.14 * dx - 0.08, ground + rise * 0.33, z + dz * 0.28],
        [x + 0.71 * dx + 0.13, ground + rise * 0.63, z + dz * 0.87],
        [x + dx, ground + rise, z + dz],
      ];
      const rod = new T.CatmullRomCurve3(stem.map((p) => new T.Vector3(...p)))
        .getPoints(6)
        .map((p) => p.toArray());
      branch(
        bark,
        rod,
        [0.092, 0.073, 0.058, 0.042, 0.029, 0.016, 0.005],
        4,
        ash,
        sapling,
      );
      for (let k = 0; k < 3 + budget.plants; k++) {
        const u = 3.6 + (2.4 * k) / (2 + budget.plants);
        const n = min(5, Math.floor(u));
        const p = rod[n].map((v, i) => v + (rod[n + 1][i] - v) * (u - n));
        const size = 1.04 + sapling() * 0.86;
        sprays.push([
          ...p,
          size,
          size,
          size,
          sapling() * 2.9 - 1.45,
          sapling() - 0.5,
          (k % 2 ? -1 : 1) * (0.28 + sapling() * 1.33),
          sapling() < 0.5 ? 0x567340 : 0x859846,
        ]);
      }
    }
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
        // Distribute successive shoots around the actual fork. The
        // spring growth at its end is shorter and more upright.
        const along = (k + 0.83 * wood()) / (3 + budget.plants);
        const root =
          along < 0.36
            ? at.clone().lerp(knot, 0.54 + along * 1.27)
            : knot.clone().lerp(tip, (along - 0.36) / 0.64);
        const length = min(
          max((root.y - 5.15) * 1.36, 0.13),
          (0.76 + wood() * 0.69) * (1.12 - 0.28 * along),
        );
        sprays.push([
          ...root.toArray(),
          length,
          length,
          length,
          k * 2.39996 + side * 0.6 + wood() * 0.39,
          wood() * 0.76 - 0.42,
          side * (2.6 - along * 1.14 + wood() * 0.43),
          wood() < 0.47 ? 0x587641 : 0x899854,
        ]);
      }
    }
  }
  // The roots surface and dive across the eroded bank. Record the
  // contact under each exposed section without drawing a shadow plane.
  const duff = seeded(0x3264);
  function woodfall(points, radius, root = false) {
    const widths = [],
      path = [];
    for (const [k, [x, z, lift]] of points.entries()) {
      const t = k / (points.length - 1);
      const width = radius * (0.035 + 0.965 * (1 - t) ** (root ? 1.37 : 0.88));
      const y = terrainHeight(x, z) + lift * width;
      path.push([x, y, z]);
      widths.push(width);
      const extent = 2 * width + 0.074;
      contacts?.stamp(x, z, extent, extent, 0.84);
      if (k > 0) {
        const [a, , b] = path[k - 1];
        contacts?.stamp((x + a) / 2, (z + b) / 2, extent, extent, 0.64);
      }
    }
    branch(
      bark,
      path,
      widths,
      radius > 0.11 ? 6 : 4,
      root ? timber : ash,
      duff,
    );
    return path;
  }

  const right = woodfall(
    [
      [7.12, -0.86, 0.3],
      [6.54, -1.01, 0.66],
      [5.98, -1.34, 0.31],
      [5.34, -1.68, -0.13],
      [4.85, -2.03, 0.32],
      [4.14, -2.13, 0.45],
      [3.56, -2.37, 0.02],
      [2.91, -2.29, -1.1],
    ],
    0.32,
    true,
  );
  woodfall(
    [
      [right[4][0], right[4][2], 0.15],
      [4.34, -1.57, 0.4],
      [3.97, -1.36, 0.07],
      [3.82, -0.81, -1.22],
    ],
    0.11,
    true,
  );
  woodfall(
    [
      [-6.85, -0.91, 0.11],
      [-6.19, -0.53, 0.32],
      [-5.87, -0.04, 0.65],
      [-5.51, 0.28, 0.04],
      [-5.19, 0.61, 0.33],
      [-4.97, 1.34, -1.07],
    ],
    0.26,
    true,
  );
  woodfall(
    [
      [4.34, -10.18, 0.05],
      [4.14, -9.43, 0.49],
      [3.44, -8.66, 0.31],
      [3.18, -7.84, 0.04],
      [2.35, -7.14, 0.41],
      [1.62, -6.43, 0.15],
      [0.84, -6.28, -1.28],
    ],
    0.24,
    true,
  );

  // The old trunk caught in the breach. Short snapped forks lie beyond
  // the base of the gauges and in the gap beside the ring of paving.
  woodfall(
    [
      [-8.13, -1.76, -0.48],
      [-7.24, -1.34, 0.46],
      [-6.61, -1.53, 0.61],
      [-5.44, -1.91, 0.37],
      [-4.81, -2.14, 0.48],
      [-3.98, -2.32, -0.03],
    ],
    0.42,
  );
  woodfall(
    [
      [3.55, 0.92, -0.19],
      [3.33, 0.53, 0.65],
      [3.12, 0.46, 0.73],
      [2.76, 0.11, 0.54],
      [2.27, -0.27, 0.21],
      [2.09, -0.51, 0.03],
    ],
    0.057,
  );
  woodfall(
    [
      [3.12, 0.46, 0.87],
      [2.94, 0.49, 0.63],
      [2.66, 0.37, 0.18],
    ],
    0.031,
  );
  woodfall(
    [
      [-2.42, 0.18, -0.12],
      [-2.69, 0.35, 0.41],
      [-3.22, 0.57, 0.73],
      [-3.49, 0.89, 0.51],
      [-3.87, 1.13, 0.11],
    ],
    0.039,
  );
  woodfall(
    [
      [-3.22, 0.57, 0.88],
      [-3.54, 0.46, 0.64],
      [-3.65, 0.19, 0.24],
    ],
    0.029,
  );
  woodfall(
    [
      [1.17, -4.31, -0.23],
      [1.44, -4.17, 0.46],
      [2.13, -4.28, 0.5],
      [2.57, -4.12, 0.78],
      [3.02, -3.92, 0.95],
      [3.42, -3.98, 0.28],
    ],
    0.096,
  );
  woodfall(
    [
      [2.13, -4.28, 0.74],
      [2.45, -4.62, 0.62],
      [2.49, -4.88, 0.22],
    ],
    0.053,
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
    outcrops = [],
    fernbeds = [],
    sedges = [];
  const rand = seeded(0xccc7);
  const stone = (x, z, r) => {
    if (abs(x) < 5.58 + r && z > -1.57 - r && z < 1.67 + r) return;
    contacts?.stamp(x, z, 1.52 * r, 1.43 * r, 0.94);
    (r > 0.43 ? outcrops : stones).push([
      x,
      terrainHeight(x, z) - 0.019 - r * 0.135,
      z,
      r,
      r * (0.56 + 0.36 * rand()),
      r * (0.7 + 0.46 * rand()),
      rand() * PI,
      rand() * 0.23,
      rand() * 0.41,
      rand() < 0.5 ? 0xe7ddc1 : 0xccd8cd,
    ]);
  };
  for (let i = 0; i < 112 + budget.detail * 42; i++) {
    const x = (rand() - 0.5) * 21,
      z = brook(x) + (rand() < 0.5 ? -1 : 1) * bank(x) * (0.52 + 0.73 * rand());
    stone(x, z, 0.044 + rand() ** 3 * 0.37);
  }
  for (let i = 0; i < 47 + budget.detail * 12; i++) {
    const x = (rand() - 0.5) * 28,
      z = -11 + rand() * 14;
    if (hypot(x, z) < 3.6) continue;
    stone(x, z, 0.19 + rand() ** 2 * min(1.49, hypot(x, z) * 0.11));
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
    [-3.63, 3.29, 1.04],
    [3.78, 3.37, 1.08],
    [-2.71, 3.15, 0.74],
    [2.45, 3.31, 0.82],
    [-4.96, 1.14, 0.82],
    [5.15, 1.25, 0.74],
    [-3.31, 1.57, 0.54],
    [3.18, 1.58, 0.51],
    [-5.18, -0.89, 1.18],
    [5.25, -0.97, 1.04],
    [-1.37, -1.66, 0.93],
    [1.21, -1.81, 0.87],
    [-2.71, -2.24, 1.21],
    [2.74, -2.41, 1.14],
    [-4.68, -2.61, 1.27],
    [4.99, -2.36, 1.51],
    [1.98, -2, 1.32],
    [-1.89, -2.61, 1.21],
  ])
    plant(fernbeds, x, z, r);
  for (let i = 0; i < 46 + budget.plants * 52; i++) {
    const x = (rand() - 0.5) * 18,
      z = -8.3 + rand() * 12.2;
    if (
      hypot(x, z) < 1.68 ||
      abs(z - brook(x)) < bank(x) * 0.89 ||
      (abs(x) < 5.87 && z > -1.97)
    )
      continue;
    const r = 0.55 + rand() * 0.95;
    if (i % 3 === 0) plant(fernbeds, x, z, r * 1.12);
    for (let j = 0; j < 2 + budget.plants; j++) {
      const u = x + rand() * 1.48 - 0.74,
        v = z + rand() * 1.25 - 0.66;
      if (abs(u) > 5.7 || v < -1.7)
        plant(sedges, u, v, r * (0.52 + rand() * 0.62));
    }
  }
  // The reverse slope of the brook is visible from the wheel. Stagger
  // the ferns across its contours rather than in a row on the waterline.
  for (const [x, z, r] of [
    [-8.61, -0.12, 1.29],
    [-9.34, 0.55, 1.53],
    [-10.62, -0.87, 1.78],
  ]) {
    plant(fernbeds, x, z, r);
  }
  // Low clumps flank the footpath. Taller wet sedges are on the
  // opposite bank, far enough from the working faces of the relics.
  const bankGrowth = seeded(0x374e);
  for (const side of [-1, 1]) {
    for (let i = 0; i < 16 + budget.plants * 9; i++) {
      const x = side * (1.25 + bankGrowth() * 4.12);
      const near = i % 3 === 0;
      const z = near
        ? brook(x) + bank(x) * (1.02 + 0.21 * bankGrowth())
        : 1.48 + 0.27 * bankGrowth();
      const size = (0.21 + 0.34 * bankGrowth()) * (near ? 1.76 : 1);
      plant(sedges, x, z, size);
    }
  }
  // New growth behind the ferns and on damp gravel at the water's edge.
  const buds = seeded(0x40ab);
  for (let i = 0; i < 44 + budget.plants * 28; i++) {
    const west = i % 7 === 0;
    const x = west ? -8.6 - buds() * 3.9 : buds() * 15 - 7.5;
    const z = west
      ? 0.36 - buds() * 2.87
      : i % 3
        ? -2.18 - buds() * 7.7
        : brook(x) + bank(x) * 1.07;
    if (hypot(x, z) < 1.64) continue;
    const r =
      (!west && z > 0 ? 0.41 : 0.78 + buds() * 1.39) * (0.73 + buds() * 0.36);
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
  // Dry leaves gather in small drifts at the sill, along the water and
  // in the lee of each footing. Keep the old central path worn through.
  const litter = [],
    fall = seeded(0x8c7a);
  const palette = [
    0x78522c, 0x966437, 0xb87a38, 0x75412a, 0x77642e, 0x976536, 0x663927,
  ];
  const pockets = [
    [3.13, 0.53],
    [1.27, 1.36],
    [0.55, 1.59],
    [4.68, 0.96],
    [2.27, -0.84],
    [2.41, -1.83],
    [3.74, -1.97],
    [1.37, -2.73],
    [2.49, -3.71],
    [0.69, -4.76],
    [3.69, -4.04],
    [1.65, -6.54],
  ];
  for (const side of [-1, 1]) {
    for (const [cx, cz] of pockets) {
      const heading = TAU * fall();
      const drift = (fall() - 0.5) * 0.39;
      for (let i = 0; i < 7 + budget.detail * 3; i++) {
        const angle = TAU * fall();
        const spread = 0.085 + 0.67 * fall() ** 1.4;
        const x = side * (cx + cos(angle) * spread) + drift;
        const z = cz + sin(angle) * spread * 0.71;
        const d = hypot(x, z);
        if (
          d < 1.41 ||
          (d < 2.09 && z < 1.14) ||
          z > brook(x) - bank(x) * 1.13 ||
          sockets.some(([u, v]) => hypot(abs(x) - u, z - v) < 0.55)
        )
          continue;
        const ground = terrainHeight(x, z);
        const yaw = heading + (fall() - 0.5) * 4.6;
        if (i % 5 === 2) {
          // Embed flatter fragments between lifts of fallen leaves.
          const r = 0.038 + 0.098 * fall() ** 2;
          stones.push([
            x,
            ground - r * 0.079,
            z,
            r,
            r * (0.45 + fall() * 0.36),
            r * (0.68 + fall() * 0.57),
            yaw,
            fall() * 0.14,
            fall() * 0.19,
            fall() < 0.52 ? 0xc6bba7 : 0x998e7a,
          ]);
          contacts?.stamp(x, z, r * 1.62, r * 1.43, 0.86);
          continue;
        }
        const length = 0.105 + fall() ** 1.45 * 0.157;
        const depth = length * (0.77 + fall() * 0.47);
        const half = length * 0.5;
        const dx = cos(yaw) * half,
          dz = -sin(yaw) * half;
        const rise =
          (terrainHeight(x + dx, z + dz) - terrainHeight(x - dx, z - dz)) /
          length;
        const cross =
          (terrainHeight(x - dz, z + dx) - terrainHeight(x + dz, z - dx)) /
          length;
        litter.push([
          x,
          ground + 0.004,
          z,
          length,
          length * (0.78 + 0.72 * fall()),
          depth,
          yaw,
          -Math.atan(cross),
          Math.atan(rise),
          palette[Math.floor(fall() * palette.length)],
        ]);
        contacts?.stamp(x, z, half, half, 0.51);
      }
    }
  }
  // Give each shoot a slight variation in spread, inclination and
  // length at mount. The coordinate phase is independent of draw order.
  for (const spray of sprays) {
    const phase = spray[0] * 2.61 + spray[1] * 1.13 + spray[2] * 3.71;
    const tilt = sin(phase);
    const reach = cos(phase * 1.79);
    spray[3] *= 0.96 + 0.16 * tilt;
    spray[4] *= 1.01 + 0.12 * reach;
    spray[5] *= 0.97 - 0.14 * tilt;
    spray[7] += reach * 0.12;
  }
  const sprayGeo = shoot(budget.plants, buds);
  instances(scene, boulder(0, rand), rockMaterial, stones, budget.shadows);
  instances(
    scene,
    boulder(budget.detail > 1 ? 2 : 1, rand),
    rockMaterial,
    outcrops,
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
  instances(scene, fallenLeaf(), plantMaterial, litter).name = "Leaf litter";
}

/** @param {T.Scene} scene @param {import("./types").Budget} budget */
export function createWoodland(scene, budget, scans, shade) {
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
      "west",
      "haze",
      "socketShade",
      "heartGlow",
    ].map((k) => [k, { value: 0 }]),
  );
  uniforms.groveSun = { value: new T.Vector3(0, 1, 0) };
  const first = scene.children.length;
  const grain = grainMap(budget.textures, seeded(0x7020));
  if (budget.software) grain.anisotropy = 1;
  const contacts = budget.occlusion ? contactMap(budget.textures) : null;
  if (contacts) {
    for (const side of [-1, 1]) {
      for (const [x, z] of sockets)
        contacts.stamp(x * side, z, 0.81, 0.73, 0.98, 1);
      contacts.stamp(4.43 * side, -4.66 + side * 0.35, 1.52, 1.43, 0.95);
    }
    contacts.stamp(0, 0, 1.47, 1.31, 0.64);
  }
  const material = (kind, atlas) =>
    surface(uniforms, grain, kind, budget, atlas, scans?.[kind]);
  const rock = material("stone");
  const ground = new Batch(),
    stone = new Batch(),
    bark = new Batch(),
    sprays = [];
  const terrainHeight = floor(ground, budget);
  ruins(stone, bark, sprays, budget, terrainHeight, contacts);
  trees(bark, stone, sprays, budget, terrainHeight, contacts);
  const soil = material("floor", contacts);
  shade?.receive(soil);
  for (const [batch, mat] of [
    [ground, soil],
    [stone, rock],
    [bark, material("bark")],
  ]) {
    const mesh = new T.Mesh(batch.geometry(), mat);
    mesh.castShadow = budget.shadows && batch !== ground;
    mesh.receiveShadow = true;
    scene.add(mesh);
  }
  const firstPlant = scene.children.length;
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
  // Exclude the animated mist, particles and sky. A shadow caster can
  // affect the view outside the camera so keep shadow passes intact.
  const view =
    budget.software && !budget.shadows
      ? sightline(scene.children.slice(firstPlant))
      : null;
  if (scans) canopy(scene, uniforms, scans.sky);
  river(scene, uniforms, grain, budget, scans?.sky, terrainHeight);
  shafts(scene, uniforms, budget, seeded(0x16b), grain);
  const pool = falling(scene, uniforms, budget, seeded(0x88e));
  if (budget.software) {
    // Submit solid instruments and furniture before shading the grove
    // behind them. Depth still decides every overlap. Leave the far sky
    // (order 3), blended light, mist and particles in their own passes.
    for (let i = first; i < scene.children.length; i++) {
      const node = scene.children[i];
      if (
        node.isMesh &&
        node.renderOrder === 0 &&
        !node.material.transparent &&
        node.material.depthWrite
      )
        // Let opaque water and bark reject submerged or buried soil
        // fragments before paying for the floor's scan and weathering.
        node.renderOrder = node.isInstancedMesh ? 1 : node.material === soil ? 2.5 : 2;
    }
  }
  let active = 0,
    contact;
  return {
    view,
    // The forest owns this texture. Lend its exact sun vector, weather
    // and opening to the metalwork and stones without copying a map.
    canopy: {
      leafCover: { value: grain },
      groveSun: uniforms.groveSun,
      skyDay: uniforms.day,
      skyRain: uniforms.rain,
    },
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
      heart = false,
      selected = "",
      dt = 0,
      motion = false,
    }) {
      const target = page === 0 && !heart && !selected ? 1 : 0;
      contact =
        !motion || contact == null
          ? target
          : contact + (target - contact) * (1 - Math.exp(-dt * 8));
      uniforms.socketShade.value = contact;
      uniforms.heartGlow.value = selected
        ? 0
        : page === 0
          ? 1
          : page === 1
            ? 0.45
            : 0;
      uniforms.groveTime.value = time;
      uniforms.day.value = weather.sun;
      uniforms.rain.value = weather.rain;
      uniforms.snow.value = weather.snow;
      uniforms.autumn.value = weather.autumn;
      uniforms.breeze.value = (data.wind ?? 0) * intensity;
      uniforms.life.value = (data.activity ?? 0) * intensity;
      uniforms.warmth.value = weather.warmth;
      uniforms.west.value = weather.west ?? 0;
      woodlandSun(uniforms.groveSun.value, weather.sun, uniforms.west.value);
      uniforms.haze.value = weather.fog;
      active =
        pool.motes +
        (weather.autumn > 0.001 ? pool.leaves : 0) +
        (max(weather.snow, weather.rain) > 0.001 ? pool.drops : 0);
    },
    dispose() {
      // The renderer owns all scene-attached geometry, instances and maps.
      view?.dispose();
      active = 0;
    },
  };
}
