import * as T from "three";
import {
  add,
  carving,
  cos,
  finish,
  mineral,
  sin,
  TAU,
  vec,
} from "./relics-mesh.js";
import { instrument, foundry } from "./relics-instruments.js";
import { chisel } from "./relics-etch.js";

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

// The toolpath atlas follows the actual rendered advance and cap height,
// including the fit-to-width scale for rates and long device units.
function number(ctx, box, reading, y, size, maxWidth, ink) {
  engraved(ctx, reading, 300, y, size, maxWidth, ink);
  const metrics = ctx.measureText?.(reading);
  const width = Math.min(
    maxWidth,
    metrics?.width ?? size * 0.6 * reading.length,
  );
  const above = metrics?.actualBoundingBoxAscent ?? size * 0.39;
  const below = metrics?.actualBoundingBoxDescent ?? size * 0.39;
  box.set(
    0.5 - width / 1200,
    1 - (y + (below - above) * 0.5) / 400,
    width / (600 * Math.max(1, reading.length)),
    Math.max(1, above + below) / 400,
  );
}

function inscribe(ctx, data, active, selected, box) {
  ctx.clearRect(0, 0, 600, 400);
  const { label, reading, warning, quality } = data;
  const hue = "#" + foundry[data.family][2].toString(16).padStart(6, "0");
  const available =
    data.metric.value != null &&
    ["Measured", "Derived", "Estimated"].includes(quality);
  engraved(
    ctx,
    label,
    300,
    selected ? 113 : 130,
    selected ? 43 : 48,
    238,
    active ? "#ffefce" : "#f9dcab",
    true,
  );
  number(
    ctx,
    box,
    reading,
    selected ? 175 : 200,
    reading.length > 7 ? 56 : 67,
    307,
    available ? "#ffdf9a" : "#c4ccbe",
  );
  engraved(
    ctx,
    warning ? "WARNING" : quality,
    300,
    selected ? 231 : 266,
    selected ? 30 : 35,
    244,
    warning ? "#ff7154" : available ? hue : "#d4d4c7",
    true,
  );
  if (selected) {
    engraved(ctx, data.metric.source, 300, 272, 27, 260, "#ffedce", true);
    const stamp =
      data.observed != null
        ? new Date(data.observed).toISOString().slice(11, 23) + " UTC"
        : "Time unavailable";
    engraved(ctx, stamp, 300, 304, 20, 202, "#e2ddbe");
  }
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

export const closeView = vec(-1.2, 2.37, 1.94);

export function createTablet(parent, budget, materials, slot) {
  const group = new T.Group();
  parent.add(group);
  const width = [384, 512, 640, 768][budget.textures];
  const label = inscription(
    materials.grain,
    width,
    Math.round((width * 2) / 3),
  );
  const box = new T.Vector4(),
    cut = chisel(label.material, materials.paths);
  const jewel = mineral();
  const plate = add(group, new T.BufferGeometry(), label.material, true);
  const edge = add(group, new T.BufferGeometry(), materials.bronze);
  const ore = add(group, new T.BufferGeometry(), jewel);
  const rotor = add(group, new T.BufferGeometry(), materials.bronze);
  const parts = [plate, edge, ore, rotor];
  let shape = "",
    previous = "",
    id = "",
    travel = 0,
    angle = 0;
  function update(frame, data, hover, location) {
    group.visible = !!data;
    if (!data) {
      id = "";
      travel = 0;
      cut(frame);
      return;
    }
    if (shape !== data.family) {
      shape = data.family;
      const geometry = instrument(shape, slot, budget.detail);
      parts.forEach((part, i) => {
        part.geometry.dispose();
        part.geometry = geometry[i];
        part.name =
          shape + " " + ["inlay", "casting", "mineral", "mechanism"][i];
      });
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
      selected,
      selected && data.metric.source,
      selected && data.observed,
    ].join("|");
    if (key !== previous) {
      label.paint((ctx) => inscribe(ctx, data, active, selected, box));
      previous = key;
    }
    cut(frame, data, box);
    if (id !== data.id) travel = 0;
    id = data.id;
    for (const part of parts) part.userData.relicId = id;
    const { time, weather, intensity } = frame;
    travel = frame.motion
      ? T.MathUtils.clamp(travel + (selected ? 1 : -1) * frame.dt * 2.4, 0, 1)
      : +selected;
    const t = travel * travel * (3 - 2 * travel);
    const drift = frame.page === 0 && !active && !frame.selected ? 0.017 : 0;
    group.position.copy(location).lerp(closeView, t);
    group.position.y +=
      drift * sin(time * 0.59 + slot) + 0.19 * sin(Math.PI * t);
    group.position.z += 0.54 * sin(Math.PI * t);
    group.scale.setScalar(0.969 + t * 0.277);
    group.rotation.y =
      T.MathUtils.lerp(
        -0.74 * Math.atan2(location.x, 10 - location.z),
        0.123,
        t,
      ) +
      drift * sin(time * 0.38 + slot);
    group.rotation.x =
      (1 - t) * 0.74 * Math.atan2(location.y - 3.25, 10 - location.z);
    group.rotation.z = drift * cos(0.32 * time + slot);
    const level = data.level;
    if (frame.motion && !active && level != null)
      angle =
        (angle +
          frame.dt * level * intensity * (shape === "cooling" ? 2.8 : 0.54)) %
        TAU;
    if (shape === "storage" || shape === "battery" || shape === "power")
      rotor.rotation.y = angle;
    else rotor.rotation.z = angle;
    label.material.roughness =
      (shape === "gpu" ? 0.69 : 0.97) - weather.rain * 0.21;
    label.material.emissiveIntensity = active ? 1.06 : 0.925;
    jewel.uniforms.energy.value = level == null ? 0 : 0.18 + intensity * level;
    jewel.uniforms.fill.value =
      level == null ? -1 : shape === "memory" ? level * 1.98 : 3;
    jewel.uniforms.time.value = time;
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
  }
  return {
    group,
    plate,
    parts,
    update,
    get id() {
      return id;
    },
  };
}

// A fold-out cluster of four mineral lenses grows from a shared spindle.
// Its open spaces reveal the scene behind. These are summaries, the journal
// retains the full channel, unit, original precision and history controls.
const leaves = [
  [0, 0.809],
  [0.727, 0],
  [0, -0.809],
  [-0.727, 0],
];
function rosette(parent, materials) {
  const metal = carving();
  const hub = vec(0, 0, -0.085);
  const gold = new T.Color(0xdba663),
    tarnish = new T.Color(0x548478);
  for (const [x, y] of leaves) {
    for (const k of [-1, 1]) {
      const mid = vec(0.56 * x + k * y * 0.38, 0.56 * y - k * x * 0.46, -0.004);
      metal.stem(hub, mid, 0.071, 0.039, gold);
      metal.stem(mid, vec(x, y, -0.03), 0.039, 0.062, tarnish);
    }
    metal.lathe(
      [
        [0.95, 0.028, 0],
        [0.967, 0.067, 0xc89449],
        [1, 0.049, 0xfbdd97],
        [1.09, -0.057, 0x926130],
      ],
      28,
      (a, r, z) => vec(x + 0.602 * r * cos(a), y + 0.431 * r * sin(a), z),
    );
  }
  metal.lathe(
    [
      [0, 0.121, 0],
      [0.105, 0.102, 0x77baa7],
      [0.14, 0.093, 0xe3b567],
      [0.16, -0.11, 0x614834],
    ],
    16,
    (a, r, z) => vec(cos(a) * r, sin(a) * r, z),
  );
  add(parent, metal.geometry(), materials.bronze);
}

function satellite(parent, materials, slot, size) {
  const [x, y] = leaves[slot];
  const jasper = carving();
  jasper.lathe(
    [
      [0, 0.141, 0],
      [0.71, 0.108, 0x45453f],
      [1, 0.04, 0x3b352f],
      [1.028, -0.12, 0x6f6751],
    ],
    28,
    (a, r, z) => vec(0.602 * r * cos(a), 0.431 * r * sin(a), z),
  );
  const face = jasper.geometry();
  // Spread the available canvas samples over the miniature instrument.
  const uv = face.attributes.uv,
    pos = face.attributes.position;
  for (let i = 0; i < uv.count; i++)
    uv.setXY(i, 0.5 + pos.getX(i) / 1.25, 0.5 + pos.getY(i) / 0.9);
  const ink = inscription(materials.grain, size, Math.round(size * 0.72));
  const box = new T.Vector4(),
    cut = chisel(ink.material, materials.paths);
  const stone = add(parent, face, ink.material, true);
  stone.position.set(x, y, 0);
  let previous = "";
  return (frame, d, targets) => {
    stone.visible = !!d;
    if (!d) {
      cut(frame);
      return;
    }
    targets.push(stone);
    const m = d.metric;
    // Only an explicit index supplied alongside that very logical processor
    // can identify a core. Never infer siblings from enumeration order.
    const core = /^Core (\d+) · LP (\d+(?:,\d+)*)$/.exec(m.name);
    const topology = core && d.key === "lp." + core[2];
    const row = {
      id: d.key,
      reading: d.reading,
      metric: m,
      quality: m.quality,
    };
    const key = [d.key, m.name, d.reading, m.quality].join("|");
    if (key !== previous) {
      ink.paint((ctx) => {
        ctx.clearRect(0, 0, 600, 400);
        engraved(
          ctx,
          topology ? "Core " + core[1] : m.name,
          300,
          topology ? 90 : 117,
          51,
          topology ? 337 : 394,
          "#f6dea4",
          true,
        );
        if (topology)
          engraved(ctx, "LP " + core[2], 300, 142, 38, 327, "#e1d8bc");
        number(ctx, box, d.reading, 211, 66, 453, "#ffdda1");
        engraved(ctx, m.quality, 300, 291, 44, 352, "#b7edcd", true);
      });
      previous = key;
    }
    cut(frame, row, box);
  };
}
export function inspector(parent, budget, materials) {
  const group = new T.Group();
  parent.add(group);
  rosette(group, materials);
  const size = [256, 384, 448, 512][budget.textures];
  const detail = leaves.map((_, i) => satellite(group, materials, i, size));
  let raised = 0;
  return (frame, data, targets) => {
    const start = 4 * (frame.detailPage ?? 0);
    group.visible = !!data && !frame.journal && data.details.length > start;
    if (!group.visible) {
      raised = 0;
      for (const update of detail) update(frame);
      return;
    }
    raised = frame.motion ? Math.min(1, raised + frame.dt * 2.1) : 1;
    const t = raised * raised * (3 - 2 * raised);
    group.position.set(1.394, 2.37 - 0.405 * (1 - t), 1.928 - 0.614 * (1 - t));
    group.rotation.y = -0.164 - 0.458 * (1 - t);
    group.rotation.z = -0.215 * (1 - t);
    group.scale.setScalar(0.776 + 0.224 * t);
    for (let i = 0; i < detail.length; i++)
      detail[i](frame, data.details[start + i], targets);
  };
}
