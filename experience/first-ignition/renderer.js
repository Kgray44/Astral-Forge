import * as T from "three";
import { sculpt } from "./geometry.js";
import { field } from "./field.js";
import { titles } from "./titles.js";
import { screen, sky, cloud, finish } from "./shaders.js";
import { cue } from "./choreography.mjs";

export function studio(
  canvas,
  width,
  height,
  master = false,
  baked = null,
  abbreviated = false,
  native = false,
) {
  const start = performance.now();
  const renderer = new T.WebGLRenderer({
    canvas,
    powerPreference: "high-performance",
    alpha: true,
    antialias: false,
    preserveDrawingBuffer: master,
  });
  renderer.setSize(width, height, false);
  const gl = renderer.getContext();
  const debug = gl.getExtension("WEBGL_debug_renderer_info");
  const stats = {
    backend: debug ? gl.getParameter(debug.UNMASKED_RENDERER_WEBGL) : "WebGL2",
    frames: 0,
    context: performance.now() - start,
  };
  const u = Object.fromEntries(
    "time focus pixels aspect birth heat flash forge core radius gas film"
      .split(" ")
      .map((key) => [key, { value: 0 }]),
  );
  function pass(shader) {
    const s = new T.Scene();
    s.add(
      new T.Mesh(
        new T.PlaneGeometry(2, 2),
        new T.ShaderMaterial({
          uniforms: u,
          vertexShader: screen,
          fragmentShader: shader,
          depthWrite: false,
          depthTest: false,
        }),
      ),
    );
    return s;
  }
  const world = new T.Scene(),
    stage = new T.Group(),
    pieces = new T.Group();
  const camera = new T.PerspectiveCamera(42, width / height, 8, 8500),
    flat = new T.OrthographicCamera(-1, 1, 1, -1, 0, 1);
  const haze = pass(cloud),
    background = pass(native ? "#define NATIVE_SKY\n" + sky : sky),
    post = pass(finish);
  const fog = new T.WebGLRenderTarget(
    master ? 3840 : 1536,
    master ? 2160 : 864,
    { depthBuffer: false },
  );
  const hdr = renderer.extensions.has("EXT_color_buffer_float");
  const target = new T.WebGLRenderTarget(width, height, {
    type: hdr ? T.HalfFloatType : T.UnsignedByteType,
    generateMipmaps: true,
    minFilter: T.LinearMipmapLinearFilter,
    samples: master ? Math.min(4, gl.getParameter(gl.MAX_SAMPLES)) : 0,
  });
  const texture = baked?.naturalWidth ? new T.Texture(baked) : null;
  if (texture) texture.needsUpdate = true;
  else {
    renderer.setRenderTarget(fog);
    renderer.render(haze, flat);
    renderer.setRenderTarget(null);
  }
  stats.sky = performance.now() - start - stats.context;
  u.gas.value = texture ?? fog.texture;
  u.film.value = target.texture;
  const back = background.children[0];
  back.frustumCulled = false;
  back.renderOrder = -999;
  world.add(back, stage);
  stage.add(pieces);
  const pose = sculpt(pieces, u),
    move = field(stage, world, u),
    type = abbreviated ? () => {} : titles(world, u, master);
  function resize(w, h) {
    width = w;
    height = h;
    renderer.setSize(w, h, false);
    target.setSize(w, h);
    camera.aspect = u.aspect.value = w / h;
    camera.updateProjectionMatrix();
    u.pixels.value = h / (2 * Math.tan((21 * Math.PI) / 180));
    u.radius.value = Math.log2(h / 1080);
  }
  resize(width, height);
  function render(t, wake = false, cutout = false) {
    const c = cue(t, wake);
    u.time.value = t;
    for (const key of ["heat", "birth", "flash", "core"]) u[key].value = c[key];
    u.forge.value = c.forge * (1 - 0.8 * c.lift);
    const portrait = Math.min(1, camera.aspect / 0.92);
    u.focus.value = (c.aim * portrait) / c.height;
    const distance =
      (cutout ? 1042 : c.height) /
      portrait /
      (2 * Math.tan((Math.PI * 21) / 180));
    camera.position.set(0, cutout ? -50 : c.aim, distance);
    stage.rotation.set(
      cutout ? 0 : c.pitch,
      cutout ? 0 : c.angle,
      cutout ? 0 : 0.19 * Math.sin(t * 0.72) * (1 - c.lift),
    );
    if (wake) stage.rotation.set(0, 0, 0);
    pose(t, c, wake);
    move(t, c, wake);
    type(t, wake || cutout);
    world.traverse((o) => {
      if (o.isPoints || o.isLineSegments) o.visible = !cutout;
    });
    back.visible = !cutout;
    renderer.setRenderTarget(cutout ? null : target);
    renderer.render(world, camera);
    if (!cutout) {
      renderer.setRenderTarget(null);
      renderer.render(post, flat);
    }
    stats.frames++;
  }
  function dispose() {
    for (const s of [world, haze, post])
      s.traverse((o) => {
        o.geometry?.dispose();
        o.material?.uniforms?.letters?.value.dispose();
        o.material?.dispose();
      });
    texture?.dispose();
    fog.dispose();
    target.dispose();
    stats.residual = { ...renderer.info.memory };
    renderer.dispose();
    renderer.forceContextLoss();
  }
  stats.setup = performance.now() - start;
  const clock = performance.now();
  renderer.compile(world, camera);
  renderer.compile(post, flat);
  stats.compileSubmit = performance.now() - clock;
  function bake() {
    renderer.render(haze, flat);
    return canvas.toDataURL("image/png").split(",")[1];
  }
  return { render, dispose, resize, stats, pieces, bake };
}
