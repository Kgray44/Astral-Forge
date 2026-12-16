import * as T from "three";
import {
  add,
  carving,
  cos,
  prism,
  random,
  sin,
  TAU,
  vec,
} from "./relics-mesh.js";

// Rock, casting, crystal, reading radius and relief. One foundry supplied the
// inlays, but each instrument is built around a different physical mechanism.
export const foundry = {
  cpu: [0x635349, 0xdc8646, 0xffbb71, 0.742, 0.698],
  gpu: [0x2d4542, 0x83a681, 0x38f4b6, 0.769, 0.648],
  igpu: [0x445568, 0xc5bccf, 0x9adaff, 0.728, 0.634],
  memory: [0x54405c, 0xbe93c2, 0xb778ff, 0.752, 0.591],
  storage: [0x45505a, 0xbca866, 0x87e2fa, 0.827, 0.607],
  network: [0x2e5048, 0x7bb6a9, 0x81ffe2, 0.805, 0.577],
  npu: [0x483758, 0x9c76ac, 0xeb9eff, 0.749, 0.65],
  thermal: [0x4a3129, 0xa87441, 0xff6423, 0.747, 0.59],
  battery: [0x594629, 0xd4a94c, 0xffbb29, 0.72, 0.645],
  cooling: [0x3c564f, 0x81986f, 0xd1ff72, 0.74, 0.642],
  power: [0x493622, 0xcf8a32, 0xffb952, 0.741, 0.65],
  other: [0x524b41, 0xba9a61, 0xffdb82, 0.77, 0.62],
};
const gold = new T.Color(0xd4ad74),
  bronze = new T.Color(0x905936),
  oxide = new T.Color(0x436a58),
  charcoal = new T.Color(0x393a32);
const polar = (a, r, z) => vec(cos(a) * r, sin(a) * r, z);
const upright = (a, r, y) => vec(cos(a) * r, y, -sin(a) * r);

function band(batch, r, thickness, depth, color, map, n, from = 0, arc = TAU) {
  const h = thickness * 0.5;
  batch.lathe(
    [
      [r - h, depth - h, 0],
      [r - h, depth + h * 0.48, bronze],
      [r - 0.38 * h, depth + h, color],
      [r + h, depth + 0.45 * h, color],
      [r + h, depth - h, oxide],
      [r - h, depth - h, bronze],
    ],
    n,
    map,
    from,
    arc,
    arc < TAU,
  );
}

function branch(mesh, a, elbow, b, r, tint) {
  mesh.stem(a, elbow, r, r * 0.8, tint);
  mesh.stem(elbow, b, r * 0.8, r * 0.24, tint);
}

// Line up the journals cast into the slate with the local axis of the drum.
export const capstan = { x: 1.021, z: -0.115 };

export function instrument(family, slot, detail) {
  const [stone, tint, gem, w, h] = foundry[family];
  const base = new T.Color(stone),
    lip = new T.Color(tint),
    light = new T.Color(gem);
  const dial = carving({ indexed: true }),
    cast = carving({ indexed: true }),
    ore = carving({ textured: false }),
    rotor = carving({ indexed: true });
  const n = 32 + detail * 8,
    next = random(97 + slot * 269);
  // A convex, chased insert at the center. The cut runs across curved geometry
  // in object space. No billboard rotation, overlay or separate label plane.
  const map = (a, r, z) => {
    const jagged = family === "gpu" || family === "thermal";
    const chip = jagged ? 0.08 : 0.008;
    const u = cos(a),
      v = sin(a);
    let wide = 1,
      tall = 1;
    // Shape the seat to the casing. Leave a clear center under long rates.
    if (family === "battery" || family === "power") {
      wide = 1 + 0.12 * v - 0.14 * Math.max(0, -v);
      tall = 1 - 0.22 * u * u;
    } else if (family === "memory") {
      wide = 1 - 0.22 * v;
      tall = 1 + 0.16 * u * u;
    } else if (family === "storage") {
      wide = 1 + 0.12 * v * v;
      tall = 1 - 0.18 * u * u;
    } else if (family === "network") {
      tall = 1 - 0.34 * u * u;
    } else if (family === "thermal") {
      wide = 1 - 0.23 * v;
    } else if (family === "igpu") {
      tall = 1 - 0.23 * u;
    }
    const radius =
      r * (1 + chip * cos(6 * a + 0.85) + 0.009 * sin(19 * a + slot));
    return vec(w * radius * u * wide, h * radius * v * tall, z);
  };
  dial.lathe(
    [
      [0, 0.258, 0],
      [0.46, 0.244, base],
      [0.797, 0.215, base],
      [0.94, 0.177, base],
      [1, 0.15, base.clone().multiplyScalar(0.7)],
      [1.04, 0.181, base.clone().multiplyScalar(1.85)],
      [1.09, 0.02, base],
      [0.96, -0.16, base.clone().multiplyScalar(0.52)],
      [0, -0.17, base],
    ],
    n,
    map,
  );
  band(cast, 0.987, 0.048, 0.184, lip, map, n);
  for (const k of [-1, 1]) {
    // Four tapered claws fold over the bezel from behind the shoulder.
    // Stop short of the inner writing surface, even on the narrow fork.
    for (const a of [k * 0.43, Math.PI + k * 0.43]) {
      cast.stem(
        map(a, 1.091, 0.016),
        map(a, 0.958, 0.21),
        0.052,
        0.018,
        gold,
        5,
      );
    }
  }

  // CPU: a meridian cage, shaft and engraved copper azimuth wheel.
  if (family === "cpu") {
    band(cast, 0.944, 0.057, -0.061, oxide, polar, n);
    band(rotor, 0.845, 0.051, 0.012, lip, polar, n);
    band(
      cast,
      1,
      0.048,
      0,
      gold,
      (a, r, z) => vec(r * cos(a), r * 0.42 * sin(a), z - 0.33 - 0.19 * sin(a)),
      n / 2,
    );
    // The transverse hoop is stepped back from the moving gear. A bearing
    // at each end of the shaft seats it in the fixed outer frame.
    for (const side of [-1, 1]) {
      cast.stem(
        vec(side * 0.992, 0, -0.349),
        vec(side * 0.992, 0, -0.075),
        0.046,
        0.073,
        oxide,
        7,
        0.018,
      );
      cast.stem(
        vec(side * 0.944, 0, -0.085),
        vec(side * 0.944, 0, 0.019),
        0.088,
        0.072,
        bronze,
        7,
        0.014,
      );
    }
    for (let i = 0; i < 36; i++) {
      const a = (TAU * i) / 36;
      const major = i % 3 === 0;
      rotor.stem(
        polar(a, 0.833, 0.024),
        polar(a, major ? 0.912 : 0.878, 0.044),
        major ? 0.022 : 0.014,
        0.01,
        major ? gold : lip,
        4,
      );
      if (i % 6 === 0)
        ore.stem(
          polar(a, 0.941, -0.061),
          polar(a, 0.944, 0.049),
          0.046,
          0.039,
          light,
          4,
          0.043,
        );
    }
    for (const k of [-1, 1])
      cast.stem(
        vec(0.75 * k, 0, -0.12),
        vec(1.019 * k, 0, -0.12),
        0.088,
        0.048,
        bronze,
        5,
        0.018,
      );
    prism(ore, 0, 0.834, -0.029, 0.071, 0.207, 0.014, gem, 1, 0.096);
  } else if (family === "gpu" || family === "memory") {
    // Emerald seam through split obsidian, or a crown of amethyst prisms.
    const isGPU = family === "gpu";
    const count = isGPU ? 11 : 9;
    for (let i = 0; i < count; i++) {
      const u = (2 * i) / (count - 1) - 1,
        x = 0.767 * u;
      const height =
        (isGPU ? 0.558 + 0.324 * sin(i * 3.91) : 0.605 + 0.184 * cos(3 * u)) *
        (1 - 0.4 * Math.abs(u));
      const y = (isGPU ? 0.23 : 0.17) - 0.435 * u * u;
      const lean = 0.244 * u + (isGPU ? 0.099 : 0);
      prism(
        ore,
        x,
        y,
        -0.137 + 0.057 * cos(i * 2.33),
        0.091 + next() * 0.071,
        height + 0.126,
        lean,
        gem,
        i,
        0.108,
      );
      if (isGPU) {
        prism(
          cast,
          x,
          -0.59,
          -0.117,
          0.18,
          0.76 + 0.21 * next(),
          0.15 * u,
          0x243632,
          i,
          0.223,
        );
        branch(
          ore,
          vec(x, -0.53, 0.02),
          vec(u * 0.894, -0.223, 0.123),
          vec(u * 0.979, 0.033, 0.056),
          0.015,
          light,
        );
      }
    }
    for (const k of [-1, 1]) {
      branch(
        cast,
        vec(0, -0.719, 0.015),
        vec(k * 0.764, -0.409, 0.157),
        vec(k * 0.996, 0.218, 0.024),
        0.053,
        lip,
      );
      if (!isGPU)
        branch(
          cast,
          vec(k * 0.585, -0.504, -0.11),
          vec(k * 0.94, 0.173, -0.11),
          vec(k * 0.986, 0.521, -0.11),
          0.042,
          gold,
        );
    }
    // The crystals sit in a shallow oxidized channel behind the dial.
    // Spend a few sections of the hidden arc on its two upturned ends.
    for (const s of [-1, 1]) {
      cast.stem(
        vec(0, 0.112, -0.149),
        vec(s * 0.795, -0.175, -0.13),
        0.061,
        0.09,
        oxide,
        5,
      );
      cast.stem(
        vec(s * 0.795, -0.175, -0.13),
        vec(s * 0.878, 0.048, -0.073),
        0.083,
        0.042,
        bronze,
        5,
      );
    }
    band(rotor, 0.802, 0.04, -0.176, gold, polar, n / 2 - 4, 3.67, 2);
  } else if (family === "storage") {
    // Shrink-fit the hoops to the slate. Turning the flattened assembly
    // about the dial would bring the back of a hoop through the lettering.
    const slab = (a, r, y) => vec(cos(a) * r, y, capstan.z - sin(a) * r * 0.233);
    for (let i = 0; i < 5; i++) {
      const y = i * 0.212 - 0.461,
        r = 0.891 + 0.108 * sin(i * 2.29);
      cast.lathe(
        [
          [0, y + 0.087, 0],
          [r, y + 0.087, 0x687a76],
          [r + 0.034, y + 0.031, 0x827a65],
          [r - 0.01, y - 0.082, 0x253137],
          [0, y - 0.082, 0x303631],
        ],
        n / 2,
        slab,
      );
      if (i === 0 || i === 4)
        band(cast, r + 0.024, 0.046, y, gold, slab, n / 2);
      if (i === 1 || i === 3) {
        const bearing = vec(capstan.x, y, capstan.z);
        cast.stem(vec(0.81, y, capstan.z), bearing, 0.061, 0.052, bronze, 6);
        cast.stem(
          bearing.clone().add(vec(0, -0.049, 0)),
          bearing.clone().add(vec(0, 0.049, 0)),
          0.071,
          0.062,
          oxide,
          8,
          0.012,
        );
      }
    }
    // A short rigid windlass turns between the two bearings. Its teeth
    // and worn bright edge stay at a fixed distance from the spindle.
    rotor.lathe(
      [
        [0.031, 0.16, 0],
        [0.031, 0.087, bronze],
        [0.072, 0.073, gold],
        [0.055, 0.033, lip],
        [0.055, -0.11, oxide],
        [0.074, -0.15, bronze],
        [0.03, -0.172, gold],
        [0.03, -0.24, bronze],
      ],
      10,
      upright,
    );
    for (let j = 0; j < 7; j++) {
      const a = (j * TAU) / 7;
      rotor.stem(
        upright(a, 0.055, -0.127),
        upright(a, 0.055, 0.048),
        0.016,
        0.011,
        j % 2 ? gold : lip,
        4,
      );
    }
    for (const k of [-1, 1]) {
      cast.stem(
        vec(k * 0.792, -0.506, -0.021),
        vec(k * 0.91, 0.406, 0.018),
        0.058,
        0.033,
        bronze,
      );
      for (const j of [-1, 1])
        prism(
          ore,
          0.881 * k,
          0.135 * j - 0.148,
          0.036,
          0.069,
          0.183,
          0.027 * k,
          gem,
          j,
          0.075,
        );
    }
  } else if (family === "network") {
    // A tuning fork anchored by the receive/send stones at opposing tips.
    for (const k of [-1, 1]) {
      const pivot = vec(0.933 * k, -0.327, -0.095),
        tip = vec(0.894 * k, 0.596, -0.052);
      branch(cast, vec(0, -0.737, -0.143), pivot, tip, 0.085, lip);
      cast.stem(pivot, tip, 0.05, 0.046, gold, 5);
      cast.stem(vec(0.912 * k, 0.329, -0.06), tip, 0.051, 0.119, oxide, 6);
      prism(ore, tip.x, 0.502, tip.z, 0.113, 0.352, 0.037 * k, gem, k, 0.09);
      branch(
        cast,
        vec(0.56 * k, -0.544, -0.1),
        vec(0.67 * k, -0.7, -0.08),
        vec(1.08 * k, -0.31, -0.01),
        0.035,
        oxide,
      );
      band(
        rotor,
        0.829,
        0.026,
        0.009,
        gold,
        polar,
        n / 2 - 1,
        k === 1 ? 0.86 : 3.93,
        1.43,
      );
    }
  } else if (family === "igpu") {
    // A hammered moon cradles a mineral satellite.
    const crescent = (a, r, z) => vec(cos(a) * r + 0.122, sin(a) * r, z);
    cast.lathe(
      [
        [0.94, -0.15, 0],
        [0.947, 0.035, lip],
        [0.83, 0.064, 0xaccbd7],
        [0.72, 0.029, oxide],
        [0.73, -0.13, bronze],
      ],
      n - 4,
      (a, r, z) =>
        crescent(
          a,
          r + (1 - r) * 0.84 * Math.pow(Math.abs(a - Math.PI) / 2.13, 2),
          z,
        ),
      1.01,
      4.26,
      true,
    );
    band(rotor, 0.795, 0.033, -0.119, gold, polar, n / 2, -1.135, 2.27);
    for (let i = 0; i < 3; i++) {
      cast.stem(
        polar(0.6 - 0.26 * i, 0.633, -0.076),
        vec(0.528 + 0.144 * i, 0.46 - i * 0.133, -0.034),
        0.036,
        0.063,
        oxide,
      );
      prism(
        ore,
        0.537 + 0.144 * i,
        0.4 - i * 0.133,
        -0.008,
        0.093,
        0.277,
        0.023,
        gem,
        i,
        0.109,
      );
    }
  } else if (family === "battery" || family === "power") {
    // Amber lantern with fluted eaves and a pointed drop.
    for (const k of [-1, 1]) {
      cast.stem(
        vec(k * 0.872, -0.491, -0.029),
        vec(k * 0.873, 0.504, -0.029),
        0.05,
        0.039,
        lip,
      );
      const x = k * 0.793;
      // A narrow lantern of amber sits between two flared copper sockets.
      // The side posts remain visible in the open space beyond the glass.
      for (const end of [-1, 1]) {
        cast.stem(
          vec(k * 0.824, end * 0.514, 0),
          vec(x, end * 0.332, 0.044),
          0.069,
          0.104,
          end > 0 ? bronze : oxide,
          6,
        );
      }
      prism(ore, x, -0.42, 0.045, 0.081, 0.874, 0.012 * k, 0xd08231, k, 0.119);
      branch(
        cast,
        vec(k * 0.899, 0.492, 0.03),
        vec(k * 0.452, 0.69, 0.065),
        vec(0, 0.83, 0.03),
        0.061,
        bronze,
      );
      branch(
        cast,
        vec(k * 0.867, -0.481, 0.011),
        vec(k * 0.5, -0.622, 0.04),
        vec(0, -0.778, 0.05),
        0.071,
        lip,
      );
    }
    band(rotor, 0.587, 0.042, 0.597, lip, upright, n / 2 - 3);
    band(cast, 0.6, 0.056, -0.563, gold, upright, n / 2 - 3);
    prism(ore, 0, -0.904, 0.041, 0.117, 0.245, 0.013, gem, 1, 0.155);
    band(
      cast,
      0.105,
      0.038,
      0,
      gold,
      (a, r, z) => vec(cos(a) * r, 0.889 + sin(a) * r, z),
      16,
    );
  } else if (family === "thermal") {
    // Broken basalt vents with a mineral fire behind the collar.
    for (let i = 0; i < 13; i++) {
      const u = i / 6 - 1;
      const x = 0.794 * u;
      prism(
        cast,
        x,
        -0.644,
        -0.155,
        0.188,
        0.526 + 0.541 * next(),
        0.213 * u,
        0x52443b,
        i,
      );
      prism(
        ore,
        x,
        0.136 - 0.328 * u * u,
        -0.16 + 0.049 * cos(i * 2.37),
        0.102,
        0.384 + 0.353 * next(),
        u * 0.149,
        0xbe633a,
        i,
        0.065,
      );
    }
    band(rotor, 0.66, 0.067, -0.609, lip, upright, n / 2);
    for (const s of [-1, 1]) {
      branch(
        cast,
        vec(0, -0.749, 0.012),
        vec(s * 0.714, -0.54, 0.039),
        vec(s * 0.939, -0.11, 0.056),
        0.097,
        bronze,
      );
      branch(
        ore,
        vec(s * 0.26, -0.669, 0.081),
        vec(s * 0.628, -0.531, 0.175),
        vec(s * 0.746, -0.348, 0.169),
        0.023,
        light,
      );
    }
  } else {
    // A pierced neural seal, a wind rose or a neutral laurel.
    const count = family === "npu" ? 6 : 10;
    for (let i = 0; i < count; i++) {
      const a = (TAU * i) / count,
        b = a + TAU / count;
      const tip = polar(a, 0.973, -0.103);
      if (family === "npu") {
        rotor.stem(tip, polar(b, 0.973, -0.103), 0.033, 0.032, lip);
        rotor.stem(
          tip,
          polar(b + TAU / count, 0.973, -0.103),
          0.029,
          0.021,
          oxide,
        );
      } else {
        const c = polar(a + 0.34, 0.939, 0.017);
        rotor.tri(tip, c, polar(a, 0.422, -0.31), i % 2 ? lip : oxide);
        rotor.tri(tip, c, polar(b, 0.741, -0.114), gold);
      }
      ore.stem(
        polar(a, 0.778, -0.012),
        polar(a, 0.933, 0.034),
        0.033,
        0.016,
        light,
      );
    }
    band(cast, 0.811, 0.043, -0.055, gold, polar, n);
  }
  // The upper and lower inscriptions follow the arch of the setting, while
  // the middle of the dial leaves the tabular number on a level baseline.
  const face = dial.geometry();
  const { uv, position } = face.attributes;
  for (let i = 0; i < uv.count; i++) {
    const bend = (position.getX(i) / w) ** 2;
    uv.setY(i, uv.getY(i) + (uv.getY(i) - 0.5) * bend * 0.36);
  }
  // Project bronze grain over the returns as well as the front. The
  // offset stays with each mounting through a camera or rotor turn.
  function hardware(batch) {
    const geometry = batch.geometry();
    const { uv, position } = geometry.attributes;
    for (let i = 0; i < uv.count; i++) {
      const z = position.getZ(i);
      uv.setXY(
        i,
        uv.getX(i) + 0.62 * z + slot * 0.273,
        uv.getY(i) - 0.41 * z - slot * 0.416,
      );
    }
    return geometry;
  }
  return [face, hardware(cast), ore.geometry(), hardware(rotor)];
}

export const sockets = [
  [3.05, -1.12],
  [4.37, -0.48],
  [4.14, 0.3],
  [2.08, 1.05],
];

// The lower cup and upper trunnions share the same bronze socket. The tall
// inner standards lean over the nearer instruments, leaving a clear aisle.
export function stands(parent, grove, materials, detail) {
  const rock = carving({ indexed: true }),
    metal = carving({ indexed: true }),
    next = random(5587);
  const group = new T.Group();
  parent.add(group);
  for (const [pair, [x, y, z]] of grove.entries()) {
    const [base, depth] = sockets[pair];
    const seat = y - 0.761,
      start = Math.min(seat * 0.73, 0.392);
    for (const side of [-1, 1]) {
      const foot = (a, r, v) => {
        const wear = 0.029 * sin(3 * a + y) + 0.017 * cos(5 * a - x);
        const d = r * (1 + wear + 0.031 * sin(2 * a + side));
        return vec(side * base + d * cos(a), v + wear * r, depth - d * sin(a));
      };
      rock.lathe(
        [
          [0, start, 0],
          [0.284, start, 0x69624c],
          [0.355, start * 0.83, 0x857961],
          [0.328, start * 0.56, 0x483d33],
          [0.415, start * 0.42, 0x706854],
          [0.468, 0.093, 0x464934],
          [0.448, -0.13, 0x2e2e22],
        ],
        12,
        foot,
      );
      band(metal, 0.342, 0.047, start * 0.78, bronze, foot, 12);
      const origin = foot(0, 0, start * 0.65),
        top = vec(x * side, seat, z - 0.182);
      const elbow = origin.clone().lerp(top, 0.65);
      elbow.x += side * (pair < 2 ? 0.128 : 0.047);
      branch(rock, origin, elbow, top, 0.233, charcoal);
      for (const d of [-1, 1]) {
        const a = origin.clone().add(vec(d * 0.193, 0, 0.082)),
          b = elbow.clone().add(vec(d * 0.196, 0, 0.077));
        const c = top.clone().add(vec(d * 0.529, 0.259, d * side * 0.128));
        branch(metal, a, b, c, 0.05, d === 1 ? bronze : oxide);
        metal.stem(c, top, 0.042, 0.081, bronze);
        // The trunnions sit behind the face. A peened end on each pin
        // bridges the frame and its bearing without crossing the writing.
        metal.stem(
          c,
          c.clone().add(vec(0, 0.021, 0.246)),
          0.079,
          0.046,
          gold,
          6,
          0.019,
        );
        if (pair < 2) {
          const p = elbow.clone().add(vec(d * 0.182, -0.24, 0.102));
          branch(metal, origin.clone().lerp(top, 0.18), p, top, 0.061, bronze);
        }
      }
      // Hollow out the socket for the suspended drop, with higher
      // shoulders on the sides and a low, open sightline at the front.
      const cup = (a, r, v) =>
        vec(
          top.x + r * cos(a),
          seat + v + r * (0.27 * cos(a) ** 2 + 0.116 * sin(a)),
          top.z - r * sin(a),
        );
      rock.lathe(
        [
          [0.14, -0.156, 0],
          [0.47, 0.009, 0x625a46],
          [0.47, -0.055, 0x837461],
          [0.304, -0.126, 0x464339],
          [0.166, -0.182, 0x39342b],
        ],
        12,
        cup,
      );
      band(metal, 0.459, 0.042, -0.023, bronze, cup, 12);
      // Moss tips follow the outside edge, clear of each inscription.
      for (let j = 0; j < 9 + detail * 4; j++) {
        const a = next() * TAU,
          p = cup(a, 0.45, 0.005);
        const b = p.clone().add(vec(0.106 * cos(a), 0.05, -0.117 * sin(a)));
        const c = b.clone().add(vec(0.038, 0.058 - 0.25 * next(), 0.024));
        rock.tri(
          p,
          b.clone().add(vec(0.034, 0.02, 0.04)),
          c,
          new T.Color(j % 2 ? 0x6d813d : 0x90984d),
        );
        rock.tri(p, b, c, new T.Color(0x495c2a));
      }
    }
  }
  const support = rock.geometry();
  const { color, position, uv } = support.attributes;
  for (let i = 0; i < position.count; i++) {
    const x = position.getX(i),
      y = position.getY(i),
      z = position.getZ(i);
    // Moisture creeps into the buried edge. Carry the stone grain up
    // the shaft and across the horizontal shoulders in the same space.
    const dry = T.MathUtils.smoothstep(
      y + 0.045 * sin(12 * x + 7 * z),
      0,
      0.25,
    );
    const shade = (0.48 + 0.52 * dry) * (0.92 + 0.17 * cos(5 * z - 8 * x));
    color.setXYZ(
      i,
      color.getX(i) * shade,
      color.getY(i) * shade,
      color.getZ(i) * shade,
    );
    uv.setXY(i, 0.78 * x - 0.24 * z, 0.83 * y + 0.64 * z);
  }
  add(group, support, materials.rock, true);
  add(group, metal.geometry(), materials.bronze, true);
  return group;
}
