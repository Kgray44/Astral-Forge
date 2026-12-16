import * as T from "three";
import { add, carving, cos, finish, granite, sin, vec } from "./relics-mesh.js";
import { underBranches } from "./relic-shade.js";
import { createHeart } from "./relics-heart.js";
import { stands } from "./relics-instruments.js";
export { sockets } from "./relics-instruments.js";
import { toolpaths } from "./relics-etch.js";
import { createTablet, inspector, closeView } from "./relics-stone.js";

export const shelf = [
  [1.91, 3.75, 0.56],
  [4.4, 3.75, 0.56],
  [1.91, 1.57, 0.56],
  [4.4, 1.57, 0.56],
];
// The archive shares the grove's back wall. Move the seal behind two
// bookcases so alcoves stay directly accessible through the same camera.
function apse(parent, materials) {
  const group = new T.Group();
  parent.add(group);
  const arch = carving(),
    metal = carving();
  const ochre = new T.Color(0xb79052),
    stone = new T.Color(0x716b5d);
  for (const [x, y] of shelf)
    for (const side of [-1, 1]) {
      const center = x * side;
      const map = (a, r, z) =>
        vec(center + r * cos(a), y + 0.03 + r * sin(a), z);
      for (let i = 0; i < 11; i++) {
        const start = (i * Math.PI) / 11 + 0.004;
        arch.lathe(
          [
            [1, -0.55, 0],
            [1, -0.19, 0x34352e],
            [1.04, -0.129, 0x877660],
            [1.18, -0.13, 0x655f52],
            [1.22, -0.18, 0x81745f],
            [1.22, -0.6, 0x584e42],
            [1, -0.55, 0x47453e],
          ],
          3,
          map,
          start,
          Math.PI / 11 - 0.008,
          true,
        );
        metal.stem(
          map(start + 0.14, 1.08, -0.12),
          map(start + 0.14, 1.14, -0.12),
          0.027,
          0.006,
          ochre,
        );
      }
      for (const s of [-1, 1]) {
        const p = vec(center + s * 1.12, y + 0.046, -0.29),
          q = p.clone();
        q.y = Math.max(0, y - 1.34);
        arch.stem(p, q, 0.162, 0.174, stone, 9);
        metal.stem(p, p.clone().add(vec(0, -0.14, 0)), 0.201, 0.162, ochre, 9);
      }
      const ledge = (r, z) => vec(center + r, y - 0.79, z);
      arch.stem(ledge(-1.17, 0.05), ledge(1.17, 0.05), 0.207, 0.207, stone, 8);
      metal.stem(
        ledge(-1.17, 0.239),
        ledge(1.17, 0.239),
        0.033,
        0.033,
        ochre,
        6,
      );
    }
  add(group, arch.geometry(), materials.rock, true);
  add(group, metal.geometry(), materials.bronze);
  return group;
}

// The flowing points run on two lanes with independent directions. Allocate
// for both even on a quiet system, never increase work in response to load.
function threads(parent, budget) {
  const density = [0, 6, 10, 14][budget.particles];
  const size = 8 * density * 2;
  const geometry = new T.BufferGeometry();
  const pos = new T.BufferAttribute(new Float32Array(size * 3), 3).setUsage(
    T.DynamicDrawUsage,
  );
  const rgb = new T.BufferAttribute(new Float32Array(size * 3), 3).setUsage(
    T.DynamicDrawUsage,
  );
  geometry.setAttribute("position", pos);
  geometry.setAttribute("color", rgb);
  const dust = new T.Points(
    geometry,
    new T.PointsMaterial({
      size: 0.064,
      transparent: true,
      opacity: 0.8,
      blending: T.AdditiveBlending,
      depthWrite: false,
      vertexColors: true,
    }),
  );
  dust.frustumCulled = false;
  parent.add(dust);
  const enter = new T.Color(0x99fbfc);
  const leave = new T.Color(0xffb357);
  const idle = new T.Color(0xffcf77);
  return (frame, slots) => {
    let n = 0;
    dust.visible =
      frame.page === 0 &&
      !frame.selected &&
      frame.motion &&
      density > 0 &&
      frame.intensity > 0;
    if (!dust.visible) return n;
    const { time, data, intensity } = frame;
    data.relics.forEach((d, i) => {
      if (i >= slots.length) return;
      const end = slots[i].group.position;
      const directional = d.incoming != null || d.outgoing != null;

      for (let lane = 0; lane < (directional ? 2 : 1); lane++) {
        const speed = directional
          ? lane === 0
            ? d.incoming
            : d.outgoing
          : d.level;
        const tint = directional ? (lane === 0 ? enter : leave) : idle;
        // Slot allocation is fixed. A missing or still lane deposits no light.
        const brightness = speed > 0 ? intensity * (0.43 + speed * 0.8) : 0;
        const offset = directional ? lane * 0.3 - 0.15 : 0;
        for (let j = 0; j < density; j++) {
          const phase = (time * 0.25 + j / density + i * 0.341) % 1;
          const t = directional
            ? lane === 0
              ? phase
              : 1 - phase
            : j / density;
          const arc = sin(Math.PI * t);
          const strength =
            brightness *
            (0.2 + 0.8 * arc) *
            (directional ? 1 : 0.7 + 0.28 * sin(time * 1.37 + j));
          pos.setXYZ(
            n,
            end.x * t,
            2.65 +
              (end.y - 2.65) * t +
              arc * (-0.57 + offset + 0.1 * sin(time + j * 0.3)),
            end.z * t + 0.42 * arc,
          );
          rgb.setXYZ(
            n++,
            strength * tint.r,
            strength * tint.g,
            strength * tint.b,
          );
        }
      }
    });
    geometry.setDrawRange(0, n);
    pos.needsUpdate = rgb.needsUpdate = true;
    return n;
  };
}

export const grove = [
  [2.38, 4.25, -0.92],
  [4.37, 3.21, -0.32],
  [4.14, 1.44, 0.42],
  [2.08, 1.22, 1.19],
];
export function createRelics(scene, budget, shade, canopy) {
  const root = new T.Group(),
    shrine = new T.Group();
  scene.add(root);
  root.add(shrine);
  const grain = granite([128, 256, 384, 512][budget.textures], true);
  const inspectionLight = new T.PointLight(0xffcd88, 0, 3.8, 2);
  inspectionLight.position.set(-0.08, 3.45, 3.21);
  root.add(inspectionLight);
  const fire = new T.MeshStandardMaterial({
    emissive: 0xff942b,
    vertexColors: true,
    side: T.DoubleSide,
  });
  const materials = {
    grain,
    dapple: (material) => underBranches(material, canopy),
    lamp: inspectionLight.position,
    paths: toolpaths(),
    rock: finish(grain),
    bronze: finish(grain, true),
    fire,
  };
  materials.dapple(materials.rock);
  materials.dapple(materials.bronze);
  shade?.receive(materials.rock);
  const seal = createHeart(shrine, budget, materials);
  const alcoves = apse(root, materials);
  const feet = stands(root, grove, materials, budget.detail);
  const slots = Array.from({ length: 8 }, (_, i) =>
    createTablet(root, budget, materials, i),
  );
  const inspect = inspector(root, budget, materials);
  const wisps = threads(root, budget);
  const home = vec(0, 0, 0);
  const targets = [];
  let particles = 0,
    hover = null,
    selected = "",
    archive = null,
    aisle = 0,
    descent = 0,
    shrineDepth = 0;
  return {
    update(frame) {
      shade?.begin(frame.weather);
      root.visible = frame.page < 2;
      if (!root.visible) {
        hover = null;
        archive = null;
        particles = 0;
        return;
      }
      const inArchive = frame.page === 1;
      if (archive === null || !frame.motion) aisle = Number(inArchive);
      if (inArchive !== archive) hover = null;
      archive = inArchive;
      aisle = T.MathUtils.clamp(
        aisle + (archive ? 1 : -1) * frame.dt * 2.2,
        0,
        1,
      );
      const reveal = aisle * aisle * (3 - 2 * aisle);
      selected = frame.selected;
      // Lower the other mounts into the sanctuary when an object is lifted.
      // Keep the housing in place for a direct switch between two readings.
      const close = !!selected || !!frame.heart;
      descent = frame.motion
        ? T.MathUtils.clamp(descent + (close ? 1 : -1) * frame.dt * 3.1, 0, 1)
        : Number(close);
      const lowered = descent * descent * (3 - 2 * descent);
      shrineDepth = frame.motion
        ? T.MathUtils.clamp(
            shrineDepth + (selected ? 1 : -1) * frame.dt * 3.1,
            0,
            1,
          )
        : Number(!!selected);
      const retract = shrineDepth * shrineDepth * (3 - 2 * shrineDepth);
      alcoves.visible = reveal > 0 && lowered < 1;
      alcoves.position.z = -2.7 * (1 - reveal);
      alcoves.position.y = -5.25 * (1 - reveal * (1 - lowered));
      // Leave the point light enrolled while the seed is underground so a
      // change in the light count cannot force a shader rebuild mid-flight.
      shrine.position.y = -4.9 * retract;
      shrine.position.z = -2.15 * reveal;
      shrine.scale.setScalar(1 - 0.22 * reveal);
      seal(frame);
      feet.visible = reveal < 1 && lowered < 1;
      feet.position.y = -5.25 * (reveal + lowered - reveal * lowered);
      feet.position.z = -1.62 * reveal;
      inspectionLight.intensity = 1.09 * retract;
      const rows = frame.data.relics;
      targets.length = 0;
      let record;
      for (let i = 0; i < slots.length; i++) {
        const slot = slots[i],
          d = rows[i],
          pair = i >> 1;
        const [x, y, z] = grove[pair];
        const side = i % 2 === 0 ? -1 : 1;
        home.set(
          T.MathUtils.lerp(x, shelf[pair][0], reveal) * side,
          T.MathUtils.lerp(y, shelf[pair][1], reveal),
          T.MathUtils.lerp(z, shelf[pair][2], reveal),
        );
        const lifted = d && d.id === selected;
        const drop = lifted ? 0 : lowered;
        home.y -= 5.25 * drop;
        slot.update(frame, drop < 1 ? d : undefined, hover, home);
        shade?.place(slot.group);
        if (!slot.group.visible || (!lifted && close)) continue;
        targets.push(...slot.parts);
        if (d.id === selected) {
          record = d;
        }
      }
      inspect(frame, record, targets);
      particles = wisps(frame, slots);
      materials.rock.roughness = 0.97 - 0.34 * frame.weather.rain;
      materials.rock.color.set(0xffffff).lerp(ice, frame.weather.snow);
    },
    pick(raycaster) {
      hover =
        raycaster && root.visible
          ? (raycaster.intersectObjects(targets, false)[0]?.object.userData
              .relicId ?? null)
          : null;
      return hover;
    },
    get instruments() {
      return targets;
    },
    focus(id) {
      const slot = slots.find((s) => s.id === id);
      if (!slot || !id) return null;
      return id === selected ? closeView : slot.group.position;
    },
    dispose() {
      targets.length = 0;
    },
    get particles() {
      return particles;
    },
  };
}
const ice = new T.Color(0xc6deff);
