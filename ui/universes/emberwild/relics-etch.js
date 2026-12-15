import * as T from "three";

// A tool travels down these paths in order. The paths only determine timing.
// The font mask in the existing inscription still defines every actual glyph.
const strokes = [
  [
    [0.5, 0.04],
    [0.8, 0.14],
    [0.9, 0.5],
    [0.8, 0.86],
    [0.5, 0.96],
    [0.2, 0.86],
    [0.1, 0.5],
    [0.2, 0.14],
    [0.5, 0.04],
  ],
  [
    [0.14, 0.25],
    [0.52, 0.04],
    [0.52, 0.94],
    [0.12, 0.94],
    [0.88, 0.94],
  ],
  [
    [0.1, 0.22],
    [0.34, 0.05],
    [0.7, 0.06],
    [0.9, 0.25],
    [0.78, 0.44],
    [0.12, 0.93],
    [0.92, 0.93],
  ],
  [
    [0.1, 0.18],
    [0.4, 0.04],
    [0.76, 0.1],
    [0.84, 0.3],
    [0.69, 0.45],
    [0.38, 0.47],
    [0.74, 0.52],
    [0.92, 0.71],
    [0.7, 0.92],
    [0.35, 0.96],
    [0.07, 0.82],
  ],
  [
    [0.64, 0.04],
    [0.07, 0.66],
    [0.94, 0.66],
    [0.7, 0.66],
    [0.7, 0.04],
    [0.7, 0.96],
  ],
  [
    [0.88, 0.06],
    [0.2, 0.06],
    [0.18, 0.46],
    [0.51, 0.39],
    [0.8, 0.46],
    [0.9, 0.69],
    [0.8, 0.91],
    [0.45, 0.96],
    [0.1, 0.83],
  ],
  [
    [0.78, 0.04],
    [0.34, 0.21],
    [0.1, 0.56],
    [0.18, 0.85],
    [0.5, 0.98],
    [0.8, 0.88],
    [0.9, 0.66],
    [0.79, 0.48],
    [0.44, 0.4],
    [0.14, 0.52],
  ],
  [
    [0.07, 0.06],
    [0.93, 0.06],
    [0.31, 0.94],
  ],
  [
    [0.5, 0.47],
    [0.21, 0.35],
    [0.16, 0.15],
    [0.5, 0.03],
    [0.84, 0.15],
    [0.79, 0.35],
    [0.47, 0.51],
    [0.13, 0.63],
    [0.17, 0.88],
    [0.5, 0.97],
    [0.83, 0.88],
    [0.87, 0.63],
    [0.5, 0.47],
  ],
  [
    [0.17, 0.94],
    [0.65, 0.72],
    [0.9, 0.38],
    [0.78, 0.14],
    [0.48, 0.04],
    [0.17, 0.12],
    [0.11, 0.33],
    [0.25, 0.53],
    [0.56, 0.6],
    [0.88, 0.46],
  ],
];

// A scalar clock for every texel of each digit, shared by the entire scene.
// The 2D nearest-segment calculation runs once, never on a sensor update.
const W = 32,
  H = 48;
export function toolpaths() {
  const pixels = new Uint8Array(W * H * 10);
  strokes.forEach((path, digit) => {
    const segments = path.slice(1).map(([u, v], i) => {
      const [x, y] = path[i],
        dx = u - x,
        dy = v - y;
      return { x, y, dx, dy, sq: dx * dx + dy * dy };
    });
    for (let j = 0; j < H; j++)
      for (let i = 0; i < W; i++) {
        let best = Infinity,
          phase = 0;
        for (let k = 0; k < segments.length; k++) {
          const { x, y, dx, dy, sq } = segments[k];
          const a = i / (W - 1) - x,
            b = j / (H - 1) - y;
          const t = T.MathUtils.clamp((a * dx + b * dy) / sq, 0, 1);
          const dist = (a - dx * t) ** 2 + (b - dy * t) ** 2;
          if (dist < best) {
            best = dist;
            phase = (k + t) / segments.length;
          }
        }
        pixels[j * W * 10 + digit * W + i] = Math.round(255 * phase);
      }
  });
  const map = new T.DataTexture(pixels, W * 10, H, T.RedFormat);
  map.magFilter = map.minFilter = T.LinearFilter;
  map.needsUpdate = true;
  return map;
}

const header = `
uniform float chiselTime;
uniform vec4 letterBounds;
uniform float digits[20];
uniform sampler2D toolpaths;
`;
const engraving = `
  if (chiselTime < 1.0 && letterBounds.z > 0.) {
    float wall = clamp(abs(dFdx(cut))+abs(dFdy(cut)),0.,1.);
    vec2 local = (vEmissiveMapUv-letterBounds.xy) / letterBounds.zw;
    int slot = int(clamp(floor(local.x), 0., 19.));
    float numeral = digits[slot];
    if (local.x >= 0. && local.x < 20. && abs(local.y) < .53 && numeral >= 0.) {
      vec2 cell = vec2(fract(local.x),clamp(.5-local.y,0.,1.));
      vec2 sampleAt = (vec2(32.*numeral,0.)+cell*vec2(31.,47.)+.5)/vec2(320.,48.);
      float pathTime = texture2D(toolpaths,sampleAt).r;
      float phase = chiselTime*1.31 - .10 - .013*float(slot);
      float behind = phase-pathTime;
      float deep = smoothstep(-.025,.025,behind);
      float tip = 1.-smoothstep(.012,.078,abs(behind));
      // The entire number stays readable while the channel deepens. A raised
      // gold lip leads the chisel, and flecks of ore lift from the outer wall.
      diffuseColor.rgb += (1.-deep)*cut*vec3(.07,.051,.028);
      totalEmissiveRadiance *= mix(.55,1.,deep);
      totalEmissiveRadiance += vec3(2.8,1.23,.14) * tip * (cut*.92+wall*.6);
      vec2 dust = floor(cell*vec2(23.,38.)+vec2(0.,chiselTime*8.));
      float grain = fract(52.982*fract(dot(dust,vec2(.0671,.00584))));
      totalEmissiveRadiance += vec3(2.,1.15,.23)*smoothstep(.9,.99,grain)*tip*(1.-cut);
    }
  }
`;

// chiselTime=1 bypasses the work in the shader. The CPU controls a single
// finite stroke per publication, with no timer or new draw request.
export function chisel(material, paths) {
  const uniforms = {
    toolpaths: { value: paths },
    digits: { value: new Float32Array(20).fill(-1) },
    letterBounds: { value: new T.Vector4() },
    chiselTime: { value: 1 },
  };
  material.toolpaths = paths; // Included in the renderer's texture census and disposal.
  const prepare = material.onBeforeCompile;
  material.onBeforeCompile = (shader) => {
    prepare(shader);
    Object.assign(shader.uniforms, uniforms);
    shader.fragmentShader =
      header +
      shader.fragmentShader.replace(
        "#include <lights_physical_fragment>",
        engraving + "\n#include <lights_physical_fragment>",
      );
  };
  material.customProgramCacheKey = () => "emberwild-chisel-2";
  let last = "",
    identity = "",
    start = -Infinity;
  return (frame, row, box) => {
    const next = row?.reading ?? "";
    const source = row
      ? [
          row.id,
          row.metric.device,
          row.metric.source,
          row.metric.name,
          row.metric.unit,
          row.quality,
        ].join("|")
      : "";
    const live =
      row &&
      Number.isFinite(row.metric.value) &&
      ["Measured", "Derived", "Estimated"].includes(row.quality);
    const { digits, letterBounds, chiselTime } = uniforms;
    if (
      !live ||
      !frame.motion ||
      source !== identity ||
      frame.intensity === 0
    ) {
      start = -Infinity;
      digits.value.fill(-1);
    } else if (last !== next) {
      const shift = last.length - next.length;
      let changed = false;
      digits.value.fill(-1);
      for (let i = 0; i < Math.min(next.length, 20); i++) {
        if (next[i] !== last[i + shift] && /[0-9]/.test(next[i])) {
          digits.value[i] = Number(next[i]);
          changed = true;
        }
      }
      // A slow renderer can skip the entire cut between two frames. Show
      // the tool partway along its path on the first draw in that case.
      const offset = frame.dt >= 0.17 ? 0.145 : 0;
      start = changed ? frame.time - offset : -Infinity;
    }
    if (box) letterBounds.value.copy(box);
    chiselTime.value = T.MathUtils.clamp((frame.time - start) / 0.34, 0, 1);
    last = next;
    identity = source;
  };
}
