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
export function carving({ indexed = false, textured = true } = {}) {
  const position = [],
    color = [],
    uv = [];
  const indices = indexed ? [] : null;
  function point(p, tint) {
    position.push(p.x, p.y, p.z);
    color.push(tint.r, tint.g, tint.b);
    if (textured) uv.push(0.5 + p.x / 2.4, 0.5 + p.y / 1.6);
  }
  function tri(a, b, c, tint) {
    if (indices) {
      const i = position.length / 3;
      indices.push(i, i + 1, i + 2);
    }
    point(a, tint);
    point(b, tint);
    point(c, tint);
  }
  function quad(a, b, c, d, tint) {
    // Weld the diagonal within a hammered face. A neighboring bevel keeps
    // its own normals and color, so its crease stays sharp.
    if (indices) {
      const i = position.length / 3;
      indices.push(i, i + 1, i + 2, i + 2, i + 3, i);
      point(a, tint);
      point(b, tint);
      point(c, tint);
      point(d, tint);
      return;
    }
    tri(a, b, c, tint);
    tri(c, d, a, tint);
  }
  // Each section is [radius, height, stone color]. Rim displacement is
  // correlated across adjacent edges to leave clean incisions between bands.
  function lathe(profile, segments, map, start = 0, arc = TAU, ends = false) {
    const colors = profile.map(([, , tint]) =>
      tint?.isColor ? tint : new T.Color(tint),
    );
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
  function stem(a, b, r, s, tint, sides = 5, cap = 0) {
    const axis = b.clone().sub(a).normalize();
    const x = axis
      .clone()
      .cross(Math.abs(axis.z) > 0.9 ? vec(0, 1, 0) : vec(0, 0, 1))
      .normalize();
    const y = axis.clone().cross(x);
    const head = cap ? b.clone().addScaledVector(axis, cap) : null;
    let p, q;
    for (let i = 0; i <= sides; i++) {
      const angle = (TAU * i) / sides;
      const d = x
        .clone()
        .multiplyScalar(cos(angle))
        .addScaledVector(y, sin(angle));
      const u = a.clone().addScaledVector(d, r),
        v = b.clone().addScaledVector(d, s);
      if (i) {
        quad(p, u, v, q, tint);
        if (head) tri(q, v, head, tint);
      }
      p = u;
      q = v;
    }
  }
  function geometry() {
    const g = new T.BufferGeometry();
    g.setAttribute("position", new T.Float32BufferAttribute(position, 3));
    g.setAttribute("color", new T.Float32BufferAttribute(color, 3));
    if (textured) g.setAttribute("uv", new T.Float32BufferAttribute(uv, 2));
    if (indices) g.setIndex(indices);
    g.computeVertexNormals();
    return g;
  }
  const count = () => indices?.length ?? position.length / 3;
  return { quad, tri, lathe, stem, geometry, count };
}

export function add(
  parent,
  geometry,
  material,
  shadows = !!material.isShaderMaterial,
) {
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
  // Refill one lattice at consecutive powers of two. The non-power-of-two
  // 384px profile still ends on a 256-point lattice.
  const edge = 2 ** Math.floor(Math.log2(size));
  const samples = new Float32Array(edge * edge);
  for (let k = 4; k <= size; k *= 2) {
    for (let i = 0; i < k * k; i++) samples[i] = next() - 0.5;
    const a = (4 / k) ** 0.22;
    for (let row = 0; row < size; row++) {
      const y = (row * k) / size,
        v = y | 0,
        dy = y - v;
      const top = v * k,
        bottom = ((v + 1) & (k - 1)) * k;
      for (let col = 0; col < size; col++) {
        const x = (col * k) / size,
          u = x | 0,
          dx = x - u;
        const right = (u + 1) & (k - 1);
        field[row * size + col] +=
          a *
          ((1 - dy) *
            (samples[top + u] * (1 - dx) + samples[top + right] * dx) +
            dy *
              (samples[bottom + u] * (1 - dx) + samples[bottom + right] * dx));
      }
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
  const material = new T.MeshStandardMaterial({
    vertexColors: true,
    map: grain,
    bumpMap: grain,
    bumpScale: metal ? 0.043 : 0.18,
    roughnessMap: grain,
    roughness: metal ? 0.78 : 0.97,
    metalness: metal ? 0.61 : 0.03,
    side: T.DoubleSide,
  });
  if (metal) {
    // Dark pits in the grain should be rough, never little mirrors.
    // The same low-frequency stone field breaks up the bronze patina.
    material.onBeforeCompile = (shader) => {
      shader.fragmentShader = shader.fragmentShader
        .replace(
          "#include <roughnessmap_fragment>",
          `
        // A second, elongated section makes the tool marks cross the
        // broader stains. Reuse the stock roughness lookup for this.
        vec4 fileMarks = texture2D(roughnessMap,
          mat2(2.81, .38, -1.17, .97) * vRoughnessMapUv + .28);
        float oxide = smoothstep(.53, .78, sampledDiffuseColor.a
                                + .18 * (fileMarks.a - .5));
        float rub = smoothstep(.49, .91, fileMarks.g) * (1. - oxide);
        float pitting = 1. - smoothstep(.04,.34,sampledDiffuseColor.g);
        diffuseColor.rgb = mix(diffuseColor.rgb, vec3(.027, .106, .077),
                               oxide * (.32 + .48 * fileMarks.g));
        diffuseColor.rgb *= .87 + .38 * rub;
        float roughnessFactor = .56 + .17 * oxide + .12 * pitting - .19 * rub;
      `,
        )
        .replace(
          "#include <metalnessmap_fragment>",
          `
        #include <metalnessmap_fragment>
        metalnessFactor = mix(metalnessFactor + .16 * rub, .12, oxide);
      `,
        );
    };
  }
  return material;
}

export function prism(mesh, x, y, z, r, h, lean, tint, rank = 0, root = 0) {
  const color = new T.Color(tint);
  // Independent crystal axes refract the warm vein in different directions.
  const side = color.clone().multiplyScalar(0.54);
  const heel = vec(x - 0.07 * lean, y, z);
  for (let i = 0; i < 6; i++) {
    const base = (a, f) =>
      vec(x + r * cos(a) * f, y + root, z + r * sin(a) * f);
    const cut = (a) =>
      base(a, 0.76 + 0.094 * sin(2 * a + rank)).add(
        vec(lean * 0.58, (h - root) * (0.61 + 0.083 * cos(3 * a + rank)), 0),
      );
    const a = (TAU * i) / 6 + rank,
      b = a + TAU / 6;
    const c = color.clone().multiplyScalar(0.6 + 0.26 * cos(7 * a + rank));
    mesh.quad(base(a, 1), cut(a), cut(b), base(b, 1), c);
    // Close the crystal at its own socket. Pulling off-axis heels toward
    // the dial center produced long, unsupported triangles across the gap.
    if (root > 0) mesh.tri(base(b, 1), heel, base(a, 1), side);
    mesh.tri(
      cut(a),
      vec(x + lean, y + h, z - 0.09 * r),
      cut(b),
      i % 2 === 0 ? color : side,
    );
  }
}

// The two minerals share the scene's shadow map. Keep the uniform objects
// for the existing grain and animated values, cloning only Three's lights.
export function crystalMaterial({
  uniforms,
  vertexShader,
  fragmentShader,
  ...options
}) {
  return new T.ShaderMaterial({
    ...options,
    lights: true,
    uniforms: { ...T.UniformsUtils.clone(T.UniformsLib.lights), ...uniforms },
    vertexShader: `
      #include <common>
      #include <shadowmap_pars_vertex>
      varying vec3 facet, eye, stone;
      #ifdef USE_COLOR
        varying vec3 pigment;
      #endif
      ${vertexShader}
      void main() {
        vec4 worldPosition = modelMatrix * vec4(position, 1.);
        vec4 mvPosition = viewMatrix * worldPosition;
        vec3 transformedNormal = normalMatrix * normal;
        #include <shadowmap_vertex>
        stone = position;
        facet = normal;
        eye = (cameraPosition - worldPosition.xyz) * mat3(modelMatrix);
        #ifdef USE_COLOR
          pigment = color;
        #endif
        orientCrystal();
        gl_Position = projectionMatrix * mvPosition;
      }`,
    fragmentShader: `
      #include <common>
      #include <bsdfs>
      #include <lights_pars_begin>
      #include <shadowmap_pars_fragment>
      #include <shadowmask_pars_fragment>
      varying vec3 facet, eye, stone;
      ${fragmentShader}`,
  });
}

// Refract the eye through two crossing planes of inclusions. The outer
// facets reflect the canopy while the narrow internal vein carries energy.
export function mineral() {
  return crystalMaterial({
    vertexColors: true,
    side: T.DoubleSide,
    uniforms: {
      energy: { value: 0 },
      heat: { value: 0 },
      time: { value: 0 },
      fill: { value: 1 },
    },
    vertexShader: `
      varying vec3 viewNormal, viewEye;
      void orientCrystal(){
        viewNormal = normalMatrix * normal;
        viewEye = -(modelViewMatrix * vec4(position, 1.)).xyz;
      }
    `,
    fragmentShader: `
      uniform float energy, time, heat, fill;
      varying vec3 pigment, viewNormal, viewEye;
      void main(){
        float side = gl_FrontFacing ? 1. : -1.;
        vec3 n = normalize(facet) * side, v = normalize(eye);
        vec3 outer = normalize(viewNormal) * side;
        vec3 reflection = reflect(-normalize(viewEye), outer);
        float cosine = clamp(dot(v,n), 0., 1.);
        float rim = .044 + .77 * pow(1. - cosine, 4.);
        vec3 path = refract(-v,n,.636);
        float thickness = .055 + .117 * cosine;
        vec3 p = stone + path * thickness;
        vec3 q = stone + path * (.39 * thickness);
        float fold = .23 * sin(18.*p.x + 7.*p.z) + .1 * sin(27.*p.y);
        float band = abs(sin(dot(p, vec3(14.,4.,9.)) + fold));
        float fault = abs(sin(dot(q, vec3(11.,-7.,5.)) + .79 * band));
        float vein = 1. - smoothstep(.022, .084 + fwidth(fault), fault);
        float visible = getShadowMask();
        float sunlight = .45;
        vec3 key = normalize(vec3(-.5,.73,.38));
        #if NUM_DIR_LIGHTS > 0
          key = directionalLights[0].direction;
          sunlight = clamp(.22 * directionalLights[0].color.r, .045, 1.);
        #endif
        float bounce = .12 + .39 * sunlight;
        float direct = visible * sunlight;
        float backlight = abs(dot(outer, key));
        float flash = pow(max(0., dot(reflection, key)), 39.);
        vec3 dye = mix(pigment, vec3(.7,.047,.015), heat * .74);
        vec3 transmitted = exp(-thickness * (2.7 + 6. * (1. - dye)));
        vec3 c = dye * transmitted * (.72 + .53 * band);
        c *= bounce + direct * (.18 + .89 * backlight);
        float charged = step(1.9 * abs(stone.x), fill) * clamp(energy, 0., 1.);
        float pulse = .88 + .12 * sin(8. * q.y - .8 * time);
        c += dye * charged * (.16 + .44 * vein * pulse);
        c += sqrt(dye) * vein * (.086 + .145 * direct);
        // The sky boundary stays level in the world as the viewer tilts.
        float elevation = dot(reflection, viewMatrix[1].xyz);
        vec3 canopy = mix(vec3(.045,.063,.042), vec3(.42,.58,.65),
                          smoothstep(.1, .79, elevation));
        c = mix(c, canopy * (bounce + direct), rim);
        c += vec3(.79, .73, .54) * flash * direct;
        gl_FragColor = vec4(c,1.);
        #include <tonemapping_fragment>
        #include <colorspace_fragment>
      }
    `,
  });
}
