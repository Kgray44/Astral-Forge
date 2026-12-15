import * as T from "three";

export const TAU = 2 * Math.PI;
export const { sin, cos } = Math;
export const vec = (x, y, z) => new T.Vector3(x, y, z);

export function random(seed) {
  return () =>
    (seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 4294967296;
}

// Pack all chips, bindings and facets of one finish into a single draw.
// Coordinates use +Z for the face. A turn through -pi/2 makes it a plinth.
export function carving() {
  const position = [],
    color = [],
    uv = [];
  function point(p, tint) {
    position.push(...p);
    color.push(tint.r, tint.g, tint.b);
    uv.push(0.5 + p.x / 2.4, 0.5 + p.y / 1.6);
  }
  function tri(a, b, c, tint) {
    point(a, tint);
    point(b, tint);
    point(c, tint);
  }
  function quad(a, b, c, d, tint) {
    tri(a, b, c, tint);
    tri(c, d, a, tint);
  }
  // Each section is [radius, height, stone color]. Rim displacement is
  // correlated across adjacent edges to leave clean incisions between bands.
  function lathe(profile, segments, map, start = 0, arc = TAU, ends = false) {
    const colors = profile.map(([, , tint]) => new T.Color(tint));
    let prev;
    for (let i = 0; i <= segments; i++) {
      const a = start + (arc * i) / segments;
      const rim = profile.map(([radius, height], j) =>
        map(a, radius, height, j, i),
      );
      if (prev) {
        for (let j = 1; j < rim.length; j++) {
          quad(prev[j - 1], prev[j], rim[j], rim[j - 1], colors[j]);
        }
      }
      if (ends && (i === 0 || i === segments)) {
        const cap = i ? [...rim].reverse() : rim;
        for (let j = 1; j < cap.length - 1; j++)
          tri(cap[0], cap[j], cap[j + 1], colors[2]);
      }
      prev = rim;
    }
  }
  // Tapered stem with faceted bark, also used for pins and bronze filaments.
  function stem(a, b, r, s, tint, sides = 5) {
    const axis = b.clone().sub(a).normalize();
    const x = axis
      .clone()
      .cross(Math.abs(axis.z) > 0.9 ? vec(0, 1, 0) : vec(0, 0, 1))
      .normalize();
    const y = axis.clone().cross(x);
    let p, q;
    for (let i = 0; i <= sides; i++) {
      const angle = (TAU * i) / sides;
      const d = x
        .clone()
        .multiplyScalar(cos(angle))
        .addScaledVector(y, sin(angle));
      const u = a.clone().addScaledVector(d, r),
        v = b.clone().addScaledVector(d, s);
      if (i) quad(p, u, v, q, tint);
      p = u;
      q = v;
    }
  }
  function geometry() {
    const g = new T.BufferGeometry();
    for (const [k, v, n] of [
      ["position", position, 3],
      ["color", color, 3],
      ["uv", uv, 2],
    ])
      g.setAttribute(k, new T.Float32BufferAttribute(v, n));
    g.computeVertexNormals();
    return g;
  }
  return { quad, tri, lathe, stem, geometry };
}

export function add(parent, geometry, material, shadows = false) {
  const mesh = new T.Mesh(geometry, material);
  mesh.receiveShadow = true;
  mesh.castShadow = shadows;
  parent.add(mesh);
  return mesh;
}

// Keep a smooth section through the rock before the high-frequency pores
// accumulate. Opaque instrument surfaces use the spare alpha for this field.
export function granite(size, strata = false) {
  const field = new Float32Array(size * size);
  const px = new Uint8ClampedArray(field.length * 4);
  const next = random(417);
  for (let k = 4; k <= size; k *= 2) {
    const samples = Float32Array.from({ length: k * k }, () => next() - 0.5);
    const at = (x, y) => samples[(x % k) + (y % k) * k];
    const a = (4 / k) ** 0.22;
    for (let i = 0; i < field.length; i++) {
      const x = ((i % size) * k) / size,
        y = (Math.floor(i / size) * k) / size;
      const u = x | 0,
        v = y | 0,
        dx = x - u,
        dy = y - v;
      field[i] +=
        a *
        ((1 - dy) * (at(u, v) * (1 - dx) + at(u + 1, v) * dx) +
          dy * (at(u, v + 1) * (1 - dx) + at(u + 1, v + 1) * dx));
    }
    if (strata && k === 16)
      for (let i = 0; i < field.length; i++)
        px[i * 4 + 3] = 128 + 113 * field[i];
  }
  for (let i = 0; i < field.length; i++) {
    const h = field[i],
      vein = Math.abs(h) < 0.022;
    const v = 167 + 156 * h + 101 * (next() - 0.5) - (vein ? 103 : 0);
    px[i * 4] = v;
    px[i * 4 + 1] = v * 1.03;
    px[i * 4 + 2] = v + (vein ? 9 : 0);
    if (!strata) px[i * 4 + 3] = 255;
  }
  const texture = new T.DataTexture(new Uint8Array(px.buffer), size, size);
  texture.wrapS = texture.wrapT = T.RepeatWrapping;
  texture.generateMipmaps = true;
  texture.magFilter = T.LinearFilter;
  texture.minFilter = T.LinearMipmapLinearFilter;
  texture.needsUpdate = true;
  return texture;
}
export function finish(grain, metal = false) {
  return new T.MeshStandardMaterial({
    vertexColors: true,
    map: grain,
    bumpMap: grain,
    bumpScale: metal ? 0.07 : 0.18,
    roughnessMap: grain,
    roughness: metal ? 0.62 : 0.97,
    metalness: metal ? 0.75 : 0.03,
    side: T.DoubleSide,
  });
}

export function prism(mesh, x, y, z, r, h, lean, tint, rank = 0, root = 0) {
  const color = new T.Color(tint);
  // Independent crystal axes refract the warm vein in different directions.
  const side = color.clone().multiplyScalar(0.35);
  for (let i = 0; i < 6; i++) {
    const base = (a, f) =>
      vec(x + r * cos(a) * f, y + root, z + r * sin(a) * f);
    const cut = (a) =>
      base(a, 0.82).add(
        vec(lean * 0.55, (h - root) * (0.54 + 0.16 * cos(3 * a + rank)), 0),
      );
    const a = (TAU * i) / 6 + rank,
      b = a + TAU / 6;
    const c = color.clone().multiplyScalar(0.55 + 0.35 * cos(7 * a + rank));
    mesh.quad(base(a, 1), cut(a), cut(b), base(b, 1), c);
    if (root > 0) mesh.tri(base(b, 1), vec(x * 0.27, y, z), base(a, 1), c);
    mesh.tri(
      cut(a),
      vec(x + lean, y + h, z - 0.09 * r),
      cut(b),
      i % 2 === 0 ? color : side,
    );
  }
}

// Polished facets have a second, offset internal caustic under the skin.
// This is an opaque crystal approximation with no full-scene transmission pass.
export function mineral(gold = false) {
  return new T.ShaderMaterial({
    vertexColors: true,
    side: T.DoubleSide,
    uniforms: {
      energy: { value: 0 },
      heat: { value: 0 },
      time: { value: 0 },
      heart: { value: gold ? 1 : 0 },
      fill: { value: 1 },
    },
    vertexShader: `
      varying vec3 facet, eye, stone, pigment;
      void main(){
        vec4 view = modelViewMatrix*vec4(position,1.);
        facet = normalMatrix*normal;
        eye = -view.xyz;
        stone = position;
        pigment = color;
        gl_Position = projectionMatrix*view;
      }
    `,
    fragmentShader: `
      uniform float energy, time, heart, heat, fill;
      varying vec3 facet, eye, stone, pigment;
      void main(){
        vec3 n = normalize(facet)*(gl_FrontFacing ? 1. : -1.);
        vec3 e = normalize(eye);
        float edge = pow(max(0.,1.-abs(dot(e,n))),3.);
        vec3 p = stone + refract(-e,n,.62)*.14;
        float fracture = p.x + .16*p.y + .08*abs(sin(7.*p.y+6.*p.z)) + .023*sin(23.*p.y+53.*p.z);
        float band = abs(sin(31.*fracture + .1*sin(time*.32)));
        float crack = 1.-smoothstep(.018,.157,band);
        float vein = smoothstep(.13,.23,band)*(.6 + .4*abs(sin(79.*fracture)));
        float ember = exp(-25.*abs(p.x + .025*sin(9.*p.y))) * heart;
        float flash = pow(max(0.,dot(reflect(-e,n),normalize(vec3(-.6,.7,.5)))),49.);
        float activeLight = step(abs(stone.x)*1.9,fill);
        float ridge = .48 + .52*abs(dot(n,normalize(vec3(-.7,.15,1.))));
        vec3 c = mix(pigment,vec3(1.,.044,.013),heat*.71);
        c *= (.17 + activeLight*(.21 + .92*energy) + .47*edge) * ridge * (.48+.7*vein);
        c += vec3(.95,.93,.7)*flash*.74;
        c += vec3(1.,.36,.038)*ember*(1.2+energy*1.9);
        c += mix(pigment,vec3(1.,.32,.026),heart)*crack*(.3+energy*.63);
        c += vec3(1.,.55,.12)*edge*heart*.23;
        gl_FragColor = vec4(c,1.);
        #include <tonemapping_fragment>
        #include <colorspace_fragment>
      }
    `,
  });
}
