import * as T from "three";
import {
  add,
  carving,
  cos,
  finish,
  mineral,
  prism,
  random,
  sin,
  TAU,
  vec,
} from "./relics-mesh.js";

// Rock, binding, inclusion, roundness, crown, edge frequency, number of shards.
const stones = {
  cpu: [0x373533, 0xde8446, 0xffac60, 0.65, 0.072, 8, 3],
  gpu: [0x152727, 0x5b9986, 0x44eead, 0.57, 0.044, 5, 5],
  igpu: [0x384558, 0xc0ccd1, 0x98d8fe, 0.79, 0.048, 6, 2],
  memory: [0x352b41, 0xb59dca, 0xcc8aff, 0.88, 0.01, 7, 7],
  storage: [0x24323d, 0xc5a367, 0x7fe3ff, 0.47, 0.022, 3, 2],
  network: [0x203636, 0x6baba1, 0x83f7df, 0.78, 0.035, 10, 1],
  npu: [0x30273c, 0xb87ec8, 0xf0aaff, 0.78, 0.041, 4, 4],
  thermal: [0x341e1b, 0x9e6332, 0xff5a29, 0.61, 0.079, 7, 5],
  battery: [0x392d1f, 0xac7b31, 0xffc142, 0.74, 0.047, 6, 3],
  cooling: [0x203635, 0x769b66, 0xd8f58f, 0.8, 0.054, 9, 2],
  power: [0x3b2720, 0xd28948, 0xffb12c, 0.76, 0.058, 8, 3],
  other: [0x26292c, 0xb99357, 0xffdb84, 0.72, 0.044, 5, 3],
};
const metal = new T.Color(0xe0b969);
function stoneShape(family, slot, detail) {
  const [shade, binding, accent, p, h, lobes, count] = stones[family];
  const next = random(81 + slot * 82 + lobes * 41);
  const rock = carving(),
    trim = carving(),
    jewel = carving();
  const base = new T.Color(shade)
    .multiplyScalar(2.55)
    .add(new T.Color(0x35302b));
  const lip = new T.Color(binding);
  const width = 1.1;
  const height = 0.625;
  function map(a, r, z) {
    const u = cos(a),
      v = sin(a);
    const ridge =
      h * cos(lobes * a) +
      0.028 * sin(13 * a + slot) +
      0.016 * cos(31 * a + slot * 3);
    r *= 1 + ridge;
    return vec(
      Math.sign(u) * width * r * Math.abs(u) ** p,
      Math.sign(v) * height * r * Math.abs(v) ** p,
      z +
        (r > 0.88
          ? 0.018 * sin(19 * a + slot) + 0.009 * cos(41 * a - slot)
          : 0),
    );
  }
  const n = 40 + detail * 12;
  rock.lathe(
    [
      [0, 0.2, 0],
      [0.817, 0.2, base],
      [0.84, 0.216, base.clone().multiplyScalar(0.4)],
      [0.89, 0.243, base.clone().multiplyScalar(1.6)],
      [0.94, 0.203, base.clone().multiplyScalar(2.45)],
      [1, 0.101, base.clone().multiplyScalar(1.2)],
      [0.98, 0.04, base],
      [1, -0.036, base.clone().multiplyScalar(3.1)],
      [0.9, -0.155, base],
      [0, -0.155, base],
    ],
    n,
    map,
  );
  // Split copper lips. The crack follows the cut instead of riding on a decal.
  for (const sign of [0, Math.PI]) {
    trim.lathe(
      [
        [0.822, 0.213, 0],
        [0.842, 0.257, lip],
        [0.868, 0.263, metal],
        [0.886, 0.225, lip],
      ],
      n / 2,
      map,
      sign + 0.14,
      Math.PI - 0.29,
    );
    if (family === "storage") {
      trim.lathe(
        [
          [0.99, 0.036, 0],
          [1.024, 0.019, lip],
          [1.01, 0.004, 0x505662],
        ],
        n / 2,
        map,
        sign,
        Math.PI,
      );
    }
  }
  for (let i = 0; i < lobes; i++) {
    const a = (TAU * (i + 0.22 * next())) / lobes;
    const start = map(a, 1.015, 0.075);
    const kink = map(a + 0.037, 0.941, 0.25);
    const end = map(a - 0.058, 0.8, 0.229);
    trim.stem(start, kink, 0.027, 0.019, lip);
    trim.stem(kink, end, 0.019, 0.004, lip);
    if (["thermal", "gpu"].includes(family)) {
      jewel.stem(kink, end, 0.012, 0.009, new T.Color(accent));
      jewel.stem(
        kink,
        map(a + 0.084, 0.806, 0.211),
        0.016,
        0.004,
        new T.Color(accent),
      );
    }
  }
  for (let k = 0; k < count; k++) {
    const x = (k - (count - 1) * 0.5) * 0.125;
    const r = 0.102 - Math.abs(x) * 0.107;
    prism(jewel, x, 0.54, 0.06, r, (2.55 + next()) * r, x * 0.32, accent, k);
  }
  for (const side of [-1, 1]) {
    const p = vec(0.937 * side, 0, 0.2);
    trim.stem(p, vec(0.86 * side, -0.21, 0.214), 0.046, 0.008, metal);
    trim.stem(p, vec(0.86 * side, 0.21, 0.214), 0.046, 0.008, metal);
    prism(
      jewel,
      0.94 * side,
      -0.107,
      0.231,
      0.049,
      0.214,
      0.018 * side,
      accent,
    );
  }
  // A small stand of physical moss on the lip. Keep the center clear.
  for (let i = 0; i < 12 + detail * 5; i++) {
    const a = 0.44 + next() * 0.72 + (slot % 2 ? 0.01 : 1.45);
    const root = map(a, 0.942, 0.203);
    const end = root
      .clone()
      .add(vec(next() * 0.07 - 0.045, 0.04 + next() * 0.07, next() * 0.08));
    const bend = root
      .clone()
      .lerp(end, 0.57)
      .add(vec(0.014, 0.011, 0.024));
    rock.tri(root, bend, end, new T.Color(i % 2 ? 0x657139 : 0x87934a));
  }
  return [rock.geometry(), trim.geometry(), jewel.geometry()];
}

function engraved(
  ctx,
  str,
  x,
  y,
  size,
  width,
  ink,
  serif = false,
  align = "center",
) {
  // A dark bevel cuts the inside edge of each stem. Keep the baseline and
  // typographic bounds fixed when the reading goes from one to three digits.
  ctx.font =
    (serif ? "600 " : "400 ") +
    size +
    "px " +
    (serif ? "Georgia, serif" : '"IBM Plex Mono", Consolas, monospace');
  ctx.textAlign = align;
  ctx.textBaseline = "middle";
  ctx.fillStyle = "#000";
  ctx.lineWidth = size > 45 ? 9 : 5;
  ctx.strokeStyle = "#000";
  ctx.strokeText(str, x, y, width);
  ctx.fillStyle = "#84502c";
  ctx.fillText(str, x, y + 3, width);
  ctx.fillStyle = ink;
  ctx.fillText(str, x, y, width);
}

function inscribe(ctx, data, active) {
  const { label, reading, warning, quality } = data;
  const [, , accent] = stones[data.family];
  const hue = "#" + accent.toString(16).padStart(6, "0");
  ctx.clearRect(0, 0, 600, 400);
  const available =
    data.metric.value != null &&
    ["Measured", "Estimated", "Derived"].includes(quality);
  ctx.strokeStyle = active ? "#ffd884" : hue;
  ctx.lineWidth = active ? 4 : 2;
  ctx.globalAlpha = active ? 1 : 0.58;
  ctx.beginPath();
  for (let sign of [-1, 1]) {
    ctx.moveTo(300 + sign * 155, 133);
    ctx.bezierCurveTo(
      300 + sign * 174,
      123,
      300 + sign * 184,
      109,
      300 + sign * 194,
      126,
    );
    ctx.moveTo(300 + sign * 177, 270);
    ctx.bezierCurveTo(
      300 + sign * 167,
      279,
      300 + sign * 145,
      280,
      300 + sign * 123,
      279,
    );
  }
  ctx.stroke();
  ctx.globalAlpha = 1;
  engraved(ctx, label, 300, 134, 53, 288, active ? "#ffebbb" : "#efd7a4", true);
  engraved(
    ctx,
    reading,
    300,
    205,
    reading.length > 7 ? 71 : 80,
    351,
    available ? "#ffdda1" : "#b8b6ab",
  );
  engraved(
    ctx,
    warning ? "WARNING" : quality,
    300,
    277,
    37,
    267,
    warning ? "#ff6e53" : available ? hue : "#c6c4ba",
    true,
  );
}

function inscription(grain, width, height) {
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext("2d");
  const material = finish(grain);
  const mask = new T.CanvasTexture(canvas);
  mask.colorSpace = T.SRGBColorSpace;
  material.emissiveMap = mask;
  material.emissive.set(0xffffff);
  material.emissiveIntensity = 0.93;
  material.onBeforeCompile = (shader) => {
    // Suppress sun glare under the glyphs without tinting the rest of the face.
    shader.fragmentShader = shader.fragmentShader.replace(
      "#include <emissivemap_fragment>",
      `
      #include <emissivemap_fragment>
      float cut = emissiveColor.a;
      vec2 face = vEmissiveMapUv - .5;
      // Packed mask alpha marks the chiseled recess, including its dark wall.
      float worn = sampledDiffuseColor.r;
      float patina = texture2D(map, vMapUv * 2.9 + .37).g;
      float fleck = (.44 + worn) * (.64 + patina * .63);
      float bevel = clamp(.95 + .42 * dFdy(cut) - .18 * dFdx(cut),.59,1.12);
      diffuseColor.rgb *= (1. - cut*.95) * fleck * (.9 + face.y*.5);
      roughnessFactor = mix(roughnessFactor,.47,cut);
      totalEmissiveRadiance *= cut * bevel * (.72 + .42*patina);
      totalEmissiveRadiance += diffuseColor.rgb * .105;
    `,
    );
  };
  return {
    material,
    paint(draw) {
      ctx.setTransform(width / 600, 0, 0, height / 400, 0, 0);
      draw(ctx);
      mask.needsUpdate = true;
    },
  };
}

export function createTablet(parent, budget, materials, slot) {
  const group = new T.Group();
  parent.add(group);
  const width = [384, 512, 640, 768][budget.textures];
  const label = inscription(
    materials.grain,
    width,
    Math.round((width * 2) / 3),
  );
  const jewel = mineral();
  const plate = add(group, new T.BufferGeometry(), label.material, true);
  const edge = add(group, new T.BufferGeometry(), materials.bronze);
  const ore = add(group, new T.BufferGeometry(), jewel);
  const home = vec(0, 0, 0);
  let shape = "",
    previous = "",
    id = "";
  function update(frame, data, hover, location, inspect) {
    group.visible = !!data;
    if (!data) {
      id = "";
      return;
    }
    if (shape !== data.family) {
      shape = data.family;
      const geo = stoneShape(shape, slot, budget.detail);
      for (const [i, part] of [plate, edge, ore].entries()) {
        part.geometry.dispose();
        part.geometry = geo[i];
      }
    }
    const selected = data.id === frame.selected;
    const active = selected || hover === data.id;
    const key = [
      data.id,
      data.label,
      data.quality,
      data.reading,
      data.warning,
      active,
    ].join("|");
    if (key !== previous) {
      label.paint((ctx) => inscribe(ctx, data, active));
      previous = key;
    }
    id = data.id;
    const { time, weather, intensity } = frame;
    home.copy(location);
    const drift = frame.page === 0 && !active && !frame.selected ? 0.045 : 0;
    group.position.copy(home);
    group.scale.setScalar(0.82 + (selected ? (0.18 * inspect) / 1.27 : 0));
    group.position.y += drift * sin(time * 0.69 + slot * 2.7);
    group.position.z += selected ? inspect : -inspect * 0.9;
    group.rotation.y = selected
      ? 0
      : -home.x * 0.039 + drift * 0.6 * sin(time * 0.38 + slot);
    group.rotation.x = selected ? 0 : -0.043;
    group.rotation.z = drift * 0.4 * cos(0.32 * time + slot);
    const level = data.level;
    label.material.roughness =
      (shape === "gpu" ? 0.69 : 0.97) - weather.rain * 0.21;
    label.material.emissiveIntensity = active ? 1.02 : 0.81;
    jewel.uniforms.energy.value = level == null ? 0 : 0.14 + intensity * level;
    jewel.uniforms.fill.value =
      level == null ? -1 : shape === "memory" ? level * 0.87 : 3;
    jewel.uniforms.time.value = time;
    // An iGPU sensor must never color a different adapter. A sensor that is
    // off the current shelf cannot contribute a device-local effect.
    const temp =
      shape === "gpu" ? "temp" : shape === "igpu" ? "integrated.temp" : "";
    const sameBoard =
      temp &&
      frame.data.relics.find(
        (r) =>
          r.family === "thermal" &&
          r.id === temp &&
          r.metric.device === data.metric.device,
      );
    jewel.uniforms.heat.value = data.warning ? 1 : (sameBoard?.level ?? 0);
    plate.userData.relicId = id;
  }
  return {
    group,
    plate,
    update,
    get id() {
      return id;
    },
  };
}

// Use the core index from the native topology lookup. Windows processor
// groups and enumeration order alone do not establish sibling relationships.
function topology(details) {
  const cores = new Map();
  for (const d of details) {
    const m = /^Core (\d+) · LP (\d+(?:,\d+)*)$/.exec(d.metric.name);
    if (!m || d.key !== "lp." + m[2]) continue;
    if (!cores.has(m[1])) cores.set(m[1], []);
    cores.get(m[1]).push(d);
  }
  return [...cores];
}

function slabShapes(count) {
  const body = carving(),
    rim = carving();
  const map = (a, r, z) => {
    const x = cos(a),
      y = sin(a);
    const s = 1 + 0.014 * sin(19 * a) + 0.007 * cos(33 * a);
    return vec(
      1.018 * r * s * Math.sign(x) * Math.abs(x) ** 0.43,
      0.716 * r * s * Math.sign(y) * Math.abs(y) ** 0.41,
      z,
    );
  };
  body.lathe(
    [
      [0, 0.123, 0],
      [0.94, 0.123, 0x55534d],
      [0.98, 0.148, 0x61594b],
      [1, 0.066, 0x847660],
      [1, -0.123, 0x393734],
      [0, -0.123, 0x47403c],
    ],
    64,
    map,
  );
  rim.lathe(
    [
      [0.908, 0.13, 0],
      [0.92, 0.143, 0xb98b53],
    ],
    64,
    map,
  );
  const tint = new T.Color(0x494332),
    dark = new T.Color(0x1e211c);
  for (let i = 0; i < count; i++) {
    const x = ((i % 4) - 1.5) * 0.39;
    const y = -0.017 - Math.floor(i / 4) * 0.311;
    const p = (dx, dy, z) => vec(x + dx, y + dy, z);
    const a = p(-0.181, -0.135, 0.163),
      b = p(0.181, -0.135, 0.163),
      c = p(0.181, 0.135, 0.163),
      d = p(-0.181, 0.135, 0.163);
    body.quad(a, b, c, d, dark);
    body.quad(a, p(-0.191, -0.14, 0.12), p(0.191, -0.14, 0.12), b, tint);
    body.quad(b, p(0.191, -0.14, 0.12), p(0.191, 0.14, 0.12), c, tint);
    body.quad(c, p(0.191, 0.14, 0.12), p(-0.191, 0.14, 0.12), d, tint);
    body.quad(d, p(-0.191, 0.14, 0.12), p(-0.191, -0.14, 0.12), a, tint);
  }
  return [body.geometry(), rim.geometry()];
}

function catalog(ctx, data, cores) {
  ctx.clearRect(0, 0, 600, 400);
  // Correct for the physically taller inscription surface.
  ctx.save();
  ctx.scale(1, 2 / 3);
  const title = data.metric.name;
  engraved(ctx, title, 300, 114, 36, 354, "#ffdc88", true);
  engraved(ctx, data.metric.source, 300, 157, 26, 373, "#ccd8cb", true);
  const utc =
    data.observed != null
      ? new Date(data.observed).toISOString().slice(11, 23) + " UTC"
      : "Time unavailable";
  engraved(ctx, utc, 300, 193, 26, 331, "#ffffff");
  if (cores.length) {
    engraved(
      ctx,
      "Logical processors · utilization",
      300,
      229,
      22,
      357,
      "#e6c58d",
      true,
    );
    cores.slice(0, 8).forEach(([core, threads], i) => {
      const x = 300 + ((i % 4) - 1.5) * 97.5,
        y = 306 + Math.floor(i / 4) * 116.625;
      engraved(ctx, "Core " + core, x, y - 27, 21, 79, "#ffda9e", true);
      for (const [j, thread] of threads.slice(0, 2).entries()) {
        const m = thread.metric;
        const value = m.value;
        const shade =
          value != null &&
          m.unit === "%" &&
          ["Measured", "Derived"].includes(m.quality)
            ? "hsl(44,91%," + (68 + value * 0.31) + "%)"
            : "#d9e1df";
        engraved(
          ctx,
          thread.key.slice(3) + "  " + thread.reading,
          x,
          y + 1 + j * 28,
          22,
          82,
          shade,
        );
      }
    });
    if (cores.length > 8 || cores.some(([, t]) => t.length > 2))
      engraved(
        ctx,
        "More in the device list",
        300,
        492,
        21,
        322,
        "#ffdb99",
        true,
      );
  } else {
    const rows = data.details.slice(0, 4);
    if (!rows.length)
      engraved(ctx, data.quality, 300, 305, 43, 350, "#f2debc", true);
    rows.forEach((row, i) => {
      const y = 256 + 55 * i;
      engraved(ctx, row.metric.name, 105, y, 25, 207, "#efe7ce", true, "left");
      engraved(ctx, row.reading, 498, y, 25, 170, "#fbf9e6", false, "right");
    });
    if (data.warning)
      engraved(ctx, data.warning, 300, 478, 25, 362, "#ff8467", true);
    else if (data.details.length > 4)
      engraved(
        ctx,
        "+" + (data.details.length - 4) + " more",
        300,
        478,
        23,
        355,
        "#eed598",
        true,
      );
  }
  ctx.restore();
}

export function inspector(parent, budget, materials) {
  const group = new T.Group();
  parent.add(group);
  const size = [512, 768, 896, 1024][budget.textures];
  const ink = inscription(materials.grain, size, size);
  group.scale.set(1.15, 1.72, 1);
  const body = add(group, new T.BufferGeometry(), ink.material, true);
  const rim = add(group, new T.BufferGeometry(), materials.bronze);
  let previous,
    count = -1;
  return (data, position, t, targets) => {
    group.visible = !!data;
    if (!data) return;
    targets.push(body);
    group.position.copy(position);
    group.position.x -= Math.sign(position.x) * 2.434;
    group.position.y -= 0.72 * (1 - t);
    group.rotation.x = -0.27 * (1 - t);
    // The frame interpolator may copy a relic at display cadence. Use the
    // details array identity to detect publication without scanning all LPs.
    if (
      previous?.details === data.details &&
      previous.observed === data.observed &&
      previous.id === data.id &&
      previous.quality === data.quality &&
      previous.warning === data.warning
    )
      return;
    previous = data;
    const cores = data.family === "cpu" ? topology(data.details) : [];
    const visible = Math.min(8, cores.length);
    if (count !== visible) {
      count = visible;
      body.geometry.dispose();
      rim.geometry.dispose();
      [body.geometry, rim.geometry] = slabShapes(count);
    }
    ink.paint((ctx) => catalog(ctx, data, cores));
  };
}
