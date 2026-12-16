// Synthetic component study for the offline Chromium worker only. Render
// the public instruments on a matte receiver to isolate cast shadows from
// contact shading. None of this module enters the desktop bundle.
import * as T from "three";
import { createRelics } from "../ui/universes/emberwild/relics.js";
import { createRelicShade } from "../ui/universes/emberwild/relic-shade.js";
import { grainMap } from "../ui/universes/emberwild/woodlandSurface.js";
import { random } from "../ui/universes/emberwild/relics-mesh.js";

const frame = () => ({
  motion: false,
  weather: { sun: 1, rain: 0, snow: 0 },
  page: 0,
  dt: 1 / 60,
  time: 0,
  intensity: 0.5,
  selected: "",
  data: {
    activity: 0.32,
    cpu: 0.2,
    thermal: 0.6,
    wind: 0.1,
    warnings: [],
    relics: [
      "cpu",
      "gpu",
      "memory",
      "storage",
      "network",
      "igpu",
      "battery",
      "thermal",
    ].map((family, i) => ({
      id: String(i),
      family,
      label: family,
      metric: {
        name: "Sample",
        source: "Synthetic",
        value: 1,
        quality: "Measured",
      },
      level: 0.2,
      incoming: i === 3 ? 0.2 : null,
      outgoing: i === 3 ? 0.33 : null,
      reading: "1.0 %",
      quality: "Measured",
      details: [],
    })),
  },
});
const width = 800, height = 500;

// Leave each actual part at its original world transform. Draw a flat
// identifier for the writing face and one for everything mounted behind
// or around it. Reverse draw order to rule out painter's order.
function overlap(scene, camera, read) {
  const plate = scene.getObjectByName("storage inlay");
  const assembly = new T.Scene();
  assembly.attach(plate.parent);
  const face = new T.MeshBasicMaterial({ color: 0x00ff00, side: T.DoubleSide });
  const rim = new T.MeshBasicMaterial({ color: 0xff0000, side: T.DoubleSide });
  for (const part of plate.parent.children) {
    if (!part.material.depthTest || !part.material.depthWrite) throw Error("Depth");
    part.material = part === plate ? face : rim;
  }
  const angles = [];
  for (const x of [-0.95, 0.95]) {
    camera.position.set(x, 3.25, 10);
    camera.lookAt(0, 2.45, 0);
    plate.visible = false;
    const uncovered = read(assembly);
    plate.visible = true;
    plate.renderOrder = -1;
    const first = read(assembly);
    plate.renderOrder = 1;
    const last = read(assembly);
    let hidden = 0, visible = 0, conflicts = 0;
    for (let i = 0; i < first.length; i += 4) {
      if (uncovered[i] < 200) continue;
      if (first[i + 1] >= 200) hidden++;
      else if (first[i] >= 200) visible++;
      if (first[i] !== last[i]) conflicts++;
    }
    angles.push({ x, hidden, visible, conflicts });
  }
  face.dispose();
  rim.dispose();
  return angles;
}

export function study() {
  const renderer = new T.WebGLRenderer({
    alpha: true,
    powerPreference: "low-power",
    preserveDrawingBuffer: true,
  });
  const gl = renderer.getContext();
  const debug = gl.getExtension("WEBGL_debug_renderer_info");
  if (!debug || !/swiftshader/i.test(gl.getParameter(debug.UNMASKED_RENDERER_WEBGL)))
    throw Error("Software adapter not confirmed");
  renderer.setSize(width, height, false);
  let errors = 0;
  renderer.debug.onShaderError = () => errors++;
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = T.PCFShadowMap;
  const key = new T.DirectionalLight(0xffecd4, 3.4);
  key.position.set(-6.1, 11.5, 3.2);
  key.castShadow = true;
  key.shadow.mapSize.set(1024, 1024);
  key.shadow.normalBias = 0.035;
  key.shadow.bias = -0.00025;
  key.shadow.radius = 2.1;
  Object.assign(key.shadow.camera, {
    left: -9, right: 9, top: 9, bottom: -9, near: 0.2, far: 55,
  });
  key.shadow.camera.updateProjectionMatrix();
  const camera = new T.PerspectiveCamera(42, width / height, 0.12, 95);
  camera.position.set(0, 5.9, 11.7);
  camera.lookAt(0, 1.75, 0);
  const scene = new T.Scene();
  scene.add(key, new T.HemisphereLight(0xe0f3ff, 0x536448, 1.45));
  const shade = createRelicShade();
  const ground = new T.MeshStandardMaterial({color: 0x92836a, roughness: 0.96});
  shade.receive(ground);
  const plane = new T.Mesh(new T.PlaneGeometry(44, 40, 220, 200), ground);
  plane.rotation.x = -Math.PI / 2;
  plane.position.y = -0.03;
  plane.receiveShadow = true;
  scene.add(plane);
  const input = frame();
  input.weather.west = 0.16;
  const canopy = {
    leafCover: { value: grainMap(1, random(0x7020)) },
    groveSun: { value: key.position },
    skyDay: { value: 1 },
    skyRain: { value: 0 },
  };
  const parts = createRelics(scene, {
    tier: 1, detail: 1, textures: 1, particles: 1,
  }, shade, canopy);
  parts.update(input);
  scene.updateMatrixWorld(true);
  const casts = [];
  scene.traverseVisible((o) => {
    if (o.isMesh && / (inlay|casting|mineral)$/.test(o.name)) casts.push(o);
  });
  if (casts.length !== 24 || !casts.every(o => o.castShadow && o.receiveShadow &&
      o.material.depthWrite && o.material.depthTest)) throw Error("Caster invariant");

  const read = (world = scene) => {
    renderer.render(world, camera);
    const bytes = new Uint8Array(width * height * 4);
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, bytes);
    if (errors || gl.getError() !== gl.NO_ERROR || !key.shadow.map)
      throw Error("Shadow render failed");
    return bytes;
  };
  const png = () => renderer.domElement.toDataURL("image/png").split(",")[1];
  plane.visible = false;
  renderer.setClearColor(0, 0);
  const mask = read();
  plane.visible = true;
  renderer.setClearColor(0x3d4843, 1);
  const on = read(), cast = png();
  for (const o of casts) o.castShadow = false;
  const off = read(), control = png();
  for (const o of casts) o.castShadow = true;
  const restored = read();
  canopy.skyDay.value = 0;
  const bare = read();
  let uncovered = 0, dark = 0, light = 0, mismatch = 0, dapple = 0;
  for (let i = 0; i < mask.length; i += 4) {
    const difference = (a, b) =>
      (a[i] + a[i + 1] + a[i + 2] - b[i] - b[i + 1] - b[i + 2]) / 3;
    if (mask[i + 3] !== 0) {
      if (Math.abs(difference(bare, on)) >= 4) dapple++;
      continue;
    }
    uncovered++;
    const delta = difference(off, on);
    if (delta >= 8) dark++;
    if (delta <= -8) light++;
    if ([0, 1, 2].some(j => Math.abs(on[i + j] - restored[i + j]) > 1)) mismatch++;
  }
  renderer.setClearColor(0, 0);
  renderer.shadowMap.enabled = false;
  const angles = overlap(scene, camera, read);
  const result = {
    width, height, casters: casts.length, map: key.shadow.map.width,
    uncovered, dark, light, mismatch, dapple, angles, errors,
  };
  parts.dispose();
  canopy.leafCover.value.dispose();
  key.shadow.dispose();
  renderer.dispose();
  renderer.forceContextLoss();
  return { result, cast, control };
}
