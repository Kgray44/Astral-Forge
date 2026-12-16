import * as T from "three";

// The software adapter already requires a session opt-in. Allow a deliberate
// still study there, but never spend the extra pass on a software animation.
export function aperture(p, frame, budget) {
  if (
    !p.depthOfField ||
    p.contrast ||
    frame.blurred ||
    budget.tier < 2 ||
    (budget.software && frame.motion) ||
    frame.page > 1 ||
    frame.sheet ||
    frame.journal ||
    !(frame.selected || frame.heart)
  )
    return 0;
  return p.depthOfField / 100;
}

// Protect the full depth of the moving casting and each hinged inscription.
// Bounds use the current transforms, including lift and tilt, even before
// renderer.render would normally update the scene. Picking stays unchanged.
const sphere = new T.Sphere();
export function sharpDistance(camera, aim, objects) {
  camera.updateMatrixWorld();
  let end = camera.position.distanceTo(aim) + 1.35;
  for (const object of objects) {
    const geometry = object.geometry;
    if (!geometry.boundingSphere) geometry.computeBoundingSphere();
    object.updateWorldMatrix(true, false);
    sphere.copy(geometry.boundingSphere).applyMatrix4(object.matrixWorld);
    const z = -sphere.center.applyMatrix4(camera.matrixWorldInverse).z;
    end = Math.max(end, z + sphere.radius + 0.08);
  }
  return end;
}

// Use matching color and depth texels. Bilinear color with nearest depth
// could pull a sliver of bronze into the distant trees. The frontmost
// subjects take one exact texel. Apply exposure, ACES and sRGB once.
function lens(width, height) {
  const target = new T.WebGLRenderTarget(width, height, {
    type: T.HalfFloatType,
    minFilter: T.NearestFilter,
    magFilter: T.NearestFilter,
    depthTexture: new T.DepthTexture(width, height, T.UnsignedIntType),
  });
  const uniforms = {
    field: { value: target.texture },
    depthField: { value: target.depthTexture },
    planes: { value: new T.Vector2() },
    sharp: { value: 1 },
    spread: { value: new T.Vector2() },
  };
  const pass = new T.Scene();
  const screen = new T.Camera();
  const mesh = new T.Mesh(
    new T.BufferGeometry().setAttribute(
      "position",
      new T.Float32BufferAttribute([-1, -1, 0, 3, -1, 0, -1, 3, 0], 3),
    ),
    new T.ShaderMaterial({
      depthTest: false,
      depthWrite: false,
      uniforms,
      vertexShader: `
        varying vec2 at;
        void main(){
          at = position.xy * .5 + .5;
          gl_Position = vec4(position, 1.);
        }
      `,
      fragmentShader: `
        varying vec2 at;
        uniform sampler2D field, depthField;
        uniform vec2 spread, planes;
        uniform float sharp;
        float axial(vec2 uv){
          float d = texture2D(depthField, uv).r;
          return planes.x * planes.y / (planes.y - d * (planes.y - planes.x));
        }
        void main(){
          float z = axial(at);
          vec3 color = texture2D(field, at).rgb;
          float circle = max(0., 1. - sharp / z);
          if (circle > .01) {
            vec2 stepUV = spread * circle;
            vec2 spoke = vec2(1., 0.);
            mat2 turn = mat2(-.73737, .67549, -.67549, -.73737);
            float weight = 1.;
            for (int i = 0; i < 10; i++) {
              vec2 tap = at + spoke * stepUV * sqrt((float(i)+.5)*.1);
              float tz = axial(tap);
              float w = smoothstep(sharp, sharp + .65, tz);
              w *= 1. - smoothstep(.18, .65, abs(tz - z) / z);
              color += texture2D(field, tap).rgb * w;
              weight += w;
              spoke = turn * spoke;
            }
            color /= weight;
          }
          gl_FragColor = vec4(color, 1.);
          #include <tonemapping_fragment>
          #include <colorspace_fragment>
        }
      `,
    }),
  );
  mesh.frustumCulled = false;
  pass.add(mesh);
  let check = true;
  return {
    target,
    render(renderer, scene, camera, distance, amount, w, h) {
      if (target.width !== w || target.height !== h) {
        target.setSize(w, h);
        check = true;
      }
      const previous = renderer.getRenderTarget();
      const reset = renderer.info.autoReset;
      try {
        renderer.setRenderTarget(target);
        if (check) {
          const gl = renderer.getContext();
          if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE)
            return false;
          check = false;
        }
        const radius = amount * Math.min(5, h / 150);
        uniforms.spread.value.set(radius / w, radius / h);
        uniforms.planes.value.set(camera.near, camera.far);
        uniforms.sharp.value = distance;
        renderer.info.autoReset = false;
        renderer.info.reset();
        renderer.render(scene, camera);
        renderer.setRenderTarget(previous);
        renderer.render(pass, screen);
        return true;
      } finally {
        renderer.info.autoReset = reset;
        if (renderer.getRenderTarget() !== previous)
          renderer.setRenderTarget(previous);
      }
    },
    dispose() {
      target.dispose();
      mesh.material.dispose();
      mesh.geometry.dispose();
      pass.clear();
    },
  };
}

export function createOptics(renderer) {
  let study;
  let available;
  function release() {
    study?.dispose();
    study = undefined;
  }
  return {
    get mib() {
      // RGBA16F + depth storage. Excludes driver allocations.
      return study ? (study.target.width * study.target.height * 12) / 1048576 : 0;
    },
    get unavailable() {
      return available === false;
    },
    draw(scene, camera, amount, distance) {
      if (amount) {
        available ??= renderer.extensions.has("EXT_color_buffer_float");
        if (available) {
          const { width, height } = renderer.domElement;
          study ??= lens(width, height);
          if (study.render(renderer, scene, camera, distance, amount, width, height))
            return;
          available = false;
        }
      }
      if (study) release();
      renderer.render(scene, camera);
    },
    dispose: release,
  };
}
