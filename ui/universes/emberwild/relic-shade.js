import * as T from "three";
import { canopyProjection } from "./woodlandSurface.js";

// Project the actual mounting onto the opening also used by soil and water.
// The projection is affine below the canopy. Interpolate it across the face
// so a camera move needs no per-fragment world position reconstruction.
export function underBranches(material, canopy) {
  if (!canopy) return;
  const prepare = material.onBeforeCompile;
  const key = material.customProgramCacheKey();
  const crystal = material.isShaderMaterial;
  material.customProgramCacheKey = () => key + "/sunbreak";
  material.onBeforeCompile = function (shader, renderer) {
    prepare.call(this, shader, renderer);
    Object.assign(shader.uniforms, canopy);
    const anchor = crystal ? "#include <shadowmap_vertex>" : "#include <project_vertex>";
    const world = crystal
      ? "worldPosition.xyz"
      : "(modelMatrix * vec4(transformed, 1.)).xyz";
    shader.vertexShader =
      "varying vec2 leafUv;\nuniform vec3 groveSun;\n" +
      canopyProjection +
      shader.vertexShader.replace(
        anchor,
        anchor + "\nleafUv = canopyUv(" + world + ", groveSun);",
      );
    const sky = `
      varying vec2 leafUv;
      uniform sampler2D leafCover;
      uniform float skyDay, skyRain;
      float clearingLight() {
        vec2 veil = texture2D(leafCover, leafUv).rg;
        float gap = smoothstep(.37,.714,dot(veil,vec2(.62,.38)));
        return (gap - .59) * skyDay * (1. - .82 * skyRain);
      }
    `;
    // Let transmitted sunlight and glints vary across the inclusions. Keep
    // the internal glow, reading guide and moving cut independent of shade.
    shader.fragmentShader = sky + (crystal
      ? shader.fragmentShader.replace(
          "getShadowMask()",
          "(getShadowMask() * (1. + .78 * clearingLight()))",
        )
      : shader.fragmentShader.replace(
          "#include <lights_fragment_end>",
          `
          #include <lights_fragment_end>
          vec3 mottling = clearingLight() * vec3(.78,.57,.36);
          reflectedLight.directDiffuse *= 1. + mottling;
          reflectedLight.directSpecular *= 1. + mottling;
          reflectedLight.indirectDiffuse *= 1. + .31 * mottling;
          reflectedLight.indirectSpecular *= 1. + .31 * mottling;
        `,
        ));
  };
}

// A filtered shadow map handles direct sun. For the much broader opening
// in the canopy, approximate each casting by an occluding disc. Evaluate
// at the actual receiving vertices, including sloped earth and the cups
// under the instruments. No shadow quads, depth bias or extra draw pass.
const visibility = `
  canopyVisibility = 1.;
  if (casters > 0) {
    vec3 site = (modelMatrix * vec4(transformed, 1.)).xyz;
    for (int i = 0; i < 8; ++i) {
      if (i >= casters) break;
      vec4 disc = shadeStones[i];
      float fall = disc.y - site.y;
      if (fall <= .04) continue;
      vec2 shadow = site.xz - disc.xz - fall * shadeDrift;
      float width = disc.w + .23 * fall;
      float r2 = dot(shadow, shadow) / (width * width);
      float soft = 1. - smoothstep(.04, 1.45, r2);
      float weight = smoothstep(.04, .52, fall) / (1. + .22 * fall * fall);
      canopyVisibility = min(canopyVisibility, 1. - .79 * soft * weight);
    }
  }
`;

export function createRelicShade() {
  const discs = Array.from({ length: 8 }, () => new T.Vector4());
  const drift = new T.Vector2();
  const shared = {
    shadeStones: { value: discs },
    shadeDrift: { value: drift },
    casters: { value: 0 },
  };
  return {
    begin(weather) {
      shared.casters.value = 0;
      // A diffuse canopy is mostly overhead. The bright side migrates
      // across the clearing during the day and softens in the rain.
      const sun = weather.sun * (1 - 0.65 * weather.rain);
      drift.set((0.5 - (weather.west ?? 0.5)) * sun * 0.46, 0.09 + 0.08 * sun);
    },
    place(group) {
      if (!group.visible || shared.casters.value >= discs.length) return;
      group.updateWorldMatrix(true, false);
      const m = group.matrixWorld.elements;
      const radius = 0.79 * Math.hypot(m[0], m[1], m[2]);
      if (radius > 0 && m[13] > 0)
        discs[shared.casters.value++].set(m[12], m[13], m[14], radius);
    },
    receive(material) {
      const prepare = material.onBeforeCompile;
      const key = material.customProgramCacheKey();
      material.customProgramCacheKey = () => key + "/canopy-occlusion";
      material.onBeforeCompile = function (shader, renderer) {
        prepare.call(this, shader, renderer);
        Object.assign(shader.uniforms, shared);
        shader.vertexShader =
          "varying float canopyVisibility;\nuniform vec4 shadeStones[8];\nuniform vec2 shadeDrift;\nuniform int casters;\n" +
          shader.vertexShader.replace(
            "#include <project_vertex>",
            visibility + "\n#include <project_vertex>",
          );
        shader.fragmentShader =
          "varying float canopyVisibility;\n" +
          shader.fragmentShader.replace(
            "#include <opaque_fragment>",
            "outgoingLight *= mix(vec3(.06,.115,.18), vec3(1.), canopyVisibility);\n#include <opaque_fragment>",
          );
      };
      return material;
    },
  };
}
