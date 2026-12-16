// Public component study only. Sample actual scene geometry and engraving
// with a fixed animation clock. No shell, desktop IPC, or performance claims.
import { mount, enableSoftware } from "../ui/universes/emberwild/renderer.js";
import { bind } from "../ui/universes/emberwild/bindings.ts";
import { defaults, budget } from "../ui/universes/registry.ts";

const canvas = document.querySelector(".emberwild canvas");
const image = document.createElement("canvas");
image.width = 768;
image.height = 480;
const ctx = image.getContext("2d");
const preferences = { ...defaults, universe: "emberwild", dynamic: false };
const epoch = Date.UTC(2026, 11, 16, 12);
let tick = 1000;
let instance, draw, data, failure;
let index = 0;

// This isolated page owns exactly one frame queue. Once the renderer has
// finished one view, wait for the host to pull the next. Keep its GPU fence.
Date.now = () => epoch + tick - 1000;
performance.now = () => tick;
window.requestAnimationFrame = (callback) => {
  if (draw) throw Error("Multiple pending frames");
  draw = callback;
  return 1;
};
window.cancelAnimationFrame = () => { draw = null; };

function point(type, x, y) {
  canvas.dispatchEvent(new PointerEvent(type, { clientX: x, clientY: y }));
}

window.studyFrame = async (i) => {
  if (i !== index++ || i >= 150) throw Error("Frame order");
  tick = 1000 + i * 40;
  if (i % 25 === 0) {
    const { latest } = await window.__TAURI_INTERNALS__.invoke("snapshot");
    if (latest.utc !== Date.now() || latest.seq !== i / 25 + 1)
      throw Error("Unexpected sample time");
    data = bind(latest.metrics, "Live", latest.utc);
  }
  const input = {
    preferences, visible: true, motion: true, page: 0, data,
    selected: i >= 44 && i < 116 ? "busy" : "",
    select() { throw Error("Drag changed the selected sensor"); },
  };
  if (!i) {
    enableSoftware();
    instance = mount(canvas, input, budget(preferences), () => {}, (reason) => {
      failure = reason;
    });
  } else {
    instance.update(input);
  }
  if (i === 1) point("pointerdown", 320, 194);
  if (i >= 2 && i <= 41) {
    const turn = Math.sin(((i - 1) * Math.PI) / 40) ** 2;
    point("pointermove", 320 + 172 * turn, 194 + 65 * turn);
  }
  if (i === 42) point("pointerup", 320, 194);
  for (let n = 0; !draw && !failure && n < 1000; n++)
    await new Promise((resolve) => setTimeout(resolve, 8));
  if (!draw || failure) throw Error(failure || "No frame requested");
  const submit = draw;
  draw = null;
  submit(tick);
  // Copy before returning to the browser and clearing the drawing buffer.
  if (failure || Number(canvas.dataset.frame) !== i + 1 ||
      canvas.dataset.acceleration !== "software" || canvas.dataset.surface !== "scans" ||
      canvas.width !== image.width || canvas.height !== image.height)
    throw Error(failure || "Incomplete software study at frame " + i);
  ctx.drawImage(canvas, 0, 0);
  ctx.fillStyle = "rgba(12, 20, 19, 0.85)";
  ctx.fillRect(12, 446, 207, 22);
  ctx.fillStyle = "#ffedbc";
  ctx.font = "12px sans-serif";
  ctx.fillText("Synthetic readings  ·  Offline motion", 20, 461);
  const jpeg = image.toDataURL("image/jpeg", 0.96);
  if (i === 149) instance.dispose();
  return jpeg.split(",")[1];
};
