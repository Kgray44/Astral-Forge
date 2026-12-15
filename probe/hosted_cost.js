// Hosted smoke only. Measure a real WebView with no DevTools port or page driver.
// Match the Phase 1 controlled-motion comparison in this disposable
// document only. The separate native smoke journey follows Windows.
(() => {
  const query = "(prefers-reduced-motion: reduce)";
  const media = window.matchMedia.bind(window);
  const emulate = media(query).matches;
  if (emulate) window.matchMedia = (q) => media(q === query ? "not all" : q);
  window.addEventListener("DOMContentLoaded", async () => {
    const show = (stage) => {
      document.title = "AF test " + stage;
    };
    const find = (selector) => document.querySelector(selector);
    const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
    const wait = async (label, test) => {
      const deadline = performance.now() + 22000;
      while (!test()) {
        if (performance.now() > deadline) throw Error(label + " timeout");
        await sleep(100);
      }
    };
    try {
      // A separate hosted test brackets a destroyed window with these
      // untimed checkpoints. Only continuity counters reach the controller.
      const invoke = window.__TAURI_INTERNALS__.invoke.bind(window.__TAURI_INTERNALS__);
      const start = performance.now();
      let state;
      do {
        state = await invoke("snapshot");
        if (state.latest) break;
        await sleep(100);
      } while (performance.now() - start < 8000);
      if (
        state.observation?.profile !== "Standard" || !state.latest ||
        typeof state.paused !== "boolean" || state.dropped !== 0 || state.faults !== 0 ||
        ![state.latest.run, state.latest.seq, state.latest.mono, state.saved, state.age].every(
          (n) => Number.isSafeInteger(n) && n >= 0,
        ) || (!state.paused && state.age >= 3100)
      ) throw Error("invalid tray checkpoint");
      const { run, seq, mono } = state.latest;
      show(["tick", Number(state.paused), run, seq, mono, state.saved].join(" "));
      if (state.paused) return;
      await sleep(1800);
      await wait(
        "ignition",
        () => find('[aria-label="Skip First Ignition"]') || find(".native"),
      );
      if (emulate) {
        for (const sheet of document.styleSheets) {
          for (const rule of sheet.cssRules) {
            if (rule instanceof CSSMediaRule && rule.conditionText === query)
              rule.media.mediaText = "not all";
          }
        }
      }
      find('[aria-label="Skip First Ignition"]')?.click();
      await wait("live", () => find(".native .status .on"));
      await sleep(4000);
      const clouds = () => getComputedStyle(find(".camera"), "::before");
      const frozen = () =>
        clouds().animationName === "none" &&
        getComputedStyle(find(".camera"), "::after").animationName === "none";
      if (!find('.node[data-channel="temp"]') || find('.node[data-channel="zone"]'))
        throw Error("temperature identity");
      // Do not count a fallback view as an animated one.
      const spatial = find(".native .motion") ? "spatial" : "static";
      if (spatial === "spatial") {
        const first = clouds().transform;
        await sleep(350);
        if (clouds().animationName !== "cloudDrift" || clouds().transform === first)
          throw Error("cloud motion stalled");
      }
      show("policy " + (emulate ? "emulated " : "native ") + spatial);
      await sleep(1000);
      const modes = [spatial, "flat", "minimized"];
      let arm = 0;
      for (let shift = 0; shift < 3; shift++) {
        for (const mode of [...modes.slice(shift), ...modes.slice(0, shift)]) {
          const label = mode === "flat" ? "Flat" : "Spatial";
          const render =
            mode === "flat" || spatial === "static" ? "suspended" : "spatial";
          const ready = () =>
            find(
              '.native[data-visible="true"][data-render="' +
                render +
                '"] .status .on',
            ) && find('button[aria-label="' + label + '"][aria-pressed=true]');
          const name = ++arm + " " + mode;
          await wait("visible", () =>
            find('.native[data-visible="true"] .status .on'),
          );
          find('button[aria-label="' + label + '"]').click();
          await wait(name, ready);
          if (mode === "flat") {
            if (!frozen()) throw Error("flat cloud animation");
            const style = getComputedStyle(find(".node i"), "::after");
            if (
              style.transitionDuration !== "0s" ||
              style.animationName !== "none"
            )
              throw Error("flat activity animation");
          }
          if (mode === "minimized") {
            // Match the native controller's arm number. Keep watching until
            // restore, without a timer polling the minimized document.
            await new Promise((resolve, reject) => {
              let acknowledged = false;
              const finish = (error) => {
                clearTimeout(timeout);
                observer.disconnect();
                if (error) reject(error);
                else resolve();
              };
              const observer = new MutationObserver(() => {
                try {
                  const stopped =
                    find('.native[data-visible="false"][data-render="suspended"]') &&
                    !find("canvas") &&
                    frozen();
                  if (stopped && !acknowledged) {
                    acknowledged = true;
                    show(arm + " suspended");
                  } else if (acknowledged && !stopped) {
                    // Never re-acknowledge this arm. An early change must
                    // invalidate the native controller's current window.
                    show(arm + " restoring");
                    finish();
                  }
                } catch (error) {
                  finish(error);
                }
              });
              const timeout = setTimeout(
                () => finish(Error("suspend cycle timeout")),
                22000,
              );
              observer.observe(document.body, {
                attributes: true,
                childList: true,
                subtree: true,
              });
              show(name);
            });
            await wait("restore", ready);
            continue;
          }
          show(name);
          const times = [],
            begin = performance.now();
          await new Promise((resolve, reject) => {
            function tick(t) {
              if (document.hidden || !ready())
                return reject(Error("lost view"));
              if (t - begin > 9000) return resolve();
              if (t - begin >= 1000 && t - begin < 7000 && times.length < 4000)
                times.push(t);
              requestAnimationFrame(tick);
            }
            requestAnimationFrame(tick);
          });
          const delta = times
            .slice(1)
            .map((t, i) => t - times[i])
            .sort((a, b) => a - b);
          const rate = delta.length
            ? (1000 * delta.length) / (times.at(-1) - times[0])
            : 0;
          show(
            "timing " +
              arm +
              " " +
              rate.toFixed(1) +
              " " +
              (delta[Math.ceil(0.95 * delta.length) - 1] ?? 0).toFixed(1),
          );
          await sleep(650);
        }
      }
      const { saved, dropped, faults } =
        await window.__TAURI_INTERNALS__.invoke("snapshot");
      show("counts " + saved + " " + dropped + " " + faults);
    } catch (e) {
      show("failed " + e.message.slice(0, 28));
    }
  });
})();
