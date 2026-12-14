// Smoke build only. The hosted driver reads aggregate counters from its own window.
window.addEventListener("DOMContentLoaded", async () => {
  const el = (s) => document.querySelector(s);
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const stage = (...parts) => {
    document.title = "AF test cost " + parts.join(" ");
  };
  async function wait(check) {
    for (let i = 0; i < 160; i++) {
      if (check()) return;
      await sleep(100);
    }
    throw Error("timeout");
  }
  try {
    const skip = '[aria-label="Skip First Ignition"]';
    await wait(() => el(skip) || el(".native"));
    el(skip)?.click();
    await wait(() => el(".status .on"));
    await sleep(4000);
    const views = ["spatial", "flat", "minimized"];
    let index = 0;
    for (let i = 0; i < views.length; i++) {
      for (const mode of [...views.slice(i), ...views.slice(0, i)]) {
        const target = mode === "flat" ? "Flat" : "Spatial";
        const control = el('button[aria-label="' + target + '"]');
        control.click();
        const ready = () =>
          control.getAttribute("aria-pressed") === "true" &&
          el(".native").dataset.visible === "true" &&
          el(".native").dataset.render === (mode === "flat" ? "suspended" : "spatial") &&
          el(".status .on");
        await wait(ready);
        if (mode === "minimized") {
          let hidden = false;
          const observer = new MutationObserver(() => {
            if (el('.native[data-visible="false"][data-render="suspended"]') && !el("canvas"))
              hidden = true;
          });
          observer.observe(el(".native"), { attributes: true, childList: true, subtree: true });
          stage(index, mode);
          await wait(() => hidden);
          observer.disconnect();
          await wait(ready);
        } else {
          stage(index, mode);
          // Keep the view stable beyond the driver's one-second settle and six-second sample.
          const start = performance.now() + 1000;
          let last = 0;
          const intervals = [];
          function frame(t) {
            if (t > start + 6000 || intervals.length >= 4000) return;
            if (t >= start) {
              if (last && t > last) intervals.push(t - last);
              last = t;
            }
            requestAnimationFrame(frame);
          }
          requestAnimationFrame(frame);
          await sleep(8500);
          if (!ready() || !intervals.length) throw Error("view");
          intervals.sort((a, b) => a - b);
          const mean = intervals.reduce((a, b) => a + b, 0) / intervals.length;
          const p95 = intervals[Math.ceil(intervals.length * 0.95) - 1];
          stage("frames", index, (1000 / mean).toFixed(2), p95.toFixed(2));
          await sleep(1200);
        }
        index++;
      }
    }
    const { saved, dropped, faults } = await window.__TAURI_INTERNALS__.invoke("snapshot");
    stage("done", saved, dropped, faults);
  } catch (e) {
    stage("failed", e.message.slice(0, 24));
  }
});
