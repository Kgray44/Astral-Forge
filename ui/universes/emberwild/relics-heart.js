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

const brass = new T.Color(0xbd8140);
const gold = new T.Color(0xffdd93);
const at = (a, r, z) => vec(cos(a) * r, sin(a) * r, z);

// Bake stains, damp seams and a bleached lip into the existing stone colors.
// Project each face on its broadest plane. The shear faces of the broken
// rings and the near-vertical steps otherwise sample a single line of grain.
function weathered(batch, plinth = false) {
  const mesh = batch.geometry();
  const { position, color, normal, uv } = mesh.attributes;
  const moss = new T.Color(0x657337);
  const tint = new T.Color();
  for (let i = 0; i < position.count; i++) {
    const x = position.getX(i),
      y = position.getY(i),
      z = position.getZ(i);
    const nx = Math.abs(normal.getX(i)),
      ny = Math.abs(normal.getY(i));
    const nz = Math.abs(normal.getZ(i));
    const u = nz >= Math.max(nx, ny) ? x : nx > ny ? y : x;
    const v = nz >= Math.max(nx, ny) ? y : z;
    uv.setXY(i, 0.77 * u + 0.18 * v, 0.88 * v - 0.12 * u);
    const r = Math.hypot(x, y);
    const stain =
      0.44 * sin(4 * x + 5 * z + sin(7 * y)) +
      0.35 * cos(8 * y - 6 * x + 2 * z) +
      0.21 * sin(17 * x + 12 * y + 9 * z);
    const growth = T.MathUtils.smoothstep(stain, 0.18, 0.86);
    const edge = plinth
      ? Math.max(0, normal.getZ(i))
      : Math.abs((normal.getX(i) * x + normal.getY(i) * y) / r);
    const wet = plinth ? 1 - T.MathUtils.smoothstep(z, 0, 0.55) : 0;
    tint.fromBufferAttribute(color, i);
    tint.lerp(moss, growth * (plinth ? 0.69 : 0.39));
    tint.multiplyScalar((0.99 + 0.32 * edge - 0.31 * stain) * (1 - 0.45 * wet));
    color.setXYZ(i, tint.r, tint.g, tint.b);
  }
  return mesh;
}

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
    const chip = Math.max(0, 0.54 * sin(11 * a + r) + 0.46 * cos(39 * a + t));
    const d = r + t * (width - 0.027 * chip * chip) + 0.007 * sin(21 * a + t);
    return at(a, d, z + 0.008 * cos(13 * a) - 0.015 * chip * t * t);
  }
  for (let k = 1; k < breaks.length; k++) {
    const start = breaks[k - 1],
      arc = breaks[k] - start - (0.04 + 0.15 * next());
    const n = Math.max(2, Math.ceil(arc * (8 + detail * 4)));
    const endOffset = (next() - 0.5) * 0.064;
    const map = (a, t, z, j, i) => {
      // The same fracture crosses the stone, its copper binding and the
      // inlaid thread. Never push a chip through the next radial section.
      if (i === 0 || i === n) {
        const shear = endOffset * t + 0.012 * sin(9 * t + 19 * z + k);
        const limit = Math.min(0.033, (0.66 * arc) / n);
        a += T.MathUtils.clamp(shear, -limit, limit);
      }
      return radial(a, t, z);
    };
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
  add(group, weathered(stone), materials.rock, true);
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
    const scar =
      Math.max(
        0,
        0.54 * sin(7 * a) + 0.31 * cos(17 * a + z) + 0.25 * sin(31 * a - z * 3),
      ) ** 3;
    const chip =
      0.012 * sin(6 * a) + 0.014 * sin(13 * a + z * 3) - 0.075 * scar;
    const worn = Math.min(1, r * 2);
    return at(
      a,
      r + chip * worn,
      z + (0.009 * cos(9 * a + z) - 0.039 * scar) * worn,
    );
  };
  const profile = [
    [0.01, 1.14, 0],
    [0.44, 1.14, 0x3d3829],
    [0.47, 1.185, 0x8b6842],
    [0.88, 1.17, 0x605e4f],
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
      [0.489, 1.193, 0],
      [0.537, 1.19, 0x8f4814],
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
      turned(a, 0.535, 1.188),
      turned(a + 0.068, 0.648 + 0.072 * next(), 1.187),
      0.014,
      0.003,
      brass,
    );
  }
  for (const [shapes, mat] of [
    [stone, materials.rock],
    [bronze, materials.bronze],
    [seam, materials.fire],
  ]) {
    const geometry =
      shapes === stone ? weathered(stone, true) : shapes.geometry();
    add(parent, geometry, mat, true).rotation.x = -Math.PI / 2;
  }
  // Raking roots split the stairs. Ferns and lichen follow the wet side.
  const darkRoot = new T.Color(0x523524);
  for (let i = 0; i < 16; i++) {
    const a = next() * TAU;
    let p;
    for (let j = 0; j <= 13; j++) {
      const t = j / 13,
        b = a + 0.34 * t + 0.09 * sin(j * 1.4);
      const r = 0.622 + 0.047 * sin(j * 0.61 + a) + t * t * 1.58;
      const q = vec(
        r * cos(b),
        Math.max(-0.08, 0.79 - t * 1.06) + 0.043 * sin(j + a),
        r * sin(b),
      );
      if (p) moss.stem(p, q, 0.074 * (1.08 - t), 0.074 * (1 - t), darkRoot, 6);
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

// Seven joined courses replace the seven separate prisms. Welding the
// meridians lets a highlight cross them without a break. The bend and the
// shallow furrow on the front are part of the silhouette and shadow caster.
function kernel() {
  const courses = [
    [-0.691, 0.147],
    [-0.541, 0.268],
    [-0.304, 0.389],
    [-0.045, 0.424],
    [0.218, 0.377],
    [0.458, 0.268],
    [0.661, 0.136],
  ];
  const meridians = 12;
  const points = [-0.025, -0.841, 0.018],
    triangles = [];
  for (const [row, [y, r]] of courses.entries()) {
    const first = 1 + row * meridians;
    for (let j = 0; j < meridians; j++) {
      const a = (j * TAU) / meridians + 0.16 * y;
      const u = cos(a),
        v = sin(a);
      const fold = 1 - 0.14 * Math.exp(-22 * (u - 0.052) ** 2);
      const swell = r * (1 + 0.031 * sin(3 * a + 2 * y));
      points.push(
        0.053 * y + 0.025 * sin(5 * y) + swell * u,
        y + 0.027 * u * cos(4 * y),
        0.81 * swell * v * fold,
      );
      const i = first + j,
        next = first + ((j + 1) % meridians);
      if (!row) triangles.push(0, i, next);
      else
        triangles.push(
          i - meridians,
          i,
          next,
          next,
          next - meridians,
          i - meridians,
        );
    }
  }
  const tip = points.length / 3;
  points.push(0.052, 0.846, -0.029);
  for (let j = 0; j < meridians; j++)
    triangles.push(
      tip - meridians + j,
      tip,
      tip - meridians + ((j + 1) % meridians),
    );
  const geometry = new T.BufferGeometry();
  geometry.setAttribute("position", new T.Float32BufferAttribute(points, 3));
  geometry.setIndex(triangles);
  geometry.computeVertexNormals();
  return geometry;
}

// One front-surface pass. Follow a bent ray through an ellipsoidal proxy
// in object space so the suspended inclusions stay in the resin as it turns.
function amber(grain) {
  return new T.ShaderMaterial({
    uniforms: {
      strata: { value: grain },
      energy: { value: 0 },
      heat: { value: 0 },
      time: { value: 0 },
      daylight: { value: 1 },
      keyDirection: { value: vec(-6, 10, -4) },
    },
    vertexShader: `
      uniform vec3 keyDirection;
      varying vec3 stone, facet, eye, sunRay;
      void main(){
        vec4 world = modelMatrix * vec4(position, 1.);
        stone = position;
        facet = normal;
        // The mount has a uniform scale. Multiplying on the left takes
        // directions back to the kernel frame, up to normalization.
        eye = (cameraPosition - world.xyz) * mat3(modelMatrix);
        sunRay = keyDirection * mat3(modelMatrix);
        gl_Position = projectionMatrix * viewMatrix * world;
      }`,
    fragmentShader: `
      uniform sampler2D strata;
      uniform float energy, heat, time, daylight;
      varying vec3 stone, facet, eye, sunRay;

      // A sparse layer of trapped bubbles. Resolve the bright lower rim
      // over a pixel even as the whole seed recedes into the grove.
      vec2 bubbles(vec2 p) {
        vec2 cell = floor(p);
        vec3 seed = fract(vec3(cell.xyx) * vec3(.1031, .11369, .13787));
        seed += dot(seed, seed.yzx + 19.19);
        seed = fract((seed.xxy + seed.yzz) * seed.zyx);
        vec2 q = fract(p) - .5 + .54 * (seed.xy - .5);
        float radius = .045 + .076 * seed.y;
        float band = max(.012, .48 * length(fwidth(p)));
        float d = length(q);
        float inside = 1. - smoothstep(radius - band, radius + band, d);
        float edge = 1. - smoothstep(.004, .023 + band, abs(d - radius));
        float presence = smoothstep(.38, .8, seed.z) * min(1., radius / band);
        return presence * vec2(inside, edge * clamp(.32 - q.y / radius, 0., 1.));
      }

      void main() {
        vec3 n = normalize(facet), v = normalize(eye);
        vec3 ray = refract(-v, n, .649);
        vec3 invRadii = vec3(2.36, 1.20, 2.91);
        vec3 o = stone * invRadii, d = ray * invRadii;
        float chord = clamp(-2. * dot(o,d) / dot(d,d), .012, .96);
        vec3 middle = stone + ray * (.47 * chord);
        vec3 back = stone + ray * (.92 * chord);
        vec4 skin = texture2D(strata, .61 * stone.xy + vec2(.21,.87));
        vec4 resin = texture2D(strata, mat2(.52,.27,-.29,.46) * middle.xy + .47);
        vec4 grain = texture2D(strata, .88 * back.xy + .23 * back.z);
        vec2 air = bubbles((stone + ray * (.22 * chord)).xy * vec2(12., 10.));

        // Wavelength-dependent attenuation through the thicker shoulder.
        // A second stratum on the far wall bends around the bright embryo.
        float density = .77 + .48 * resin.a + .14 * grain.r;
        vec3 through = exp(-vec3(1.49, 4.19, 10.12) * chord * density);
        float fold = abs(resin.a - .46 + .11 * (grain.a - .5));
        float fleck = smoothstep(.70, .98, skin.r) * smoothstep(.6, .91, grain.r);
        float thread = 1. - smoothstep(.003, .016 + fwidth(fold), fold);
        float bark = smoothstep(.08,.21,grain.a) * smoothstep(.05,.38,resin.r);
        float glow = .45 + .61 * energy;
        vec3 sap = vec3(.26,.038,.003) * (.42 + .84 * resin.a);
        sap += through * vec3(1.2, .64, .19) * (.23 + .62 * grain.a);
        sap *= (.43 + .57 * bark) * (.66 + .36 * glow);
        sap += vec3(.94, .42, .044) * (thread * (.14 + .39 * resin.r) + .65 * fleck);

        // A folded vein runs through a warm, hazy body. The light travels
        // along the vein, leaving the geometry of the inclusions fixed.
        float axial = middle.x - .04 * middle.y + .024 * sin(7. * middle.y)
                    + .071 * (resin.a - .5);
        float pulse = .86 + .14 * sin(8. * middle.y - time * .8);
        vec2 core = vec2(4.32 * axial, 1.69 * middle.y);
        float cloud = exp(-1.32 * dot(core,core));
        float vein = exp(-37. * abs(axial)) * (1. - smoothstep(.35,.74,abs(middle.y)));
        sap += vec3(1., .42, .055) * cloud * glow * (.67 + resin.r);
        sap += vec3(1., .74, .24) * vein * pulse * (1.15 + 1.76 * glow);
        sap *= 1. - .76 * air.x;
        sap += vec3(1.1, .65, .21) * air.y;
        sap *= mix(vec3(1.), vec3(1.35,.235,.14), heat);

        // The high canopy and the darker mossy bank meet at a broken
        // horizon. Only the polished outer skin reflects the sharp sun.
        vec3 reflected = reflect(-v,n);
        float sky = smoothstep(.13, .66, reflected.y + .15 * (skin.a - .5));
        vec3 outside = mix(vec3(.026,.036,.018), vec3(.57,.76,.84), sky);
        float fresnel = .045 + .9 * pow(clamp(1. - dot(v,n), 0., 1.), 4.);
        float glint = max(0., dot(reflected, normalize(sunRay)));
        vec3 color = mix(sap, outside * (.28 + daylight), fresnel);
        color += vec3(1., .93, .72) * (.27 * pow(glint, 14.) + 3.7 * pow(glint, 120.))
               * (.14 + daylight);
        gl_FragColor = vec4(color, 1.);
        #include <tonemapping_fragment>
        #include <colorspace_fragment>
      }`,
  });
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
  const crown = carving();
  const resin = amber(materials.grain);
  // Curved tendrils clasp the flanks. Vary their lengths on the two sides
  // and follow the convex surface instead of passing through the seed.
  for (const side of [-1, 1]) {
    let previous = vec(0, -0.98, 0.063);
    for (let i = 1; i <= 17; i++) {
      const t = i / 17;
      const p = vec(
        side * 0.513 * sin(t * Math.PI) - 0.037 * sin(TAU * t),
        -0.98 + 1.97 * t,
        0.063 + 0.091 * sin(Math.PI * t),
      );
      crown.stem(previous, p, 0.051 * (1.23 - t), 0.051 * (1.17 - t), brass, 5);
      if (i === 3 || i === 6 || i === 10) {
        let joint = p;
        for (let j = 1; j <= 3; j++) {
          const f = j / 3;
          const tip = vec(
            p.x * (1 - f * (0.52 + 0.08 * side)),
            p.y + (0.13 + 0.08 * side) * f + 0.11 * f * f,
            p.z + (0.195 - 0.056 * Math.abs(p.y)) * sin(f * 1.66),
          );
          crown.stem(
            joint,
            tip,
            0.029 * (1.44 - f),
            0.029 * (1.11 - f),
            j === 1 ? brass : gold,
            4,
          );
          joint = tip;
        }
      }
      previous = p;
    }
  }
  const shard = add(root, kernel(), resin, true);
  shard.name = "Amber seed";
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
    resin.uniforms.time.value = t;
    resin.uniforms.energy.value = 0.33 + power;
    resin.uniforms.heat.value = warning ? 1 : 0;
    resin.uniforms.daylight.value =
      weather.sun * (1 - 0.73 * (weather.rain ?? 0));
    resin.uniforms.keyDirection.value.set(
      ((weather.west ?? 0.5) - 0.5) * 18,
      4 + weather.sun * 9,
      -4 + weather.sun * 2,
    );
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
