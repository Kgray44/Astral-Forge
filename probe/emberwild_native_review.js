// Smoke binary on a disposable Windows runner only. Preserve the canvas
// for four stills in this separate process, never in a cost comparison.
(() => {
  const original = HTMLCanvasElement.prototype.getContext;
  HTMLCanvasElement.prototype.getContext = function (kind, options) {
    if (kind === "webgl2" && this.closest(".ew-canvas"))
      return original.call(this, kind, {
        ...options,
        preserveDrawingBuffer: true,
      });
    return original.call(this, kind, options);
  };
  window.addEventListener("DOMContentLoaded", async () => {
    let step = "open";
    const q = (s) => document.querySelector(s);
    const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
    const invoke = (name, args) =>
      window.__TAURI_INTERNALS__.invoke(name, args);
    const ready = () => q(".native[data-visible=true] .status .on");
    const canvas = () => q(".ew-canvas canvas[data-frame]");
    const picker = () => q('[aria-label="Inspect artifact"]');
    const button = (label) =>
      Array.from(
        document.querySelectorAll(
          ".ew-view button, nav button, header .ew-workshop",
        ),
      ).find((b) => b.textContent.trim() === label);
    const check = (ok) => {
      if (!ok) throw Error();
    };
    const wait = async (test) => {
      const end = performance.now() + 18000;
      while (!test()) {
        check(performance.now() < end);
        await sleep(100);
      }
    };
    const capture = async (frame, page) => {
      step = "view" + frame;
      await wait(() => ready() && q('[data-route="' + page + '"]') && canvas());
      await sleep(2200);
      check(!q(".ew-ledger,.ew-failure,.ew-index") && ready());
      const c = canvas(),
        gl = c.getContext("webgl2");
      check(
        gl.getContextAttributes().preserveDrawingBuffer && !gl.isContextLost(),
      );
      // Inspect a small sample for contrast before exporting this WebGL
      // surface. No DOM or desktop pixels are read.
      const small = document.createElement("canvas");
      small.width = small.height = 24;
      const ctx = small.getContext("2d");
      ctx.drawImage(c, 0, 0, 24, 24);
      const rgb = ctx
        .getImageData(0, 0, 24, 24)
        .data.filter((_, i) => i % 4 !== 3);
      check(Math.max(...rgb) - Math.min(...rgb) > 45);
      const uri = c.toDataURL("image/jpeg", 0.95);
      check(uri.startsWith("data:image/jpeg;base64,"));
      step = "save" + frame;
      await invoke("smoke_woodland", { frame, jpeg: uri.split(",")[1] });
    };
    try {
      await wait(() => q('[aria-label="Skip First Ignition"]') || q(".native"));
      q('[aria-label="Skip First Ignition"]')?.click();
      await wait(ready);
      if (q(".native[data-universe=emberwild]")) {
        step = "retained";
        await wait(
          () => q(".ew-index button") && button("Woodland") && !q(".ew-canvas"),
        );
        document.title = "AF test captures restored";
        return;
      }
      step = "enter";
      q('button[aria-label="Presentation universe"]').click();
      await wait(() => q('dialog[open] [data-universe-option="emberwild"]'));
      q('[data-universe-option="emberwild"]').click();
      await wait(() => canvas() || q(".ew-failure"));
      const opt = q("[data-enable-software]");
      if (opt) opt.click();
      await wait(
        () => canvas() || (!q("[data-enable-software]") && q(".ew-failure")),
      );
      if (!canvas()) {
        check(
          q(".ew-index button") &&
            q(".ew-failure").textContent.startsWith(
              "WebGL 2 or scene resources unavailable",
            ),
        );
        document.title = "AF test captures unavailable";
        return;
      }
      check(
        q('[aria-label="Quality"]').value === "Balanced" && !picker().value,
      );
      const initial = (await invoke("snapshot")).latest.seq;
      await capture(0, 0);
      button("Heart of the Forge").click();
      await capture(1, 0);
      button("Show artifacts").click();
      button("Archive").click();
      await capture(2, 1);
      step = "reading";
      picker().value = "memory";
      picker().dispatchEvent(new Event("change", { bubbles: true }));
      await wait(() => q(".ew-ledger strong") && canvas()?.dataset.selectionMs);
      let matched = false;
      for (let i = 0; i < 35 && !matched; i++) {
        const b = (await invoke("snapshot")).latest,
          m = b.metrics.memory;
        matched =
          b.seq > initial &&
          m.value != null &&
          q(".ew-ledger").textContent.includes(new Date(b.utc).toISOString()) &&
          q(".ew-ledger strong").textContent === m.value + " " + m.unit;
        if (!matched) await sleep(300);
      }
      check(matched);
      const ms = Number(canvas().dataset.selectionMs);
      check(Number.isFinite(ms) && ms >= 0 && ms < 18000);
      button("Workshop").click();
      await wait(() => button("View bench"));
      button("View bench").click();
      await capture(3, 4);
      step = "folio";
      button("Folio").click();
      await wait(() => q(".ew-folio") && !q(".ew-canvas"));
      await sleep(1500);
      document.title = "AF test captures verified " + ms;
    } catch {
      document.title = "AF test captures failed " + step;
    }
  });
})();
