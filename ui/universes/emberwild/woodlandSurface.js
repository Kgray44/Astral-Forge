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
  // Elongated cellular bark. Domain warping gives short forks, plates
  // and knots without repeating a series of parallel bands.
  const sites = Float32Array.from(
    { length: 12 * 4 * 2 },
    () => 0.1 + random() * 0.8,
  );
  function bark(x, y) {
    let a = 100,
      b = 100;
    const u = Math.floor(x),
      v = Math.floor(y);
    for (let j = v - 1; j <= v + 1; j++)
      for (let k = u - 1; k <= u + 1; k++) {
        const q = (((j + 8) % 4) * 12 + ((k + 24) % 12)) * 2;
        const dx = k + sites[q] - x,
          dy = j + sites[q + 1] - y;
        const d = dx * dx + dy * dy;
        if (d < a) {
          b = a;
          a = d;
        } else if (d < b) b = d;
      }
    return Math.min(1, (Math.sqrt(b) - Math.sqrt(a)) * 4.3);
  }
  const data = new Uint8ClampedArray(field.length * 4);
  for (let i = 0; i < field.length; i++) {
    const val = 146 + field[i] * 255 + 38 * (random() - 0.5);
    data[4 * i] = val;
    const x = i % size,
      y = Math.floor(i / size);
    const coarse = field[((y * 3) % size) * size + ((x * 2) % size)];
    const cross = field[((y * 2) % size) * size + ((x * 7) % size)];
    const edge = bark(
      (x / size) * 12 + 0.72 * field[i] + 0.25 * coarse,
      (y / size) * 4 + 0.39 * coarse,
    );
    data[4 * i + 1] = 130 + 249 * coarse;
    data[4 * i + 2] = 133 + 260 * cross;
    data[4 * i + 3] = 31 + 96 * edge + 131 * field[i] + 68 * cross + 0.18 * val;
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

// Static ambient occlusion in red, Sanctuary instrument contacts in green.
// Rasterize the actual footprints once and retain them across route changes.
// Only this small patch of the clearing needs a contact atlas.
export function contactMap(tier) {
  const size = [128, 256, 384, 512][tier];
  const pixels = new Uint8Array(size * size * 4).fill(255);
  const map = new T.DataTexture(pixels, size, size);
  map.magFilter = T.LinearFilter;
  map.minFilter = T.LinearMipmapLinearFilter;
  map.generateMipmaps = true;
  map.needsUpdate = true;
  function stamp(x, z, rx, rz, weight, channel = 0) {
    const cx = ((x + 10) * size) / 20;
    const cy = ((z + 8) * size) / 14;
    const w = (rx * size) / 20,
      h = (rz * size) / 14;
    for (
      let j = Math.max(1, Math.floor(cy - h));
      j <= Math.min(size - 2, cy + h);
      j++
    ) {
      const dy = (j + 0.5 - cy) / h;
      for (
        let i = Math.max(1, Math.floor(cx - w));
        i <= Math.min(size - 2, cx + w);
        i++
      ) {
        const dx = (i + 0.5 - cx) / w;
        const falloff = Math.max(0, 1 - dx * dx - dy * dy);
        const p = 4 * (j * size + i) + channel;
        pixels[p] = Math.min(
          pixels[p],
          Math.round(255 * (1 - weight * falloff * falloff)),
        );
      }
    }
  }
  return { map, stamp };
}

// The same vector drives the directional light and the canopy opening.
// Its east-west component reverses between the two banks.
export function woodlandSun(position, day, west) {
  return position.set((west - 0.5) * 18, 4 + day * 9, -4 + day * 2);
}

// Shared by the two banks and the surface of the stream. Both materials
// sample the same grain texture through this one opening in the branches.
export const canopyProjection = /* glsl */ `
  vec2 canopyUv(vec3 point, vec3 sunRay) {
    vec2 hit = point.xz + max(0., 6.5 - point.y) * sunRay.xz / sunRay.y;
    return mat2(.105,.052,-.052,.105) * hit + .26;
  }
`;

export function surface(uniforms, grain, type, budget, contacts, scan) {
  const plant = type === "fern" || type === "oak";
  const material = new T.MeshStandardMaterial({
    side: T.DoubleSide,
    vertexColors: true,
    roughness: plant ? 0.86 : 0.96,
    map: plant ? null : grain,
    aoMap: contacts?.map ?? null,
    normalMap: scan?.normal ?? null,
    normalScale: new T.Vector2(0.83, 0.83),
    bumpMap: plant || budget.textures === 0 || scan?.normal ? null : grain,
    bumpScale: scan
      ? type === "bark"
        ? 0.115
        : 0.063
      : type === "bark"
        ? 0.21
        : 0.09,
  });
  if (scan) material.albedo = scan.color;
  material.customProgramCacheKey = () =>
    plant
      ? "grove-foliage"
      : (scan ? "grove-scan-" : "grove-weathering-") + type;
  material.onBeforeCompile = (shader) => {
    Object.assign(shader.uniforms, uniforms);
    shader.uniforms.fluted = { value: type === "bark" ? 1 : 0 };
    if (scan) shader.uniforms.albedo = { value: scan.color };
    const varyings =
      /* glsl */ [
        "uniform float groveTime, breeze, rain, snow, autumn, day, fluted, socketShade, west, haze, warmth;",
        scan ? "uniform sampler2D albedo;" : "",
        plant ? "varying vec2 veinUv;" : "",
        "varying vec3 grovePos;",
        "uniform vec3 groveSun;",
        "varying float groveUp;",
      ].join("\n") + "\n";
    shader.vertexShader =
      varyings +
      shader.vertexShader.replace(
        "#include <begin_vertex>",
        /* glsl */ [
          "#include <begin_vertex>",
          plant ? "veinUv=uv;" : "",
          "vec4 p = vec4(position, 1.0);",
          "#ifdef USE_INSTANCING",
          "p = instanceMatrix * p;",
          "#endif",
          "grovePos = (modelMatrix * p).xyz;",
          "groveUp = dot(transformedNormal, viewMatrix[1].xyz) / max(length(transformedNormal),0.00001);",
          plant
            ? `
              // A slow gust travels across the clearing. Flexible tips
              // follow the higher frequency while the stem stays seated.
              float phase=dot(grovePos.xz,vec2(.88,.43));
              float gust=sin(groveTime*1.39+phase);
              float flutter=sin(groveTime*3.13+phase*2.61+grovePos.y*.97);
              float stiffness=max(0.,position.y);
              float flex=stiffness*(.017+.038*breeze);
              #ifdef USE_SHADOWMAP
                // Shadow maps are cached between updates. Keep projected
                // sway small enough to stay within the soft penumbra.
                flex*=.56;
              #endif
              transformed.x+=flex*(gust+flutter*.28*stiffness);
              transformed.z+=flex*(.39*gust-.26*flutter);
            `
            : "",
        ].join("\n"),
      );
    if (contacts) {
      shader.vertexShader = shader.vertexShader.replace(
        "#include <uv_vertex>",
        `
          #include <uv_vertex>
          vAoMapUv = (position.xz + vec2(10.0,8.0)) / vec2(20.0,14.0);
        `,
      );
    }
    if (plant) {
      shader.fragmentShader = shader.fragmentShader.replace(
        "#include <map_fragment>",
        `
        float midrib = abs(veinUv.x-.5);
        // Filter both axes so veins disappear cleanly at grazing angles.
        vec2 footprint=fwidth(veinUv);
        float visible=1.-smoothstep(.032,.159,max(footprint.x,footprint.y));
        float central=1.-smoothstep(.009,.029+footprint.x,midrib);
        float veins=abs(fract(veinUv.y*6.7-midrib*(1.27+2.2*midrib)
                          -veinUv.x*.48)-.5);
        float thin=1.-smoothstep(.019,.093+footprint.y,veins);
        float rim=smoothstep(.28,.46,midrib);
        float slope=4.*veinUv.y*(1.-veinUv.y);
        diffuseColor.rgb*=vec3(.81,.87,.83)+slope*vec3(.19,.16,.09);
        diffuseColor.rgb*=mix(vec3(1.),vec3(1.18,1.04,.76),veinUv.y);
        diffuseColor.rgb+=diffuseColor.g*vec3(.37,.29,.099)*
          (central+.48*thin+.28*rim)*visible;
      `,
      );
    }
    if (!plant) {
      // Derive the normal from the same filtered height used for color.
      // Screen differentials avoid offset texture lookups at oblique angles.
      shader.fragmentShader = shader.fragmentShader
        .replace(
          "#include <map_fragment>",
          /* glsl */ `
          vec4 grainSample = texture2D(map,vMapUv);
          float relief = mix(grainSample.r,grainSample.a,fluted);
          ${
            scan
              ? `
          vec3 scanColor=texture2D(albedo,vMapUv).rgb;
          relief = dot(scanColor,vec3(.28,.59,.13));
          vec3 tint = clamp(diffuseColor.rgb*7.1,vec3(.22),vec3(1.45));
          // Recover fine texture in the shade without lifting the entire scene.
          vec3 fleck = scanColor * (1.0 + .24*(grainSample.b-.5));
          diffuseColor.rgb=fleck * mix(vec3(.75),tint,.57) * mix(.91,1.18,grainSample.r);
          `
              : "diffuseColor.rgb *= mix(grainSample.r,relief*relief*1.54 + 0.075,fluted);"
          }
        `,
        )
        .replace(
          "#include <normal_fragment_maps>",
          /* glsl */ `
          #ifdef USE_NORMALMAP_TANGENTSPACE
            #include <normal_fragment_maps>
          #endif
          #ifdef USE_BUMPMAP
            normal = perturbNormalArb(-vViewPosition,normal,bumpScale*vec2(dFdx(relief),dFdy(relief)),faceDirection);
          #endif
        `,
        );
    }
    shader.fragmentShader =
      varyings +
      (plant ? "" : canopyProjection) +
      shader.fragmentShader
        .replace(
          "#include <fog_fragment>",
          /* glsl */ `
          #include <fog_fragment>
          #ifdef USE_FOG
            // Far trunks are shaded by the crowns above the clearing.
            // Keep them close to the canopy's value in warm, bright haze.
            float distanceShade=smoothstep(15.,38.,vFogDepth);
            vec3 shelter=vec3(.61,.66,.57)+.12*(spot-.5);
            // Direct color has already passed through ACES here. The
            // study target still holds linear light until the lens pass.
            float air = smoothstep(7.,28.,vFogDepth) * haze * (.21+.17*rain);
            vec3 skyLight = mix(vec3(.12,.18,.27),vec3(.59,.71,.74),day);
            skyLight = mix(skyLight, vec3(.83,.69,.47),warmth*.53);
            #ifndef TONE_MAPPING
              shelter = sRGBTransferEOTF(vec4(shelter, 1.)).rgb;
              skyLight = sRGBTransferEOTF(vec4(skyLight, 1.)).rgb;
            #endif
            gl_FragColor.rgb *= mix(vec3(1.), shelter, distanceShade);
            gl_FragColor.rgb = mix(gl_FragColor.rgb, skyLight, air);
          #endif
        `,
        )
        .replace(
          "#include <roughnessmap_fragment>",
          /* glsl */ [
            "#include <roughnessmap_fragment>",
            "float spot = 0.5 + 0.25*sin(grovePos.x*2.9 + grovePos.y + grovePos.z*3.3) + 0.25*sin(grovePos.y*1.23-grovePos.x*2.1+grovePos.z);",
            "float up = smoothstep(0.16,0.88,groveUp + 0.45*(spot-0.5));",
            plant
              ? "diffuseColor.rgb = mix(diffuseColor.rgb, diffuseColor.g * vec3(2.19,0.55+0.47*spot,0.21),autumn);"
              : // Secondary scale and lichen break up the tiled base grain.
                scan
                ? `
                  float grit = texture2D(map,vMapUv*.37+.18).r;
                  float damp = 1.-smoothstep(.24,2.48,grovePos.y);
                  // Concave bark holds dampness. Sloping rock drains while
                  // upward faces and sheltered cracks retain their moss.
                  float basin = 1.-smoothstep(.18,.68,grainSample.r);
                  float moisture = clamp(.36*damp+.34*basin+.27*up+.27*rain,0.,1.);
                  float wetBark = fluted*(.24+.76*moisture);
                  float moss=smoothstep(.50,.78,.36*grit+.14*spot+.12*up+.19*grainSample.g+.11*wetBark+.23*moisture);
                  float crevice = fluted*(1.-smoothstep(.28,.51,grainSample.a));
                  diffuseColor.rgb *= 1.-.32*crevice;
                  float clump = grainSample.b*.49 + .51*grit;
                  ${
                    type === "floor"
                      ? `
                    // The eroded cart path is exposed humus, not a blanket
                    // of the same pale lichen that grows on the ruin.
                    float corridor = 1.-smoothstep(.18,1.28,abs(grovePos.x+.45*sin(grovePos.z*1.7)+.4*(grit-.5)));
                    float humus = smoothstep(.21,.73,clump+.19*corridor-.26*moisture);
                    vec3 litter = vec3(.092,.057,.032) * (.42+.58*grit);
                    diffuseColor.rgb = mix(diffuseColor.rgb, litter, .36*humus);
                    moss *= (1.-.91*corridor) * (.35+.65*clump);
                    diffuseColor.rgb += vec3(.022,.035,.011) * moss * grainSample.b;
                  `
                      : `
                    float lichen = smoothstep(.62,.84,.35*grainSample.g+.28*clump+.25*grit+.16*up+.07*moisture);
                    diffuseColor.rgb += lichen*vec3(.043,.047,.026)*(1.-.67*fluted);
                  `
                  }
                  vec3 green = diffuseColor.rgb * vec3(.76,1.21,.65) + vec3(.017,.034,.009)*clump;
                  diffuseColor.rgb=mix(diffuseColor.rgb,green,moss*(1.-snow)*(1.-.21*autumn));
                  roughnessFactor = clamp(.83+.15*grit-.21*moisture+.15*moss,.48,1.);
                `
                : "float grit = texture2D(map, vMapUv * 0.39 + 0.18).r; diffuseColor.rgb *= 0.98 + 1.46*grit; diffuseColor.rgb = mix(diffuseColor.rgb, vec3(0.107,0.17,0.067) * grit, smoothstep(0.37,0.8,grit*spot + up*0.27 + 0.14*grainSample.g) * (1.0-autumn*0.57));",
            "diffuseColor.rgb *= 1.0 - 0.31*rain;",
            plant
              ? "diffuseColor.rgb *= mix(vec3(.46,.57,.69),vec3(1.35,1.22,.83),smoothstep(.26,.74,spot)*(.35+.65*day));"
              : `
              // Meet a common opening above the lower branches. A root
              // and the earth beneath it now see the same patch of sky
              // along one ray, even when the sun is low across the brook.
              vec2 veil = texture2D(map, canopyUv(grovePos, groveSun)).rg;
              float gap = dot(veil,vec2(0.62,0.38));
              float canopy = smoothstep(0.37,0.714,gap+0.14*(spot-0.5)+.11*(grainSample.g-.5));
              vec3 shade = vec3(0.51,0.598,0.70);
              vec3 patchLight = vec3(1.89,1.65,1.35);
              diffuseColor.rgb *= mix(shade,patchLight,canopy*(0.28+day*0.72)*(1.0-0.67*rain));
            `,
            "roughnessFactor = mix(roughnessFactor, .29+.18*spot, rain*(.54+.41*up));",
            "diffuseColor.rgb = mix(diffuseColor.rgb,vec3(0.72,0.79,0.89)*(0.65+0.34*spot),snow*up);",
            contacts
              ? `
              vec2 footprint = texture2D(aoMap,vAoMapUv).rg;
              diffuseColor.rgb *= mix(1.0,footprint.g,socketShade)*mix(0.26,1.0,footprint.r);
            `
              : "",
          ].join("\n"),
        )
        .replace(
          "#include <emissivemap_fragment>",
          /* glsl */ [
            "#include <emissivemap_fragment>",
            plant
              ? "float through=pow(max(0.,dot(normalize(grovePos-cameraPosition),normalize(groveSun))),4.); totalEmissiveRadiance += diffuseColor.rgb*vec3(1.16,1.,.55)*(.048+day*(.117+through*(.36+.23*rim+.21*up)))*(1.-.64*rain);"
              : "",
          ].join("\n"),
        );
  };
  return material;
}
