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
import { capstan, instrument, foundry } from "./relics-instruments.js";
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
  // Only the pigment belongs in the mask. A narrow pass of the same metal
  // keeps thin serifs legible when a distant face uses a smaller mip level.
  ctx.font =
    (serif ? "600 " : "400 ") +
    size +
    "px " +
    (serif ? "Georgia, serif" : '"IBM Plex Mono", Consolas, monospace');
  ctx.textAlign = align;
  ctx.textBaseline = "middle";
  ctx.lineJoin = "round";
  ctx.lineWidth = Math.min(1.5, 0.025 * size);
  ctx.strokeStyle = ink;
  ctx.strokeText(str, x, y, width);
  ctx.fillStyle = ink;
  ctx.fillText(str, x, y, width);
}

// Split leaves frame the identifying line and the maker's mark. The same
// cutter shades the ends of these tapered strokes and the walls of the text.
function sprig(ctx, y, arch, span) {
  ctx.strokeStyle = "#b48a50";
  ctx.lineWidth = 2.2;
  ctx.beginPath();
  for (const side of [-1, 1]) {
    const x = (k) => 300 + k * span * side;
    ctx.moveTo(300, y - arch * 8);
    ctx.bezierCurveTo(x(0.09), y, x(0.1), y, 300, y + arch * 7);
    ctx.moveTo(x(0.13), y + arch * 2);
    ctx.bezierCurveTo(x(0.28), y - arch * 6, x(0.67), y, x(1), y + arch * 12);
    ctx.moveTo(x(0.24), y);
    ctx.bezierCurveTo(x(0.39), y + arch * 8, x(0.61), y, x(0.8), y + arch * 6);
  }
  ctx.stroke();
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
  sprig(ctx, selected ? 72 : 81, 1, 69);
  sprig(ctx, selected ? 332 : 318, -1, selected ? 51 : 69);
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

function inscription({ grain, lamp }, width, height, index) {
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext("2d");
  const material = finish(grain);
  // Roughness follows the same section as the diffuse minerals. Use the
  // green channel of that lookup instead of sampling the stone twice.
  material.roughnessMap = null;
  const mask = new T.CanvasTexture(canvas);
  // Filter premultiplied dye and coverage together. Keeping the packed
  // channels raw avoids a black halo around the text on smaller mip levels.
  mask.premultiplyAlpha = true;
  material.emissiveMap = mask;
  material.emissive.set(0xffffff);
  material.emissiveIntensity = 0.93;
  const seam = new T.Vector2(0.381 * index + 0.19, 0.217 * index + 0.41);
  const angle = index * 2.39996 + 0.48;
  const section = new T.Vector4(
    cos(angle),
    sin(angle),
    1.25 / 0.602,
    0.9 / 0.431,
  );
  material.onBeforeCompile = (shader) => {
    shader.uniforms.readingLamp = { value: lamp };
    shader.uniforms.stoneOffset = { value: seam };
    shader.uniforms.stoneSection = { value: section };
    // Use the normal map's former three forward differences for the two
    // sides of the engraving and a second section through the stone.
    shader.fragmentShader =
      `uniform vec3 readingLamp;
       uniform vec2 stoneOffset;
       uniform vec4 stoneSection;
      ` +
      shader.fragmentShader
        .replace(
          "#include <map_fragment>",
          `
        vec4 rock = texture2D(map, vMapUv + stoneOffset);
      `,
        )
        .replace("#include <normal_fragment_maps>", "")
        .replace(
          "#include <emissivemap_fragment>",
          `
      // Resolve pigment and coverage together with a slightly finer mip.
      // A shallow contrast curve retains hairlines at the smallest scale.
      vec4 dye = texture2D(emissiveMap, vEmissiveMapUv, -.38);
      float cut = mix(dye.a, smoothstep(.13, .81, dye.a), .52);
      vec3 gold = dye.rgb / max(.10, dye.a);
      float bite = 1., contact = 0., chips = 0.;
      /* trace digit */
      vec2 face = vEmissiveMapUv - .5;
      // Cut each slab across the bedding at a different angle. The pale
      // mineral and the darker seam share a winding, interrupted edge.
      vec2 axis = stoneSection.xy;
      vec2 along = mat2(axis, vec2(-axis.y, axis.x)) * face;
      vec4 bed = texture2D(map, along * vec2(.53,1.42) + stoneOffset);
      vec4 pits = texture2D(map, vMapUv * 2.9 - stoneOffset);
      float fault = abs(bed.a - .46 + .117 * (rock.a - .5) + .039 * (pits.a - .5));
      float crack = 1. - smoothstep(.002, .027, fault);
      float quartz = 1. - smoothstep(.004, .021, abs(fault - .033));
      float radius = length(face * stoneSection.zw);
      float boundary = smoothstep(.48, .98, radius);
      float ore = quartz * smoothstep(.31, .7, rock.a) * (.23 + .77 * boundary);
      float wear = .35 * rock.r + .25 * pits.r + .4 * bed.r;
      float polish = smoothstep(.26, .76, bed.a);
      float bloom = smoothstep(.43,.79,pits.a + .29 * (rock.g - .5));
      float chalk = bloom * (.53 * quartz + .47 * boundary);
      float copper = boundary * polish * smoothstep(.18,.72,rock.a);
      diffuseColor.rgb *= (.73 + .81 * wear + .21 * face.y) * (1. - .58 * crack);
      diffuseColor.rgb = mix(diffuseColor.rgb, vec3(.038,.143,.106), .68 * copper);
      diffuseColor.rgb += vec3(.129,.118,.087) * chalk
                        + vec3(.196,.088,.024) * ore * wear;

      // Within reach of the lamp its position steers the lit wall of a
      // groove. Across the clearing the bevel follows the outdoor key.
      vec3 lamp = (viewMatrix * vec4(readingLamp, 1.)).xyz + vViewPosition;
      vec2 rake = lamp.xy;
      #if NUM_DIR_LIGHTS > 0
        rake = mix(lamp.xy, directionalLights[0].direction.xy,
                   smoothstep(2.45, 3.8, length(lamp)));
      #endif
      rake *= inversesqrt(dot(rake, rake) + .05);
      vec2 dx = dFdx(vEmissiveMapUv), dy = dFdy(vEmissiveMapUv);
      vec2 reach = dx * rake.x + dy * rake.y;
      float nearLip = textureGrad(emissiveMap, vEmissiveMapUv + reach, dx, dy).a;
      float farLip = textureGrad(emissiveMap, vEmissiveMapUv - reach, dx, dy).a;
      float litWall = max(nearLip - farLip, 0.) * bite;
      float shade = max(farLip - nearLip, 0.) * bite;
      float wall = min(1., fwidth(cut));
      // The guide is visible immediately. Only the completed stroke
      // displaces the normal and darkens the inner bevel of the cut.
      float groove = cut * bite;
      // Three normalizes the two screen tangents. Convert the physical
      // depth to a slope over each pixel before perturbing the normal.
      float burr = max(nearLip, farLip) * (1. - cut) * contact;
      float relief = .0027 * wear - .0018 * crack + .0008 * ore
                   + .0011 * burr - .0035 * groove;
      vec2 footprint = vec2(length(dFdx(vViewPosition)),length(dFdy(vViewPosition)));
      vec2 slope = clamp(vec2(dFdx(relief), dFdy(relief)) / max(footprint, vec2(.002)),
                         vec2(-.72), vec2(.72));
      normal = perturbNormalArb(-vViewPosition, normal, slope, faceDirection);
      roughnessFactor = mix(clamp(.29 + .34 * roughnessFactor * rock.g - .08 * polish
                               + .16 * crack - .13 * ore + .11 * chalk, .26, .78), .35, groove);
      metalnessFactor = mix(metalnessFactor, .42, max(ore,groove));
      diffuseColor.rgb *= (1. - cut * .97) * (1. - .86 * shade);
      // Real light and shadow color the recessed metal and the opposing
      // lip. Keep only the low-light reading guide and cutter self-lit.
      diffuseColor.rgb += gold * gold * groove * (.24 - .17 * shade)
                        + vec3(.35,.19,.062) * litWall * (1. - .8 * cut);
      float floorLight = .79 + .23 * wear - .54 * shade + .34 * litWall;
      totalEmissiveRadiance *= gold * gold * cut * mix(.52, .95 * floorLight, bite);
      totalEmissiveRadiance += vec3(3.1,1.23,.12) * contact * (.94*cut+.56*wall)
                             + vec3(2.2,1.09,.18) * chips;
    `,
        );
  };
  return {
    material,
    fit(family) {
      const [, , , w, h] = foundry[family];
      section.z = 2.4 / w;
      section.w = 1.6 / h;
    },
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
    materials,
    width,
    Math.round((width * 2) / 3),
    slot,
  );
  const box = new T.Vector4(),
    cut = chisel(label.material, materials.paths);
  const jewel = mineral();
  materials.dapple(label.material);
  materials.dapple(jewel);
  const plate = add(group, new T.BufferGeometry(), label.material, true);
  const edge = add(group, new T.BufferGeometry(), materials.bronze, true);
  const ore = add(group, new T.BufferGeometry(), jewel, true);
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
      label.fit(shape);
      angle = 0;
      if (shape === "storage") rotor.position.set(capstan.x, 0, capstan.z);
      else rotor.position.set(0, 0, 0);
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
      shape,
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
    // A vertical spindle also carries the collar below the thermal dial.
    // Set every axis in case a different instrument now uses this mount.
    const vertical =
      shape === "storage" ||
      shape === "battery" ||
      shape === "power" ||
      shape === "thermal";
    rotor.rotation.set(0, vertical ? angle : 0, vertical ? 0 : angle);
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
// Socket, mineral, two slopes and the stagger of the hinge. Keep the two
// halves of a leaf in the same local frame so the bezel hugs its shoulder.
const leaves = [
  [0, 0.809, 0x385453, 0.038, -0.054, -0.033],
  [0.727, 0, 0x5f4636, -0.074, 0.037, 0.025],
  [0, -0.809, 0x424963, -0.037, 0.068, -0.016],
  [-0.727, 0, 0x4c5140, 0.052, 0.061, 0.035],
];
function leaf(slot, a, r, z) {
  const [x, y, , pitch, roll, depth] = leaves[slot];
  const u = Math.sign(x),
    v = Math.sign(y);
  const along = u * cos(a) + v * sin(a);
  const across = v * cos(a) - u * sin(a);
  // A broad shoulder narrows to the tip. Three shallow scallops from a
  // hand file break the symmetry without stealing space from long units.
  const length = along * (1 - 0.13 * across ** 2 + 0.044 * along);
  const width = across * (1 - 0.21 * along ** 2 + 0.063 * along);
  const rim = r * (1 + 0.022 * sin(3 * a + slot) + 0.012 * cos(8 * a - slot));
  const dx = rim * (u * length + v * width);
  const dy = rim * (v * length - u * width);
  return vec(0.602 * dx, 0.431 * dy, z + pitch * dx + roll * dy + depth);
}
function rosette(parent, materials) {
  const metal = carving({ indexed: true });
  const hub = vec(0, 0, -0.085);
  const gold = new T.Color(0xdba663),
    tarnish = new T.Color(0x548478);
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
  // Two sprung bronze straps lead behind the main stone. Pack the fixed
  // parts first, then append each socket and its own pair of hinges.
  for (const side of [-1, 1]) {
    const bow = vec(-0.88, side * 0.14, -0.18);
    metal.stem(hub, bow, 0.054, 0.023, gold);
    metal.stem(bow, vec(-1.98, side * 0.052, -0.16), 0.023, 0.048, tarnish);
  }
  const ends = [metal.count()];
  for (const [slot, [x, y]] of leaves.entries()) {
    for (const k of [-1, 1]) {
      const mid = vec(0.56 * x + k * y * 0.38, 0.56 * y - k * x * 0.46, -0.004);
      metal.stem(hub, mid, 0.071, 0.039, gold);
      metal.stem(mid, vec(x, y, -0.03), 0.039, 0.062, tarnish);
    }
    metal.lathe(
      [
        [0.913, 0.033, 0],
        [0.953, 0.099, 0x955427],
        [1.007, 0.068, 0xf5c878],
        [1.055, -0.08, 0x80633f],
      ],
      28,
      (a, r, z, ring, i) => {
        // Peen four clasps into the lip using its existing corner vertices.
        const pin = i % 7 === 0 && ring < 2;
        const p = leaf(slot, a, pin ? r - 0.073 : r, pin ? z + 0.045 : z);
        p.x += x;
        p.y += y;
        return p;
      },
    );
    ends.push(metal.count());
  }
  const frame = add(parent, metal.geometry(), materials.bronze);
  frame.name = "lens spindle";
  return (count) => frame.geometry.setDrawRange(0, ends[count]);
}

function satellite(parent, materials, slot, size) {
  const [x, y, color] = leaves[slot];
  const rim = new T.Color(color).multiplyScalar(1.39);
  const jasper = carving();
  jasper.lathe(
    [
      [0, 0.165, 0],
      [0.79, 0.111, color],
      [0.972, 0.024, rim],
      [1.018, -0.12, 0x493d2d],
    ],
    28,
    (a, r, z) => leaf(slot, a, r, z),
  );
  const face = jasper.geometry();
  // Spread the available canvas samples over the miniature instrument.
  const uv = face.attributes.uv,
    pos = face.attributes.position;
  for (let i = 0; i < uv.count; i++)
    uv.setXY(i, 0.5 + pos.getX(i) / 1.25, 0.5 + pos.getY(i) / 0.9);
  const ink = inscription(materials, size, Math.round(size * 0.72), 8 + slot);
  const box = new T.Vector4(),
    cut = chisel(ink.material, materials.paths);
  materials.dapple(ink.material);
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
        sprig(ctx, topology ? 44 : 58, 1, 96);
        sprig(ctx, 352, -1, 90);
        // The bevel narrows above the centre. Keep longer names on two
        // lines of the jasper face without altering the operator's label.
        const split =
          !topology &&
          !d.key.startsWith("lp.") &&
          m.name.length > 14 &&
          m.name.match(/^(.{4,18})\s(.+)$/);
        if (split) {
          engraved(ctx, split[1], 300, 94, 40, 286, "#f6dea4", true);
          engraved(ctx, split[2], 300, 137, 42, 344, "#f6dea4", true);
        } else {
          engraved(
            ctx,
            topology ? "Core " + core[1] : m.name,
            300,
            topology ? 90 : 122,
            51,
            topology ? 294 : 331,
            "#f6dea4",
            true,
          );
        }
        if (topology)
          engraved(ctx, "LP " + core[2], 300, 142, 38, 327, "#e1d8bc");
        number(ctx, box, d.reading, 211, 66, 453, "#ffdda1");
        engraved(ctx, m.quality, 300, 287, 44, 313, "#b7edcd", true);
      });
      previous = key;
    }
    cut(frame, row, box);
  };
}
export function inspector(parent, budget, materials) {
  const group = new T.Group();
  parent.add(group);
  const sockets = rosette(group, materials);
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
    const count = Math.min(detail.length, data.details.length - start);
    sockets(count);
    const height = count === 1 ? 1.98 : 2.37;
    group.position.set(1.394, height - 0.405 * (1 - t), 1.928 - 0.614 * (1 - t));
    group.rotation.y = -0.164 - 0.458 * (1 - t);
    group.rotation.z = -0.215 * (1 - t);
    group.scale.setScalar(0.776 + 0.224 * t);
    for (let i = 0; i < detail.length; i++)
      detail[i](frame, data.details[start + i], targets);
  };
}
