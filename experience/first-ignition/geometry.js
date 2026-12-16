import * as T from "three";
import { SVGLoader } from "three/addons/loaders/SVGLoader.js";
import { parts } from "../../branding/source/paths.mjs";
import { ease, hits } from "./choreography.mjs";
import { metalVertex, metalFragment } from "./shaders.js";

// Clip each side of the waist separately. A slice never bridges the notch or arch.
function clip(points, dist) {
  const out = [];
  points.forEach((p, i) => {
    const prev = points[(i + points.length - 1) % points.length];
    const a = dist(prev),
      b = dist(p);
    if (a > 0 !== b > 0) out.push(prev.clone().lerp(p, a / (a - b)));
    if (b > 0) out.push(p);
  });
  return out.filter((p, i) => p.distanceTo(out[(i + 1) % out.length]) > 0.05);
}
export function sculpt(parent, uniforms) {
  const pieces = [];
  const loader = new SVGLoader();
  function piece(id, pts, depth, z, bevel, index, side = 0, level = -1) {
    const shape = new T.Shape(pts);
    const geo = new T.ExtrudeGeometry(shape, {
      depth,
      bevelSize: bevel,
      bevelThickness: bevel,
      bevelSegments: 3,
      curveSegments: 28,
    });
    geo.translate(0, 0, z - depth - bevel);
    const mat = new T.ShaderMaterial({
      uniforms: { ...uniforms, kind: { value: index }, fire: { value: 0 } },
      vertexShader: metalVertex,
      fragmentShader: metalFragment,
      side: T.DoubleSide,
    });
    const obj = new T.Mesh(geo, mat);
    obj.name = id + (side ? "_" + side + "_" + level : "");
    geo.computeBoundingBox();
    const pivot = geo.boundingBox.getCenter(new T.Vector3());
    geo.translate(-pivot.x, -pivot.y, -pivot.z);
    mat.uniforms.origin = { value: pivot };
    parent.add(obj);
    pieces.push({ obj, pivot, id, level, side, mat });
  }
  Object.entries(parts).forEach(([id, d], i) => {
    const path = loader.parse(
      '<svg xmlns="http://www.w3.org/2000/svg"><path d="' + d + '"/></svg>',
    ).paths[0];
    path.subPaths.forEach((sub, j) => {
      const pts = sub.getPoints(32).map((p) => new T.Vector2(p.x, -p.y));
      if (id === "anvil") {
        for (const side of [-1, 1]) {
          const half = clip(pts, (p) => side * p.x);
          for (let n = 0; n < 4; n++) {
            const range = [-560, -416, -320, -225, -120];
            const h = (p) => p.y + side * 0.052 * p.x;
            const slab = clip(
              clip(half, (p) => h(p) - range[n]),
              (p) => range[n + 1] - h(p),
            );
            piece(id, slab, 102, 0, 2.4, i, side, n);
          }
        }
      } else
        piece(
          id + "-" + j,
          pts,
          [28, 0, 9, 10, 42, 6][i],
          [-53, 0, 5, 8, 26, 33][i],
          [2.3, 0, 1, 1.5, 2.8, 0.9][i],
          i,
        );
    });
  });
  return function pose(t, c, wake) {
    for (const { obj, pivot, id, level, side, mat } of pieces) {
      obj.position.copy(pivot);
      const k = mat.uniforms.kind.value;
      if (k === 0) {
        const a = ease(2.97, 5, t);
        obj.visible = a > 0;
        obj.scale.setScalar((1.46 - 0.46 * a) * (1 + c.core * 1.28));
        obj.position.multiplyScalar(obj.scale.x);
        obj.position.z -= 90 * (1 - a);
        // Carry the two lower crescents out of view during the Core approach.
        if (pivot.y < -220) obj.position.y -= 160 * c.core;
      } else if (k <= 3) {
        const n = k === 1 ? level : k === 2 ? 0 : 3;
        const hit = hits[n];
        const wait = 1 - ease(hit - 1.01, hit, t);
        obj.visible = wait < 1;
        obj.scale.setScalar(ease(hit - 1.01, hit - 0.71, t));
        const sign = side || Math.sign(pivot.x);
        obj.position.x += sign * (540 + 90 * n) * wait;
        obj.position.y -= (n === 3 ? -100 : 245) * wait;
        obj.position.z += sign * wait * 257;
        obj.rotation.set(
          0.88 * wait,
          sign * 0.76 * wait,
          sign * (n % 2 ? -0.48 : 0.35) * wait,
        );
        mat.uniforms.fire.value =
          ease(hit - 1, hit, t) * (1 - ease(hit, hit + 1.96, t));
      } else obj.visible = c.birth > 0;
      if (wake) obj.visible = true;
    }
  };
}
