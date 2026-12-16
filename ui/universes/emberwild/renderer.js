import * as T from "three";
import {
  atmosphere,
  bufferScale,
  cadence,
  minimumInterval,
  softwareBudget,
} from "../registry.ts";
import { prepareScans } from "./fieldLight.js";
import { createWoodland } from "./woodland.js";
import { createRelics } from "./relics.js";
import { createRelicShade } from "./relic-shade.js";
import { aperture, createOptics, sharpDistance } from "./lens.js";
import { woodlandSun } from "./woodlandSurface.js";
import { createLandmarks } from "./landmarks.js";
import { manuscript } from "./manuscript.js";
import { smooth } from "./bindings.ts";
import { pacingWindow, sameStill } from "./still.ts";

// Low-resolution, analytic sky probe. The open canopy gives copper a broken rim.
function probe(renderer, sky) {
  if (sky) {
    const generator = new T.PMREMGenerator(renderer);
    try {
      return generator.fromEquirectangular(sky);
    } finally {
      generator.dispose();
    }
  }
  const width = 256,
    height = 128,
    pixels = new Uint8Array(width * height * 4);
  for (let j = 0; j < height; j++)
    for (let i = 0; i < width; i++) {
      const h = j / height,
        k = 4 * (j * width + i);
      const opening = Math.max(
        0,
        1 - Math.hypot(i / width - 0.29, h - 0.76) * 6,
      );
      const sky = h > 0.79 + 0.025 * Math.sin(i * 19) || opening > 0.08;
      const v = sky
        ? 0.48 + opening
        : h < 0.46
          ? 0.07
          : 0.16 + 0.09 * Math.sin(i * 15);
      pixels[k] = Math.min(255, 206 * v + opening * 150);
      pixels[k + 1] = Math.min(255, 240 * v);
      pixels[k + 2] = Math.min(255, sky ? 255 * v : 135 * v);
      pixels[k + 3] = 255;
    }
  const tex = new T.DataTexture(pixels, width, height);
  tex.mapping = T.EquirectangularReflectionMapping;
  tex.needsUpdate = true;
  const pmrem = new T.PMREMGenerator(renderer);
  try {
    return pmrem.fromEquirectangular(tex);
  } finally {
    pmrem.dispose();
    tex.dispose();
  }
}

function resources(scene) {
  const geometry = new Set(),
    materials = new Set(),
    textures = new Set(),
    instances = [];
  scene.traverse((obj) => {
    if (obj.geometry) geometry.add(obj.geometry);
    if (obj.isInstancedMesh) instances.push(obj);
    if (obj.material) for (const m of [obj.material].flat()) materials.add(m);
  });
  for (const mat of materials) {
    for (const t of Object.values(mat)) if (t?.isTexture) textures.add(t);
    for (const u of Object.values(mat.uniforms ?? {}))
      if (u?.value?.isTexture) textures.add(u.value);
  }
  return { geometry, materials, textures, instances };
}
function memory(scene) {
  const { geometry, textures, instances } = resources(scene);
  let images = 0,
    arrays = 0;
  const bytes = (a) => a?.array?.byteLength ?? 0;
  for (const g of geometry) {
    arrays += bytes(g.index);
    for (const a of Object.values(g.attributes)) arrays += bytes(a);
  }
  for (const mesh of instances)
    arrays += bytes(mesh.instanceMatrix) + bytes(mesh.instanceColor);
  for (const t of textures) {
    if (t.image?.width)
      images +=
        t.image.width *
        t.image.height *
        (t.type === T.HalfFloatType ? 8 : 4) *
        (t.generateMipmaps ? 4 / 3 : 1);
  }
  return { geometryMiB: arrays / 1048576, textureMiB: images / 1048576 };
}

// One asynchronous timer at a time. Always discard disjoint results.
function gpuTimer(gl) {
  const ext = gl.getExtension("EXT_disjoint_timer_query_webgl2");
  let q = null,
    last = null;
  return {
    sample(fn, ask) {
      if (q) {
        if (gl.getParameter(ext.GPU_DISJOINT_EXT)) {
          gl.deleteQuery(q);
          q = null;
          last = null;
        } else if (gl.getQueryParameter(q, gl.QUERY_RESULT_AVAILABLE)) {
          last = gl.getQueryParameter(q, gl.QUERY_RESULT) / 1e6;
          gl.deleteQuery(q);
          q = null;
        }
      }
      if (!ext || !ask || q) {
        fn();
        return last;
      }
      q = gl.createQuery();
      if (!q) {
        fn();
        return last;
      }
      gl.beginQuery(ext.TIME_ELAPSED_EXT, q);
      try {
        fn();
      } finally {
        gl.endQuery(ext.TIME_ELAPSED_EXT);
      }
      return last;
    },
    dispose() {
      if (q) gl.deleteQuery(q);
    },
  };
}

const quantile = (a, p) =>
  a.length ? [...a].sort((a, b) => a - b)[Math.floor((a.length - 1) * p)] : 0;
const clock = () => performance.now();
// Session-only opt-in. Never carry consent to use a CPU rasterizer
// into the next desktop launch or restore it from stored preferences.
let allowSoftware = false;
export function enableSoftware() {
  allowSoftware = true;
}
/** @type {import("../registry.ts").Mount} */
export function mount(canvas, input, budget, report, fail) {
  const started = clock(),
    scene = new T.Scene(),
    camera = new T.PerspectiveCamera(42, 1, 0.12, 95);
  const sun = new T.DirectionalLight(),
    hemisphere = new T.HemisphereLight(),
    fill = new T.DirectionalLight(0xffe4bf, 0.75);
  const ray = new T.Raycaster(),
    pointer = new T.Vector2();
  const aim = new T.Vector3(),
    glance = new T.Vector2(),
    target = new T.Vector3(),
    eye = new T.Vector3(),
    tint = new T.Color();
  const pacing = pacingWindow(),
    intervals = pacing.intervals,
    costs = [];
  const host = canvas.closest(".emberwild");
  const artifact = new T.Sphere(new T.Vector3(0, 2.52, 0), 0.95);
  let desk, optics;
  let renderer, environment, forest, relics, landmarks, timer, observer;
  let gl,
    fence,
    software = false;
  let stopped = false,
    badShader = false,
    request = 0,
    wakeup = 0,
    next = 0,
    interactiveUntil = 0,
    last = 0,
    elapsed = 0,
    frames = 0,
    initMs = 0,
    selectionMs = null,
    selectionAt = 0,
    reported = 0,
    paintedMinute = -1,
    adapt = 1,
    levelTicks = 0,
    weather,
    data,
    drag,
    dirty = true,
    changed = true;
  const listen = new AbortController();
  // Setup has one sequential consumer. A fresh visible scene input is its
  // only wake-up, so a document show cannot bypass a native minimize.
  let resumeSetup;
  async function canBuild() {
    while (!stopped && (!input.visible || document.hidden)) {
      canvas.dataset.lifecycle = "suspended";
      await new Promise((resolve) => {
        resumeSetup = resolve;
      });
      resumeSetup = undefined;
    }
    return !stopped;
  }
  function dispose() {
    if (stopped) return;
    stopped = true;
    resumeSetup?.();
    host.removeAttribute("data-manuscript");
    clearTimeout(wakeup);
    cancelAnimationFrame(request);
    observer?.disconnect();
    listen.abort();
    try {
      if (fence) gl.deleteSync(fence);
      timer?.dispose();
      optics?.dispose();
      const { geometry, materials, textures, instances } = resources(scene);
      for (const child of [forest, relics, landmarks]) child?.dispose();
      for (const obj of [...instances, ...geometry, ...materials, ...textures])
        obj.dispose();
      sun.shadow.dispose();
      environment?.dispose();
      scene.clear();
    } finally {
      renderer?.dispose();
      if (renderer && !renderer.getContext().isContextLost())
        renderer.forceContextLoss();
      canvas.dataset.lifecycle = "released";
    }
  }
  function abort(reason) {
    try {
      dispose();
    } finally {
      fail(reason);
    }
  }
  function schedule() {
    if (
      !stopped &&
      landmarks &&
      input.visible &&
      !request &&
      !wakeup &&
      !document.hidden
    ) {
      const delay = next - clock() - 12;
      if (delay > 10)
        wakeup = setTimeout(() => {
          wakeup = 0;
          schedule();
        }, delay);
      else request = requestAnimationFrame(draw);
    }
  }
  function invalidate() {
    dirty = true;
    schedule();
  }
  function update(value) {
    if (stopped) return;
    if (
      drag &&
      (!value.visible ||
        !value.motion ||
        !value.preferences.animation ||
        value.page !== input.page ||
        value.selected !== input.selected ||
        value.heart !== input.heart)
    ) {
      drag = null;
      glance.set(0, 0);
      canvas.style.cursor = "default";
    }
    if (!value.visible || !value.selected || input.page !== value.page) {
      selectionAt = 0;
    } else if (
      input.visible &&
      input.selected !== value.selected &&
      input.selectedAt !== value.selectedAt
    ) {
      selectionAt = value.selectedAt ?? 0;
    }
    changed ||=
      input.page !== value.page ||
      input.sheet !== value.sheet ||
      input.selected !== value.selected ||
      input.heart !== value.heart;
    const returning = !input.visible && value.visible;
    if (
      software &&
      value.visible &&
      (returning ||
        changed ||
        input.motion !== value.motion ||
        input.preferences !== value.preferences ||
        input.detailPage !== value.detailPage ||
        input.journal !== value.journal)
    ) {
      const now = clock();
      interactiveUntil = now + 2000;
      // A navigation request can shorten a pending ambient delay. Keep
      // the previous submission's interactive floor and its GPU fence.
      const earliest = last + minimumInterval(value.preferences, true);
      if (next > earliest) {
        clearTimeout(wakeup);
        wakeup = 0;
        next = earliest;
      }
    }
    // Moving scenes already have a loop. A report or a poll of the same
    // scene must never restart a still renderer. Keep callbacks fresh either way.
    const p = value.preferences;
    const redraw =
      returning ||
      (value.motion && p.animation && cadence(p) > 0) ||
      (p.hour === "Local time" &&
        Math.floor(Date.now() / 60000) !== paintedMinute) ||
      !sameStill(input, value);
    input = value;
    if (!value.visible) {
      cancelAnimationFrame(request);
      clearTimeout(wakeup);
      request = wakeup = last = next = 0;
      canvas.dataset.lifecycle = "suspended";
    } else {
      if (!document.hidden) resumeSetup?.();
      if (returning) {
        last = next = 0;
        data = undefined;
        intervals.length = 0;
      }
      if (redraw) invalidate();
    }
  }

  function hit(e) {
    if (!landmarks) return null;
    const r = canvas.getBoundingClientRect();
    pointer.set(
      ((e.clientX - r.left) * 2) / r.width - 1,
      1 - ((e.clientY - r.top) * 2) / r.height,
    );
    ray.setFromCamera(pointer, camera);
    if (input.page >= 2) return landmarks.pick(ray) ? "@operate" : null;
    return (
      relics.pick(ray) ??
      (input.page === 0 && !input.selected && ray.ray.intersectsSphere(artifact)
        ? "@operate"
        : null)
    );
  }

  async function setup() {
    if (!(await canBuild()) || stopped) return;
    gl = canvas.getContext("webgl2", {
      alpha: true,
      // Use the bounded pixel scale for supersampling. Context-wide MSAA
      // can allocate four samples per pixel before capability detection.
      antialias: false,
      powerPreference: "low-power",
    });
    if (!gl) throw Error("WebGL unavailable");
    // Classify locally. Never store or publish a renderer identifier.
    const debug = gl.getExtension("WEBGL_debug_renderer_info");
    software =
      !!debug &&
      /swiftshader|llvmpipe|lavapipe|softpipe|basic render driver|software adapter|\bwarp\b/i.test(
        gl.getParameter(debug.UNMASKED_RENDERER_WEBGL),
      );
    if (software) {
      if (!allowSoftware) {
        gl.getExtension("WEBGL_lose_context")?.loseContext();
        abort("Software rendering can use substantial CPU");
        return;
      }
      budget = softwareBudget(budget);
      canvas.dataset.acceleration = "software";
    }
    renderer = new T.WebGLRenderer({
      canvas,
      context: gl,
      alpha: false,
      powerPreference: "low-power",
    });
    renderer.debug.onShaderError = () => {
      badShader = true;
    };
    timer = gpuTimer(renderer.getContext());
    const on = (type, fn) =>
      canvas.addEventListener(type, fn, { signal: listen.signal });
    on("webglcontextlost", () => abort("Graphics context lost"));
    const scans = await prepareScans(budget, canBuild);
    if (!(await canBuild()) || stopped) return;
    canvas.dataset.surface = scans
      ? scans.bark.normal
        ? "relief"
        : "scans"
      : "grain";
    on("pointermove", (e) => {
      // Dragging past the click threshold lets the owner look around a
      // mounting. Move the eye, never the projected inscription or pointer.
      if (
        drag &&
        input.page < 2 &&
        input.motion &&
        input.preferences.animation &&
        cadence(input.preferences) > 0
      ) {
        const dx = e.clientX - drag[0],
          dy = e.clientY - drag[1];
        if (drag[3] || Math.hypot(dx, dy) >= 7) {
          drag[3] = true;
          const span = Math.max(canvas.clientWidth, 1);
          glance.set(
            T.MathUtils.clamp((-dx * 3.8) / span, -0.95, 0.95),
            T.MathUtils.clamp((dy * 2.2) / span, -0.32, 0.36),
          );
          canvas.style.cursor = "grabbing";
          return;
        }
      }
      const id = hit(e);
      canvas.style.cursor = id ? "pointer" : "default";
      if (
        canvas.dataset.lifecycle === "on demand" &&
        (id ?? "") !== canvas.dataset.hover
      )
        invalidate();
      canvas.dataset.hover = id ?? "";
    });
    on("pointerleave", () => {
      drag = null;
      glance.set(0, 0);
      relics?.pick(null);
      canvas.dataset.hover = "";
      invalidate();
    });
    on("pointerdown", (e) => {
      drag = e.button === 0 ? [e.clientX, e.clientY, hit(e)] : null;
    });
    on("pointercancel", () => {
      drag = null;
      glance.set(0, 0);
      canvas.style.cursor = "default";
    });
    on("pointerup", (e) => {
      if (drag?.[3]) canvas.style.cursor = "default";
      glance.set(0, 0);
      if (
        drag &&
        !drag[3] &&
        Math.hypot(e.clientX - drag[0], e.clientY - drag[1]) < 7
      ) {
        const id = hit(e);
        if (id && id === drag[2]) {
          if (id === "@operate") input.operate?.();
          else input.select(id);
        }
      }
      drag = null;
    });
    renderer.toneMapping = T.ACESFilmicToneMapping;
    optics = createOptics(renderer);
    renderer.shadowMap.enabled = budget.shadows;
    renderer.shadowMap.type = T.PCFShadowMap;
    renderer.shadowMap.autoUpdate = false;
    sun.castShadow = budget.shadows;
    const resolution = [512, 1024, 1536, 2048][budget.tier];
    sun.shadow.mapSize.set(resolution, resolution);
    sun.shadow.normalBias = 0.035;
    sun.shadow.bias = -0.00025;
    sun.shadow.radius = [1.6, 2.1, 2.6, 3.2][budget.tier];
    fill.position.set(2, 5, 6);
    scene.background = new T.Color();
    scene.fog = new T.FogExp2();
    scene.add(sun, hemisphere, fill, camera);
    desk = manuscript(camera, host);
    if (budget.reflections) {
      environment = probe(renderer, scans?.sky);
      scene.environment = environment.texture;
    }
    const shade = budget.occlusion ? createRelicShade() : null;
    const build = clock();
    forest = createWoodland(scene, budget, scans, shade);
    // On a slow rebuild let pending snapshot replies and visibility events
    // through before constructing the instruments. Nothing draws until the
    // landmarks are installed. A switch can dispose this partial scene.
    if (clock() - build > 8) {
      await new Promise((resolve) => setTimeout(resolve, 0));
      if (!(await canBuild()) || stopped) return;
    }
    relics = createRelics(scene, budget, shade, forest.canopy);
    landmarks = createLandmarks(scene);
    observer = new ResizeObserver(invalidate);
    observer.observe(canvas);
    schedule();
  }

  function lighting(dt, motion) {
    const p = input.preferences;
    const now = new Date(),
      goal = atmosphere(p, now.getHours() + now.getMinutes() / 60, elapsed);
    paintedMinute = Math.floor(now.getTime() / 60000);
    if (!weather || !motion) weather = goal;
    else
      for (const k in goal)
        weather[k] += (goal[k] - weather[k]) * (1 - Math.exp(-dt * 2));
    const { sun: day, warmth: w, west, rain, snow, light, fog } = weather;
    scene.background
      .set(0x101f3b)
      .lerp(tint.set(0xc3e3ea), day)
      .lerp(tint.set(0xffce8e), w * 0.6)
      .lerp(tint.set(0x8898a0), rain * 0.52);
    scene.fog.color.copy(scene.background);
    scene.fog.density = 0.009 + fog * 0.036 + 0.012 * rain + 0.01 * snow;
    hemisphere.color.set(0x789cfc).lerp(tint.set(0xdcefff), day);
    hemisphere.groundColor
      .set(0x706245)
      .lerp(tint.set(0x536449), rain * 0.62)
      .lerp(tint.set(0xd3e8fe), snow * 0.58);
    hemisphere.intensity = (0.47 + day * 1.19) * light;
    fill.color.set(0xb3cadd).lerp(tint.set(0xffe4bf), day * (1 - 0.72 * rain));
    fill.position.set((west - 0.5) * -5.6, 3.4 + day * 1.9, 6);
    fill.intensity = (0.2 + day * 0.54) * light;
    scene.environmentIntensity = (0.12 + 0.52 * day) * light;
    sun.color
      .set(0x89baff)
      .lerp(tint.set(0xfff8df), Math.min(1, day * 2))
      .lerp(tint.set(0xffae58), w * 0.75);
    sun.intensity = (0.44 + day * 3.01 + w * 0.76) * (1 - rain * 0.78) * light;
    // Move the key light with the break in the canopy. Sunset throws
    // longer shadows across the stream from the opposite bank.
    woodlandSun(sun.position, day, west);
    const r = p.shadowRange;
    if (sun.shadow.camera.right !== r) {
      Object.assign(sun.shadow.camera, {
        left: -r,
        right: r,
        top: r,
        bottom: -r,
        near: 0.2,
        far: 55,
      });
      sun.shadow.camera.updateProjectionMatrix();
      changed = true;
    }
    renderer.shadowMap.needsUpdate =
      budget.shadows &&
      (changed || frames % [8, 6, 4, 2][budget.tier] === 0 || !motion);
    return weather;
  }

  function draw(t) {
    request = 0;
    if (stopped || !input.visible || document.hidden) return;
    if (t < next - 1) {
      schedule();
      return;
    }
    try {
      if (gl.isContextLost()) {
        abort("Graphics context lost");
        return;
      }
      const p = input.preferences,
        motion = input.motion && p.animation && cadence(p) > 0;
      if (!motion && !dirty) return;
      // Only one outstanding draw. Skip work before updating uniforms and
      // textures while the previous frame is still on the GPU.
      if (fence) {
        const status = gl.clientWaitSync(fence, 0, 0);
        if (status === gl.TIMEOUT_EXPIRED) {
          next = t + (software ? 120 : 16);
          schedule();
          return;
        }
        gl.deleteSync(fence);
        fence = null;
        if (status === gl.WAIT_FAILED)
          throw Error("Frame synchronization failed");
      }
      const width = canvas.clientWidth,
        height = canvas.clientHeight;
      if (!width || !height) return;
      const start = clock(),
        delta = last ? t - last : 0,
        dt = Math.min(0.35, delta / 1000);
      const period = minimumInterval(
        p,
        software,
        motion && t >= interactiveUntil,
      );
      next = software
        ? t + period
        : Math.max(t + 0.55 * period, Math.min(t, next || t) + period);
      last = t;
      if (motion) elapsed += dt;
      if (pacing.add(motion ? period : 0, delta, changed)) {
        costs.length = levelTicks = reported = 0;
      }
      const scale = bufferScale(
        p,
        budget.tier,
        software,
        width,
        height,
        devicePixelRatio,
        adapt,
      );
      if (
        canvas.width !== Math.floor(width * scale) ||
        canvas.height !== Math.floor(height * scale)
      )
        renderer.setSize(
          Math.max(1, Math.floor(width * scale)),
          Math.max(1, Math.floor(height * scale)),
          false,
        );
      camera.aspect = width / height;
      camera.fov = Math.max(
        (input.page === 2 || input.page === 3) && camera.aspect > 3 ? 34 : 42,
        (Math.atan(6.35 / (10 * camera.aspect)) * 360) / Math.PI,
      );
      camera.updateProjectionMatrix();
      data = motion ? smooth(data, input.data, delta / 1000) : input.data;
      const frame = {
        page: input.page,
        selected: input.selected,
        heart: input.heart,
        aspect: camera.aspect,
        weather: lighting(dt, motion),
        motion,
        blurred: input.blurred,
        time: elapsed,
        dt,
        data,
        intensity: p.strength / 100,
        chapter: input.chapter,
        journal: input.journal,
        detailPage: input.detailPage,
        sheet: input.sheet,
        trace: input.trace,
        channel: input.channel,
      };
      forest.update(frame);
      relics.update(frame);
      landmarks.update(frame);
      const focus =
        input.page < 2 && input.selected ? relics.focus(input.selected) : null;
      if (focus) {
        target.copy(focus);
        target.x -= Math.sign(focus.x) * 1.2;
        eye.copy(target);
        eye.z += 5;
      } else if (input.heart) {
        target.set(0, 2.28, 0);
        eye.set(1.55, 2.69, 6.48);
      } else if (input.page >= 2) {
        const river = input.page === 2;
        const bench = input.sheet === "bench" && width >= 880 && height >= 570;
        target.set(
          river ? -1.05 : bench ? 1.43 : 0,
          river ? 1.25 : 1.7,
          river ? 0.61 : 0,
        );
        eye.set(
          river ? 1.35 : bench ? 2.82 : 0,
          river ? 3.47 : 3.1,
          river ? 7.88 : 6.4,
        );
      } else {
        target.set(0, 2.45, 0);
        eye.set(0, 3.25, 10);
      }
      if (motion && input.page < 2 && drag?.[3]) {
        const amount = frame.intensity * (focus ? 0.52 : 1);
        eye.x += glance.x * amount;
        eye.y += glance.y * amount;
        if (amount > 0) canvas.dataset.view = "glance";
      } else if (canvas.dataset.view) {
        delete canvas.dataset.view;
      }
      const ease = motion && frames ? 1 - Math.exp(-dt * 6.8) : 1;
      camera.position.lerp(eye, ease);
      aim.lerp(target, ease);
      camera.lookAt(aim);
      forest.view?.update(camera);
      desk(frame, width, height);
      renderer.toneMappingExposure = p.exposure / 100;
      const amount = aperture(p, frame, budget);
      const distance = amount ? sharpDistance(camera, aim, relics.instruments) : 0;
      const gpuMs = timer.sample(
        () => optics.draw(scene, camera, amount, distance),
        frames % 12 === 0,
      );
      const focusMode = optics.mib ? "study" : "direct";
      if (canvas.dataset.optics !== focusMode) canvas.dataset.optics = focusMode;
      fence = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0);
      gl.flush();
      if (badShader) {
        abort("A woodland shader failed to compile");
        return;
      }
      if (
        (frames === 0 || changed) &&
        renderer.getContext().getError() === renderer.getContext().OUT_OF_MEMORY
      ) {
        abort("Graphics memory exhausted");
        return;
      }
      frames++;
      canvas.dataset.lifecycle = motion ? "running" : "on demand";
      canvas.dataset.frame = String(frames);
      const end = clock();
      if (selectionAt) {
        selectionMs = end - selectionAt;
        canvas.dataset.selectionMs = selectionMs.toFixed(1);
        selectionAt = 0;
      }
      if (frames === 1) initMs = end - started;
      else {
        costs.push(end - start);
        if (costs.length > 90) costs.shift();
      }
      if (!reported || end - reported > 1300 || changed) {
        const info = renderer.info,
          frameMs = quantile(intervals, 0.5);
        report({
          software,
          frames,
          pacingSamples: intervals.length,
          lensMiB: optics.mib,
          lensUnavailable: optics.unavailable,
          frameMs,
          p95: quantile(intervals, 0.95),
          submitMs: quantile(costs, 0.5),
          calls: info.render.calls,
          triangles: info.render.triangles,
          culledFaces: forest.view?.skipped ?? 0,
          visibilityBytes: forest.view?.bytes ?? 0,
          geometries: info.memory.geometries,
          textures: info.memory.textures,
          programs: info.programs?.length ?? 0,
          particles: forest.particles + relics.particles,
          ...memory(scene),
          scale,
          initMs,
          selectionMs,
          gpuMs,
        });
        if (motion && p.dynamic && intervals.length >= 15) {
          if (frameMs > period * 1.28) {
            adapt = Math.max(0.6, adapt - 0.1);
            levelTicks = 0;
            intervals.length = 0;
          } else if (frameMs <= period * 1.05 && ++levelTicks >= 5) {
            adapt = Math.min(1, adapt + 0.05);
            levelTicks = 0;
          }
        }
        reported = end;
      }
      dirty = changed = false;
      if (motion) schedule();
    } catch (err) {
      console.error("Woodland frame failed", err);
      abort("Woodland rendering interrupted");
    }
  }
  setup().catch((err) => {
    if (stopped) return;
    console.error("Woodland unavailable", err);
    abort(
      !gl
        ? "WebGL 2 or scene resources unavailable"
        : "Woodland initialization failed",
    );
  });
  return { dispose, update };
}
