import * as T from "three";
import { ease, hits, mix } from "./choreography.mjs";

const add = {
  transparent: true,
  blending: T.AdditiveBlending,
  depthWrite: false,
};
function stream(parent, count, points, uniforms) {
  const geo = new T.BufferGeometry();
  const pos = new T.BufferAttribute(new Float32Array(count * 3), 3);
  const hue = new T.BufferAttribute(new Float32Array(count * 4), 4);
  geo.setAttribute("position", pos);
  geo.setAttribute("tint", hue);
  const mat = new T.ShaderMaterial({
    ...add,
    uniforms,
    vertexShader: `attribute vec4 tint;varying vec3 col;uniform float pixels;
 void main(){vec4 p=modelViewMatrix*vec4(position,1.);
 gl_Position=projectionMatrix*p;
 gl_PointSize=clamp(tint.a*pixels/max(140.,-p.z),1.,460.);
 col=tint.rgb*smoothstep(60.,185.,-p.z);}`,
    fragmentShader:
      "varying vec3 col; void main(){" +
      (points
        ? `
 vec2 uv=gl_PointCoord-.5;float d=length(uv);
 vec3 c=col*(1.78*exp(-d*d*221.)+.39*exp(-d*8.)+.43*exp(-length(uv*vec2(5.,100.))))*(1.-smoothstep(.38,.5,d));`
        : "vec3 c=col;") +
      "gl_FragColor=vec4(c,1.);}",
  });
  const obj = points ? new T.Points(geo, mat) : new T.LineSegments(geo, mat);
  obj.frustumCulled = false;
  parent.add(obj);
  let i = 0;
  return {
    push(x, y, z, size, k, warm = 0) {
      pos.setXYZ(i, x, y, z);
      hue.setXYZW(
        i++,
        k * (0.24 + 0.97 * warm),
        k * (0.78 - 0.34 * warm),
        k * (1.1 - 1.01 * warm),
        size,
      );
    },
    end() {
      geo.setDrawRange(0, i);
      i = 0;
      pos.needsUpdate = hue.needsUpdate = true;
    },
  };
}
export function field(stage, world, u) {
  let seed = 913;
  const rand = () =>
    (seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 4294967296;
  const stars = stream(world, 4200, true, u),
    dust = stream(stage, 8400, true, u);
  const wires = stream(stage, 34000, false, u);
  const data = Array.from({ length: 3900 }, () => [
    rand() - 0.5,
    rand() - 0.5,
    rand(),
    rand(),
    rand(),
    rand(),
  ]);
  const probes = data
    .slice(0, 100)
    .map(([x, y, z]) => [x * 2410, y * 1380, (z - 0.38) * 1470]);
  const pairs = [];
  probes.forEach((p, i) =>
    probes.slice(i + 1).forEach((q, j) => {
      if (Math.hypot(...q.map((v, n) => v - p[n])) < 445)
        pairs.push([i, j + i + 1]);
    }),
  );
  return function update(t, c, wake) {
    const { gather: g, forge: f, lift, birth: b, flash, core } = c;
    const cold = ease(0.34, 2.15, t),
      bind = ease(2.14, 4.32, t),
      settle = 1 - ease(8.48, 10.12, t);
    const flow = ease(1.52, 3.23, t) * settle;
    const theta = t * 0.52;
    const radius = 315 * (1 + core * 1.27);
    function orbit(a, d = 0, h = 0) {
      const r = radius + d;
      return [Math.cos(a) * r, Math.sin(a) * r - 17, h - 58];
    }
    for (let i = 0; i < data.length; i++) {
      const [x, y, z, j, k, q] = data[i];
      const power =
        (0.21 + 1.24 * j ** 5) *
        (0.74 + 0.26 * Math.sin(j * 17 + t * (0.23 + k)));
      const boost = cold * (1 + 2 * flash) * (0.98 - 0.14 * b);
      stars.push(
        x * 5800,
        y * 3200,
        -2300 + z * 3610,
        7 + 23 * k ** 3,
        boost * power,
        0.12 + 0.39 * q,
      );
      if (flow && i < 3300) {
        const a = j * 6.283 + theta + q * 0.37;
        const lane = (i % 4) - 1.5;
        const r =
          (1 - bind) * 550 +
          lane * (28 - 19 * lift) +
          x * 91 +
          47 * Math.sin(a * 2 + t + lane) * (0.94 - lift * 0.82);
        const h =
          y * 70 +
          Math.sin(a * 2.0 + t * 0.72 + lane * 0.72) * (126 - 102 * lift);
        dust.push(
          ...orbit(a, r, h),
          2 + 10 * z * z,
          (0.04 + 0.78 * k ** 4) * flow,
          Math.max(0, f - lift) * q * 0.68,
        );
      }
    }
    if (!wake) {
      const points = probes.map(([x, y, z], i) => {
        const dest = orbit(i * 2.4 + theta, (i % 5) * 8, 0);
        const a = ease(1.85 + data[i][3] * 0.83, 4.1 + data[i][3] * 0.47, t);
        const p = [
          mix(x, dest[0], a),
          mix(y + 18 * Math.sin(t + i), dest[1], a),
          mix(z, dest[2], a),
        ];
        const energy =
          ease(0.45 + data[i][2], 1.81 + data[i][2] * 0.5, t) * settle;
        dust.push(...p, 20 + data[i][4] * 23, energy * (1.23 - 0.9 * g));
        dust.push(...p, 125, energy * 0.17 * (1 - 0.8 * g));
        return p;
      });
      pairs.forEach(([i, j], k) => {
        const p = points[i],
          q = points[j],
          start = 1 + data[k][2] * 0.9;
        const a = ease(start, start + 0.75, t) * (1 - ease(2.24, 3.67, t));
        if (!a) return;
        const at = (v) => p.map((x, n) => mix(x, q[n], v));
        wires.push(...p, 1, a * 0.51);
        wires.push(...at(a), 1, a * 0.34);
        dust.push(...at((((t - start) * 0.82) % 1) * a), 16, 1.23 * a);
      });
    }
    // Ribbon bundles with common torsion, propagating crests and countercurrent.
    // Faint out-of-focus furnace motes blown diagonally across the lens.
    const draft = ease(4.42, 5.8, t) * (1 - ease(7.84, 9.36, t));
    if (draft)
      for (let i = 0; i < 700; i++) {
        const [x, y, z, j, k, q] = data[i];
        const life = (t * (0.32 + 0.3 * q) + z) % 1;
        const strength = Math.sin(life * Math.PI) ** 2;
        dust.push(
          x * 1550 + life * 146,
          -749 + life * 904 + y * 370,
          85 + k * 543,
          4 + j ** 6 * 45,
          draft * strength * (0.07 + q ** 3 * 0.48),
          1,
        );
      }
    if (flow || core) {
      for (let j = 0; j < 32; j++) {
        const lane = Math.floor(j / 8) - 1.5,
          offset = (j % 8) - 3.5;
        const steps = 300;
        for (let i = 0; i <= steps; i++) {
          const a = (i / steps) * Math.PI * 2;
          const wave = a * 2 + t * 0.72 + lane * 0.72;
          const dev = (1 - 0.85 * lift) * (1 - core);
          const r =
            (1 - bind) * 550 +
            lane * (28 - 19 * lift) +
            offset * (2 + 1.8 * Math.cos(wave)) +
            47 * Math.sin(a * 2 + t + lane) * dev;
          const h = (126 * Math.sin(wave) + offset * 6) * dev;
          const pos = orbit(a, r, h);
          const glint = Math.max(0, Math.cos(a - 1.56 * t - lane * 1.87)) ** 14;
          const w =
            Math.min(2.7, Math.max(1, u.pixels.value / 960)) *
            (flow * (0.16 + glint * 0.99) + core * 0.045) *
            (0.4 + 0.6 * Math.cos(offset * 0.46));
          wires.push(...pos, 1, w, (f - lift) * 0.25);
          if (i && i < steps) wires.push(...pos, 1, w, (f - lift) * 0.25);
        }
      }
    }
    // Hot scale thrown from the four welds, with a short shutter trail.
    hits.forEach((hit, n) => {
      const age = t - hit;
      if (age < -0.27 || age > 1.6) return;
      for (let i = 0; i < 300; i++) {
        const [x, y, z, j, k, q] = data[i + 300 * n];
        const dt = age + 0.055 - j * 0.21;
        if (dt < 0) continue;
        const pos = (a) => [
          x * (n === 3 ? 751 : 324) + x * k * 1330 * a,
          [-422, -319, -225, -154][n] + (z * 569 - 120) * a - 301 * a * a,
          24 + q * 112 + 320 * y * a,
        ];
        const energy = (1 - ease(0.01, 0.26 + q * 1.1, dt)) * (0.1 + 1.56 * z);
        dust.push(...pos(dt), 6 + 7 * q, energy, 1);
        wires.push(...pos(dt), 1, 0.86 * energy, 1);
        wires.push(...pos(Math.max(0, dt - 0.026)), 1, 0, 1);
      }
    });
    const unite = ease(6.65, 7.86, t) * (1 - ease(8.43, 9.02, t));
    if (unite)
      for (let i = 0; i < 1600; i++) {
        const [x, y, z, j, k, q] = data[i];
        const a = (j + t * 0.82) % 1;
        const hot = i % 2;
        const phase = 21 * a + 6 * x - 7 * t;
        const r = (hot ? 74 : 255) * (1 - a) ** 1.7 * (0.74 + k * 0.4);
        dust.push(
          r * Math.cos(phase),
          (hot ? -188 : 305) * (1 - a) + y * 11,
          r * Math.sin(phase) + 44,
          4 + 8 * q,
          unite * (0.16 + z ** 4),
          hot,
        );
      }
    const center =
      ease(0, 0.73, t) *
      (0.71 - 0.37 * ease(1.5, 2.6, t) + g * 0.4 + flash * 2);
    dust.push(0, 0, 45 * b, 24 + 99 * g + 95 * flash, center * 1.44, 0.12);
    dust.push(0, 0, 48 * b, 310 + 535 * g, center * 0.25);
    if (f) {
      dust.push(
        0,
        -178,
        52,
        345,
        (0.45 + c.heat + flash) * ease(6.48, 7.14, t),
        1,
      );
      dust.push(0, -412, 54, 166, 0.4 * ease(5.4, 5.73, t), 1);
    }
    if (flash > 0.002) {
      for (let i = 0; i < 650; i++) {
        const a = (i * 6.283) / 650;
        dust.push(
          ...orbit(a, (t - 8.85) * 850 + 11, 70),
          18,
          0.39 * flash,
          0.22,
        );
      }
    }
    dust.end();
    wires.end();
    stars.end();
  };
}
