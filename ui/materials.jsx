import { memo, useLayoutEffect, useRef } from "react";
import { alloy } from "./alloy";
import { iris, ocean, survey } from "./ocean";

const triangle = `#version 300 es
out vec2 uv;
void main(){
  vec2 corner=vec2((gl_VertexID << 1) & 2,gl_VertexID & 2);
  uv=corner;
  gl_Position=vec4(corner*2.-1.,0.,1.);
}`;
const fragment = `#version 300 es
precision highp float;
in vec2 uv;
uniform vec2 resolution;
out vec4 outColor;
`;

function renderer(canvas, mount) {
  const gl = canvas.getContext("webgl2", {
    antialias: false, depth: false, powerPreference: "low-power",
    premultipliedAlpha: true, alpha: true,
  });
  if (!gl) return;
  const dispose = [];
  function program(source) {
    const handle = gl.createProgram();
    dispose.push(() => gl.deleteProgram(handle));
    for (const [type, code] of [[gl.VERTEX_SHADER, triangle], [gl.FRAGMENT_SHADER, fragment + source]]) {
      const shader = gl.createShader(type);
      gl.shaderSource(shader, code);
      gl.compileShader(shader);
      gl.attachShader(handle, shader);
      gl.deleteShader(shader);
    }
    gl.linkProgram(handle);
    if (!gl.getProgramParameter(handle, gl.LINK_STATUS)) {
      throw Error(gl.getAttachedShaders(handle).map(s => gl.getShaderInfoLog(s)).join(" "));
    }
    gl.useProgram(handle);
    const location = key => gl.getUniformLocation(handle, key);
    const size = location("resolution");
    const draw = (w = canvas.width, h = canvas.height) => {
      gl.viewport(0, 0, w, h);
      gl.uniform2f(size, w, h);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    };
    return { draw, location };
  }
  function fit(max, paint) {
    const observer = new ResizeObserver(([entry]) => {
      const { width, height } = entry.contentRect;
      if (!width || !height) return;
      const ratio = Math.min(devicePixelRatio, max / Math.max(width, height));
      canvas.width = Math.max(1, Math.round(width * ratio));
      canvas.height = Math.max(1, Math.round(height * ratio));
      paint();
      if (!gl.isContextLost()) canvas.dataset.ready = "true";
    });
    observer.observe(canvas);
    dispose.push(() => observer.disconnect());
  }
  function stop() {
    delete canvas.dataset.ready;
    canvas.removeEventListener("webglcontextlost", stop);
    while (dispose.length) dispose.pop()();
  }
  canvas.addEventListener("webglcontextlost", stop);
  try {
    mount(gl, program, fit, dispose);
  } catch (error) {
    stop();
    console.warn("Using vector instruments", error.message);
  }
  return () => {
    stop();
    gl.getExtension("WEBGL_lose_context")?.loseContext();
  };
}

export const ConsoleGlass = memo(function ConsoleGlass({ colors, focus, mask }) {
  const ref = useRef(), paint = useRef();
  useLayoutEffect(() => renderer(ref.current, (gl, program, fit, dispose) => {
    const { draw, location } = program(alloy);
    const material = location("channels[0]"), selection = location("focus");
    let ready = false;
    paint.current = (chosen, enabled) => {
      gl.uniform4fv(material, colors.flatMap((color, i) => [
        ...color.match(/[a-f0-9]{2}/gi).map(pair => parseInt(pair, 16) / 255),
        enabled & (1 << i) ? 1 : .16,
      ]));
      gl.uniform1i(selection, chosen);
      if (ready) draw();
    };
    dispose.push(() => { paint.current = null; });
    fit(1536, () => { ready = true; draw(); });
  }), [colors]);
  useLayoutEffect(() => { paint.current?.(focus, mask); }, [colors, focus, mask]);
  return <canvas className="consoleGlass" ref={ref} />;
});

function bake(gl, program, dispose) {
  const texture = gl.createTexture(), target = gl.createFramebuffer();
  dispose.push(() => gl.deleteTexture(texture), () => gl.deleteFramebuffer(target));
  gl.bindTexture(gl.TEXTURE_2D, texture);
  gl.texStorage2D(gl.TEXTURE_2D, 11, gl.RGBA8, 1024, 512);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
  gl.bindFramebuffer(gl.FRAMEBUFFER, target);
  gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
  if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE)
    throw Error("No surface target");
  program(survey).draw(1024, 512);
  gl.bindFramebuffer(gl.FRAMEBUFFER, null);
  gl.generateMipmap(gl.TEXTURE_2D);
}

function spin(canvas, draw, dispose, compact) {
  let yaw = .45, tilt = .12, cloud = 0, velocity = 0, drag;
  let last = performance.now(), frame;
  function paint() {
    draw(yaw, tilt, cloud);
  }
  function update(now) {
    frame = requestAnimationFrame(update);
    if (now - last < (drag || Math.abs(velocity) > .2 ? 0 : compact.current ? 48 : 32)) return;
    const dt = Math.min(.075, (now - last) / 1000);
    last = now;
    if (!drag) {
      yaw += (.077 + velocity) * dt;
      velocity *= Math.exp(-2.35 * dt);
    }
    cloud = (cloud + .003 * dt) % 1;
    paint();
  }
  function start(e) {
    if (e.isPrimary && e.button === 0) {
      drag = e;
      velocity = 0;
    }
  }
  function move(e) {
    if (drag?.pointerId !== e.pointerId) return;
    const scale = 2.7 / Math.max(canvas.clientWidth, 1);
    const delta = (e.clientX - drag.clientX) * scale;
    yaw += delta;
    tilt = Math.max(-1.48, Math.min(1.48, tilt - (e.clientY - drag.clientY) * scale));
    velocity = Math.max(-6, Math.min(6, delta * 1000 / Math.max(8, e.timeStamp - drag.timeStamp)));
    drag = e;
  }
  function end(e) {
    if (drag?.pointerId !== e.pointerId) return;
    if (e.type !== "pointerup" || e.timeStamp - drag.timeStamp > 100) velocity = 0;
    drag = undefined;
  }
  for (const [name, fn] of Object.entries({
    pointerdown: start, pointermove: move, pointerup: end, pointercancel: end, lostpointercapture: end,
  })) {
    canvas.addEventListener(name, fn);
    dispose.push(() => canvas.removeEventListener(name, fn));
  }
  frame = requestAnimationFrame(update);
  dispose.push(() => cancelAnimationFrame(frame));
  return paint;
}

export const Planet = memo(function Planet({ compact }) {
  const ref = useRef(), budget = useRef(compact);
  useLayoutEffect(() => { budget.current = compact; }, [compact]);
  useLayoutEffect(() => renderer(ref.current, (gl, program, fit, dispose) => {
    bake(gl, program, dispose);
    const { draw, location } = program(ocean);
    const phase = location("phase");
    const paint = spin(ref.current, (yaw, tilt, cloud) => {
      gl.uniform3f(phase, yaw, tilt, cloud);
      draw();
    }, dispose, budget);
    fit(480, paint);
  }), []);
  return <canvas className="astral-shell world" ref={ref} aria-hidden="true" />;
});

export const Barrel = memo(function Barrel() {
  const ref = useRef();
  useLayoutEffect(() => renderer(ref.current, (gl, program, fit) => {
    const { draw } = program(iris);
    fit(480, () => draw());
  }), []);
  return <canvas className="barrel" ref={ref} aria-hidden="true" />;
});
