import * as T from "three";
import {
  add,
  carving,
  cos,
  mineral,
  prism,
  random,
  sin,
  TAU,
  vec,
} from "./relics-mesh.js";

const brass = new T.Color(0xbd8140);
const gold = new T.Color(0xffdd93);
const at = (a, r, z) => vec(cos(a) * r, sin(a) * r, z);

// The seal was split in a radial blow. Each fragment carries an interrupted
// stroke of the same inner thread and a distinct sequence of notch marks.
function brokenSeal(parent, r, width, breaks, materials, detail) {
  const group = new T.Group();
  parent.add(group);
  const stone = carving(),
    bronze = carving(),
    fire = carving();
  const next = random(Math.floor(r * 75));
  const band = [
    [-1, -0.1, 0x272622],
    [-1, 0.035, 0x604b3e],
    [-0.63, 0.113, 0x918579],
    [0.52, 0.112, 0x59544c],
    [0.91, 0.073, 0x817461],
    [1, -0.04, 0x413b31],
    [0.88, -0.12, 0x2f2a27],
    [-1, -0.1, 0x211e1b],
  ];
  function radial(a, t, z) {
    const d = r + t * width + 0.009 * sin(46 * a + t) * t;
    return at(a, d, z);
  }
  for (let k = 1; k < breaks.length; k++) {
    const start = breaks[k - 1],
      arc = breaks[k] - start - (0.04 + 0.15 * next());
    const n = Math.max(2, Math.ceil(arc * (8 + detail * 4)));
    const endOffset = next() * 0.1;
    const map = (a, t, z, j, i) =>
      radial(a + t * (i === 0 || i === n ? endOffset : 0), t, z);
    stone.lathe(band, n, map, start, arc, true);
    bronze.lathe(
      [
        [-0.94, 0.052, 0],
        [-0.78, 0.106, 0xf2b862],
        [-0.7, 0.109, 0xb37537],
      ],
      n,
      map,
      start,
      arc,
    );
    bronze.lathe(
      [
        [0.46, 0.114, 0],
        [0.62, 0.11, 0xaf7736],
      ],
      n,
      map,
      start,
      arc,
    );
    fire.lathe(
      [
        [-1.015, 0.022, 0],
        [-0.976, 0.058, 0xfec36b],
      ],
      n,
      map,
      start,
      arc,
    );
    for (let a = start + 0.085; a < start + arc - 0.06; a += 0.125) {
      const spine = radial(a, 0, 0.125);
      const pin = (x, y) => radial(a + x, y, 0.125);
      bronze.stem(pin(0, -0.45), pin(0, 0.32), 0.011, 0.006, gold, 4);
      fire.stem(pin(0, -0.22), pin(0.031, 0.04), 0.009, 0.006, gold, 4);
      if (next() > 0.4)
        fire.stem(spine, pin(-0.033, 0.24), 0.009, 0.004, gold, 4);
    }
  }
  add(group, stone.geometry(), materials.rock, true);
  add(group, bronze.geometry(), materials.bronze);
  add(group, fire.geometry(), materials.fire);
  return group;
}

function altar(parent, materials, detail) {
  const stone = carving(),
    bronze = carving(),
    moss = carving(),
    seam = carving();
  const next = random(6193);
  const turned = (a, r, z) => {
    const chip =
      0.038 * sin(8 * a) +
      0.027 * sin(13 * a + z * 4) +
      0.019 * cos(37 * a + z);
    const displaced = z + 0.012 * sin(17 * a + z) + 0.012 * cos(29 * a + z * 3);
    return at(a, r + chip, displaced);
  };
  const profile = [
    [0.01, 1.14, 0],
    [0.44, 1.14, 0x5f4a3c],
    [0.47, 1.185, 0xab8652],
    [0.88, 1.17, 0x65594c],
    [0.94, 1.08, 0x8f826b],
    [0.91, 0.97, 0x32312b],
    [0.76, 0.96, 0x211f19],
    [0.83, 0.86, 0x776955],
    [0.68, 0.78, 0x65594a],
    [0.61, 0.74, 0x211e19],
    [0.6, 0.7, 0x716654],
    [0.59, 0.39, 0x625c50],
    [0.82, 0.34, 0x454138],
    [1.07, 0.29, 0x75644f],
    [1.12, 0.286, 0x947f61],
    [1.16, 0.259, 0x403624],
    [1.2, 0.18, 0x5c5140],
    [1.17, 0.07, 0x312d28],
    [1.32, 0.086, 0x82725a],
    [1.36, 0.083, 0x41372b],
    [1.48, 0.06, 0x605948],
    [1.54, -0.26, 0x524d41],
  ];
  const n = 48 + detail * 16;
  stone.lathe(profile, n, turned);
  bronze.lathe(
    [
      [0.926, 1.072, 0],
      [0.956, 1.057, 0xe1b368],
      [0.937, 1.023, 0xb16e33],
    ],
    n,
    turned,
  );
  seam.lathe(
    [
      [0.45, 1.2, 0],
      [0.55, 1.19, 0xffd779],
    ],
    n,
    turned,
  );
  for (let i = 0; i < 20; i++) {
    const a = (TAU * i) / 20;
    const lip = turned(a, 0.74, 0.82);
    bronze.stem(
      turned(a - 0.047, 1.06, 0.299),
      turned(a, 1.16, 0.27),
      0.017,
      0.009,
      brass,
    );
    bronze.stem(
      turned(a + 0.047, 1.06, 0.299),
      turned(a, 1.16, 0.27),
      0.017,
      0.009,
      brass,
    );
    const base = turned(a, 0.72, 0.36);
    bronze.stem(lip, base, 0.038, 0.014, brass);
    bronze.stem(lip, turned(a + 0.13, 0.74, 0.62), 0.027, 0.008, brass);
    bronze.stem(lip, turned(a - 0.13, 0.74, 0.62), 0.027, 0.008, brass);
    seam.stem(
      turned(a, 0.755, 0.75),
      turned(a, 0.75, 0.58),
      0.009,
      0.006,
      gold,
    );
    seam.stem(
      turned(a, 0.565, 1.174),
      turned(a, 0.58, 1.26 + 0.06 * next()),
      0.019,
      0.006,
      gold,
    );
  }
  for (const [shapes, mat] of [
    [stone, materials.rock],
    [bronze, materials.bronze],
    [seam, materials.fire],
  ]) {
    add(parent, shapes.geometry(), mat, true).rotation.x = -Math.PI / 2;
  }
  // Raking roots split the stairs. Ferns and lichen follow the wet side.
  const darkRoot = new T.Color(0x523524);
  for (let i = 0; i < 16; i++) {
    const a = next() * TAU;
    let p;
    for (let j = 0; j <= 13; j++) {
      const t = j / 13,
        b = a + 0.34 * t + 0.09 * sin(j * 1.4);
      const r = 0.63 + 0.12 * sin(j * 0.6) + t * t * 1.64;
      const q = vec(
        r * cos(b),
        Math.max(-0.08, 0.79 - t * 1.24) + 0.09 * sin(j),
        r * sin(b),
      );
      if (p) moss.stem(p, q, 0.115 * (1.04 - t), 0.106 * (1 - t), darkRoot, 6);
      p = q;
    }
  }
  for (let i = 0; i < 120 + detail * 42; i++) {
    const a = next() * TAU,
      upper = cos(3 * a) > 0.2;
    const r = upper ? 0.86 + next() * 0.075 : 1.17 + next() * 0.55;
    const p = vec(r * cos(a), upper ? 1.15 : 0.04, r * sin(a));
    const q = p
      .clone()
      .add(
        vec(
          0.07 * cos(a),
          upper ? -0.36 * next() : 0.27 * next(),
          0.07 * sin(a),
        ),
      );
    const leaf = new T.Color(upper ? 0x728043 : 0x80a049).multiplyScalar(
      0.3 + next(),
    );
    const bend = p
      .clone()
      .lerp(q, 0.52)
      .add(vec(0.046 * cos(a), 0.054, 0.046 * sin(a)));
    const e = vec(0.044 * sin(a), 0.01, -0.044 * cos(a));
    moss.tri(p, bend.clone().add(e), q, leaf);
    moss.tri(p, bend.clone().sub(e), q, leaf.multiplyScalar(0.58));
  }
  add(parent, moss.geometry(), materials.rock);
}

function goldAir(parent) {
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = 96;
  const ctx = canvas.getContext("2d");
  const g = ctx.createRadialGradient(48, 48, 0, 48, 48, 48);
  g.addColorStop(0, "#fff9ba");
  g.addColorStop(0.24, "#ff922d83");
  g.addColorStop(0.53, "#ee7e2c2c");
  g.addColorStop(1, "#ed892500");
  ctx.fillStyle = g;
  ctx.fillRect(0, 0, 96, 96);
  const texture = new T.CanvasTexture(canvas);
  texture.colorSpace = T.SRGBColorSpace;
  const halo = new T.Sprite(
    new T.SpriteMaterial({
      map: texture,
      transparent: true,
      depthWrite: false,
      blending: T.AdditiveBlending,
    }),
  );
  halo.scale.set(3.75, 4.4, 1);
  halo.position.set(0, 2.72, -0.17);
  parent.add(halo);
  return halo;
}

export function createHeart(root, budget, materials) {
  altar(root, materials, budget.detail);
  const outer = brokenSeal(
    root,
    1.47,
    0.142,
    [0, 0.82, 1.2, 2.62, 3.12, 4.4, 5.72, TAU],
    materials,
    budget.detail,
  );
  const inner = brokenSeal(
    root,
    1.09,
    0.106,
    [0, 0.93, 2.35, 3.1, 4.13, 5.93, TAU],
    materials,
    budget.detail,
  );
  outer.rotation.set(0.31, -0.46, 0.22);
  inner.rotation.set(-0.22, 0.61, -0.11);
  const crown = carving(),
    flame = carving();
  const quartz = mineral(true);
  // Two amber splinters part around a molten white seed. Narrow gilt branches
  // form the leaf's veins, leaving the central fissure open to the light.
  for (const side of [-1, 1]) {
    prism(
      flame,
      side * 0.125,
      -0.69,
      0,
      0.26,
      side > 0 ? 1.61 : 1.37,
      side * 0.125,
      0xe0610b,
      side,
      0.51,
    );
    prism(
      flame,
      side * 0.27,
      -0.35,
      -0.18,
      0.15,
      0.95,
      side * 0.25,
      0xc14d09,
      side * 2,
      0.19,
    );
    prism(
      flame,
      side * 0.265,
      -0.32,
      0.145,
      0.086,
      0.65,
      side * 0.13,
      0xee8c16,
      side,
      0.21,
    );
    let previous = vec(0, -0.98, 0.063);
    for (let i = 1; i <= 19; i++) {
      const t = i / 19;
      const p = vec(
        side * 0.52 * sin(t * Math.PI),
        -0.98 + 1.97 * t,
        0.1 + 0.08 * sin(Math.PI * t),
      );
      crown.stem(previous, p, 0.047 * (1.1 - t), 0.043 * (1.1 - t), brass, 6);
      if (i === 4 || i === 7 || i === 11)
        crown.stem(p, vec(side * 0.18, p.y + 0.29, 0.24), 0.017, 0.007, gold);
      previous = p;
    }
  }
  prism(flame, 0, -0.69, 0.22, 0.077, 1.27, 0.047, 0xffae36, 0, 0.28);
  const shard = add(root, flame.geometry(), quartz, true);
  const goldLeaf = add(root, crown.geometry(), materials.bronze);
  const fragments = carving();
  const next = random(123);
  for (let i = 0; i < 12 + 3 * budget.detail; i++) {
    const a = next() * TAU,
      r = 1.65 + next() * 0.27;
    prism(
      fragments,
      cos(a) * r,
      sin(a) * r * 0.78,
      next() * 0.64 - 0.32,
      0.027 + 0.065 * next(),
      0.07 + 0.08 * next(),
      0.06,
      0x766657,
      a,
    );
  }
  const chips = add(root, fragments.geometry(), materials.rock);
  const halo = goldAir(root);
  const light = new T.PointLight(0xffaa4e, 4, 5, 2);
  light.position.set(0, 2.21, 0.54);
  root.add(light);
  let phase = 0;
  return (frame) => {
    const { time: t, data, motion, dt, intensity, weather } = frame;
    if (motion)
      phase = (phase + dt * (1.15 + 2.1 * (data.cpu ?? 0) * intensity)) % TAU;
    const pulse = motion ? 0.92 + 0.08 * sin(phase) : 1;
    const power = (data.activity ?? 0) * intensity * pulse;
    const warning = data.warnings.length > 0;
    light.color.set(warning ? 0xff5129 : 0xffa33f);
    light.intensity = (weather.sun * 2 + 2.1 + power * 5) * pulse;
    halo.material.opacity = 0.36 + 0.26 * power;
    quartz.uniforms.time.value = t;
    quartz.uniforms.energy.value = 0.33 + power;
    quartz.uniforms.heat.value = warning ? 1 : 0;
    materials.fire.emissive.set(warning ? 0xff4910 : 0xff8e2c);
    materials.fire.emissiveIntensity = 0.44 + 0.57 * power;
    shard.position.y = goldLeaf.position.y = 2.73 + 0.053 * sin(t * 0.68);
    shard.rotation.y = goldLeaf.rotation.y = 0.23 * sin(t * 0.344);
    outer.position.y = inner.position.y = chips.position.y = 2.73;
    outer.rotation.z = 0.22 + t * 0.093;
    inner.rotation.z = -0.11 - t * 0.135;
    chips.rotation.z = 0.16 * t;
    chips.rotation.y = 0.28 * sin(t * 0.41);
  };
}
