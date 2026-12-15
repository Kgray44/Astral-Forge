// Smoke build only. Set a controlled presentation preference in this one
// disposable document. The normal smoke run still follows Windows unchanged.
(() => {
  const query = "(prefers-reduced-motion: reduce)";
  const media = window.matchMedia.bind(window);
  const emulate = media(query).matches;
  if (emulate) {
    window.matchMedia = (q) => media(q === query ? "not all" : q);
  }
  window.addEventListener("DOMContentLoaded", async () => {
    const el = (s) => document.querySelector(s);
    const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
    const stage = (...parts) => {
      document.title = "AF test cost " + parts.join(" ");
    };
    async function wait(check, label) {
      for (let i = 0; i < 160; i++) {
        if (check()) return;
        await sleep(100);
      }
      const host = el(".native");
      throw Error(
        [label, host?.dataset.render, host?.dataset.visible].join("/"),
      );
    }
    try {
      const skip = '[aria-label="Skip First Ignition"]';
      await wait(() => el(skip) || el(".native"), "open");
      if (emulate) {
        // Mirror the same preference for the bundled motion stylesheet.
        for (const sheet of document.styleSheets) {
          for (const rule of sheet.cssRules) {
            if (rule instanceof CSSMediaRule && rule.conditionText === query)
              rule.media.mediaText = "not all";
          }
        }
      }
      el(skip)?.click();
      await wait(() => el(".status .on"), "live");
      await sleep(4000);
      const clouds = () => getComputedStyle(el(".camera"), "::before");
      const frozen = () =>
        clouds().animationName === "none" &&
        getComputedStyle(el(".camera"), "::after").animationName === "none";
      if (!el('.node[data-channel="temp"]') || el('.node[data-channel="zone"]'))
        throw Error("temperature identity");
      // An animated transform alone could pass even if packaging lost a plate.
      await Promise.all(["ion", "veil", "stars"].map((name) => {
        const image = new Image();
        image.src = name + ".png";
        return image.decode();
      }));
      const first = clouds().transform;
      await sleep(350);
      if (clouds().animationName !== "cloudDrift" || clouds().transform === first)
        throw Error("cloud motion stalled");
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
            el(".native").dataset.render ===
              (mode === "flat" ? "suspended" : "spatial") &&
            el(".status .on");
          await wait(ready, mode);
          if (mode === "flat") {
            if (!frozen()) throw Error("flat cloud animation");
            const style = getComputedStyle(el(".node i"), "::after");
            if (
              style.transitionDuration !== "0s" ||
              style.animationName !== "none"
            )
              throw Error("flat activity animation");
          }
          if (mode === "minimized") {
            let hidden = false;
            const observer = new MutationObserver(() => {
              if (
                el('.native[data-visible="false"][data-render="suspended"]') &&
                !el("canvas") && frozen()
              )
                hidden = true;
            });
            observer.observe(el(".native"), {
              attributes: true,
              childList: true,
              subtree: true,
            });
            stage(index, mode);
            await wait(() => hidden, "hide");
            observer.disconnect();
            await wait(ready, "restore");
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
            const mean =
              intervals.reduce((a, b) => a + b, 0) / intervals.length;
            const p95 = intervals[Math.ceil(intervals.length * 0.95) - 1];
            stage("frames", index, (1000 / mean).toFixed(2), p95.toFixed(2));
            await sleep(1200);
          }
          index++;
        }
      }
      const { saved, dropped, faults } =
        await window.__TAURI_INTERNALS__.invoke("snapshot");
      stage("done", saved, dropped, faults, Number(emulate));
    } catch (e) {
      stage("failed", e.message.slice(0, 24));
    }
  });
})();
