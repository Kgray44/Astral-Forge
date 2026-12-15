import * as T from "three";

// Periodic fractal height field shared by rock, loam, timber and the river.
// No image requests, no allocations on a weather change.
export function grainMap(tier, random) {
  const size = [128, 256, 512, 512][tier];
  const field = new Float32Array(size * size);
  for (let step = size >> 2, gain = 0.48; step; step >>= 1, gain *= 0.79) {
    const n = size / step;
    const cells = Float32Array.from({ length: n * n }, () => random() - 0.5);
    for (let y = 0, i = 0; y < size; y++) {
      const a = Math.floor(y / step) * n,
        b = (a + n) % cells.length;
      const v = (y % step) / step;
      for (let x = 0; x < size; x++) {
        const l = Math.floor(x / step),
          r = (l + 1) % n;
        const u = (x % step) / step;
        field[i++] +=
          gain *
          ((1 - v) * (cells[a + l] * (1 - u) + cells[a + r] * u) +
            v * (cells[b + l] * (1 - u) + cells[b + r] * u));
      }
    }
  }
  const data = new Uint8ClampedArray(field.length * 4);
  for (let i = 0; i < field.length; i++) {
    const val = 146 + field[i] * 255 + 38 * (random() - 0.5);
    data[4 * i] = val;
    data[4 * i + 1] = val;
    data[4 * i + 2] = val;
    // Reserve the fourth channel for ridged bark. Two offset families of
    // longitudinal cracks meet and diverge as they wrap around the limb.
    const x = ((i % size) / size) * Math.PI * 2;
    const y = (Math.floor(i / size) / size) * Math.PI * 2;
    const warp =
      0.78 * Math.sin(x * 2 + 1.4 * Math.sin(y)) +
      0.27 * Math.sin(5 * x + 2 * y);
    const crevices = Math.abs(Math.sin(5 * x + warp + field[i] * 0.72));
    const grain = Math.abs(Math.sin(12 * x - 1.42 * warp + 1.25 * field[i]));
    data[4 * i + 3] = 8 + 172 * crevices + 62 * grain + 93 * field[i];
  }
  const map = new T.DataTexture(new Uint8Array(data.buffer), size, size);
  map.generateMipmaps = true;
  map.minFilter = T.LinearMipmapLinearFilter;
  map.magFilter = T.LinearFilter;
  map.wrapS = map.wrapT = T.RepeatWrapping;
  map.anisotropy = tier > 1 ? 4 : 2;
  map.needsUpdate = true;
  return map;
}

// The cutout depicts one spray from an oak. It is repeated at different
// inclinations along the branches, with depth testing and no alpha sorting.
export function oakSpray(
  tier,
  rand,
  canvas = document.createElement("canvas"),
) {
  canvas.width = canvas.height = [256, 512, 512, 1024][tier];
  const ctx = canvas.getContext("2d");
  ctx.scale(canvas.width / 512, canvas.height / 512);
  ctx.lineCap = "round";
  function leaves(x, y, length, angle) {
    ctx.save();
    ctx.translate(x, y);
    ctx.rotate(angle);
    ctx.beginPath();
    ctx.moveTo(0, 0);
    ctx.quadraticCurveTo(-length * 0.33, -length * 0.4, 0, -length);
    ctx.quadraticCurveTo(length * 0.44, -length * 0.57, 0, 0);
    const tone = Math.round(95 + 160 * rand());
    ctx.fillStyle = "rgb(" + tone + "," + tone + "," + tone + ")";
    ctx.fill();
    if (tier > 0) {
      ctx.strokeStyle = "#dce7af";
      ctx.lineWidth = 0.7;
      ctx.beginPath();
      ctx.moveTo(0, 0);
      ctx.lineTo(0, -length * 0.8);
      ctx.stroke();
    }
    ctx.restore();
  }
  function limb(x, y, length, angle, depth) {
    const sx = Math.sin(angle) * length,
      sy = -Math.cos(angle) * length;
    ctx.beginPath();
    ctx.moveTo(x, y);
    ctx.quadraticCurveTo(x + sx * 0.57 + 7, y + sy * 0.45, x + sx, y + sy);
    ctx.strokeStyle = "#5e523d";
    ctx.lineWidth = 0.9 + depth * depth * 0.23;
    ctx.stroke();
    if (depth) {
      limb(
        x + sx,
        y + sy,
        length * 0.75,
        angle + rand() * 0.4 - 0.2,
        depth - 1,
      );
      for (const s of [-1, 1]) {
        const reach = 0.32 + rand() * 0.49;
        limb(
          x + sx * reach,
          y + sy * reach,
          length * 0.74,
          angle + s * (0.53 + rand() * 0.51),
          depth - 1,
        );
      }
    } else {
      for (let i = 0; i < 21; i++) {
        const t = rand();
        leaves(
          x + t * sx,
          y + t * sy,
          11 + rand() * 19,
          angle + (i % 2 ? -1 : 1) * (0.36 + 1.26 * rand()),
        );
      }
    }
  }
  limb(256, 512, 142, 0.05, 4);
  const map = new T.CanvasTexture(canvas);
  map.colorSpace = T.SRGBColorSpace;
  map.anisotropy = 2;
  return map;
}

export function surface(uniforms, grain, type, budget, leaves) {
  const plant = type === "fern" || type === "oak";
  const material = new T.MeshStandardMaterial({
    side: T.DoubleSide,
    vertexColors: true,
    roughness: plant ? 0.77 : 0.96,
    map: plant ? (leaves ?? null) : grain,
    bumpMap: plant || budget.textures === 0 ? null : grain,
    bumpScale: type === "bark" ? 1.43 : 0.98,
    alphaTest: leaves ? 0.33 : 0,
  });
  material.customProgramCacheKey = () =>
    plant ? "grove-foliage" : "grove-weathering";
  material.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, uniforms);
    shader.uniforms.fluted = { value: type === "bark" ? 1 : 0 };
    const varyings =
      /* glsl */ [
        "uniform float groveTime, breeze, rain, snow, autumn, day, fluted;",
        "varying vec3 grovePos;",
        "varying float groveUp;",
      ].join("\n") + "\n";
    shader.vertexShader =
      varyings +
      shader.vertexShader.replace(
        "#include <begin_vertex>",
        /* glsl */ [
          "#include <begin_vertex>",
          "vec4 p = vec4(position, 1.0);",
          "#ifdef USE_INSTANCING",
          "p = instanceMatrix * p;",
          "#endif",
          "grovePos = (modelMatrix * p).xyz;",
          "groveUp = dot(transformedNormal, viewMatrix[1].xyz) / max(length(transformedNormal),0.00001);",
          plant
            ? "transformed.x += sin(1.8*groveTime + 1.27*grovePos.x + 0.72*grovePos.z) * (0.026 + 0.058 * breeze) * max(0.0,position.y);"
            : "",
        ].join("\n"),
      );
    if (!plant) {
      // Derive the normal from the same filtered height used for color.
      // Screen differentials avoid offset texture lookups at oblique angles.
      shader.fragmentShader = shader.fragmentShader
        .replace(
          "#include <map_fragment>",
          /* glsl */ `
          vec4 grainSample = texture2D(map,vMapUv);
          float relief = mix(grainSample.r,grainSample.a,fluted);
          diffuseColor.rgb *= mix(grainSample.r,relief*relief*1.4 + 0.09,fluted);
        `,
        )
        .replace(
          "#include <normal_fragment_maps>",
          /* glsl */ `
          #ifdef USE_BUMPMAP
            normal = perturbNormalArb(-vViewPosition,normal,bumpScale*vec2(dFdx(relief),dFdy(relief)),faceDirection);
          #endif
        `,
        );
    }
    shader.fragmentShader =
      varyings +
      shader.fragmentShader
        .replace(
          "#include <roughnessmap_fragment>",
          /* glsl */ [
            "#include <roughnessmap_fragment>",
            "float spot = 0.5 + 0.25*sin(grovePos.x*2.9 + grovePos.y + grovePos.z*3.3) + 0.25*sin(grovePos.y*1.23-grovePos.x*2.1+grovePos.z);",
            "float up = smoothstep(0.16,0.88,groveUp + 0.45*(spot-0.5));",
            plant
              ? "diffuseColor.rgb = mix(diffuseColor.rgb, diffuseColor.g * vec3(2.75,0.48+0.61*spot,0.13),autumn);"
              : // Secondary scale and lichen break up the tiled base grain.
                "float grit = texture2D(map, vMapUv * 0.39 + 0.18).r; diffuseColor.rgb *= 0.98 + 1.46*grit; diffuseColor.rgb = mix(diffuseColor.rgb, vec3(0.135,0.20,0.042) * grit, smoothstep(0.41,0.96,grit*spot + up*0.32) * (1.0-autumn*0.57));",
            "diffuseColor.rgb *= 1.0 - 0.31*rain;",
            plant
              ? "diffuseColor.rgb *= mix(0.56, 1.45, smoothstep(0.26,0.74,spot));"
              : `
              vec2 projected = grovePos.xz + vec2(0.72,0.37)*grovePos.y;
              float gap = texture2D(map,projected*0.19+0.26).r;
              float canopy = smoothstep(0.46,0.71,gap+0.19*(spot-0.5));
              vec3 shade = vec3(0.38,0.56,0.68);
              vec3 patchLight = vec3(2.06,1.78,1.19);
              diffuseColor.rgb *= mix(shade,patchLight,canopy*(0.28+day*0.72)*(1.0-0.67*rain));
            `,
            "roughnessFactor = mix(roughnessFactor, 0.18+spot*0.18, rain);",
            "diffuseColor.rgb = mix(diffuseColor.rgb,vec3(0.72,0.79,0.89)*(0.65+0.34*spot),snow*up);",
          ].join("\n"),
        )
        .replace(
          "#include <emissivemap_fragment>",
          /* glsl */ [
            "#include <emissivemap_fragment>",
            plant
              ? "totalEmissiveRadiance += diffuseColor.rgb*(0.045 + day*0.33) * (1.0-0.45*rain);"
              : "",
          ].join("\n"),
        );
  };
  return material;
}
