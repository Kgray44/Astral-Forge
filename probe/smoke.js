// Compiled only with the smoke feature. Use real IPC, no debug listener or fixture values.
window.addEventListener("DOMContentLoaded", async () => {
  const step = (s) => {
    document.title = "AF test " + s;
  };
  const el = (s) => document.querySelector(s);
  const wait = async (label, condition) => {
    step(label);
    for (let i = 0; i < 150; i++) {
      if (condition()) return;
      await new Promise((r) => setTimeout(r, 100));
    }
    throw new Error(label);
  };
  const click = (s) => el(s).click();
  // Pass only continuity counters to the hosted driver, never the readings.
  async function checkpoint(stage) {
    const { latest, paused, age } =
      await window.__TAURI_INTERNALS__.invoke("snapshot");
    if (!latest || paused || age >= 3100) throw Error("collector offline");
    return [stage, latest.run, latest.seq, latest.mono].join(" ");
  }
  try {
    const skip = '[aria-label="Skip First Ignition"]';
    await wait("ignition", () => el(skip) || el(".native"));
    if (el(skip)) click(skip);
    await wait(
      "startup",
      () =>
        el(".status .on") && document.querySelectorAll(".node").length === 8,
    );
    const invoke = window.__TAURI_INTERNALS__.invoke.bind(
      window.__TAURI_INTERNALS__,
    );
    const tab = (name) =>
      Array.from(document.querySelectorAll(".workspace button"))
        .find((b) => b.textContent.startsWith(name))
        .click();
    const available = () => {
      const lanes = [...document.querySelectorAll(".comparison .lane")].filter(
        (lane) => lane.querySelector("strong")?.textContent === "Available",
      );
      if (lanes.length > 1) throw Error("ambiguous memory lane");
      return lanes[0];
    };
    const inside = (rect, shown) =>
      shown && rect.width > 0 && rect.height > 0 && rect.left >= 0 &&
      rect.top >= 0 && rect.right <= innerWidth && rect.bottom <= innerHeight;
    const matches = (text, measured, value) => {
      const prefix = [
        "Nearest sample", new Date(measured / 1000).toLocaleTimeString(),
        (measured % 1000000) + " µs", "Good", value + " MiB", "",
      ].join(" · ");
      return text.startsWith(prefix) && /^[1-9]\d* samples$/.test(text.slice(prefix.length));
    };
    const readPoint = async (label) => {
      await wait(label, () => available()?.querySelector("details summary"));
      const lane = available();
      lane.scrollIntoView({ block: "center" });
      const details = lane.querySelector("details");
      if (!details.open) details.querySelector("summary").click();
      await wait(label, () => details.querySelector("pre"));
      const point = JSON.parse(details.querySelector("pre").textContent);
      const { sample, stamp } = point;
      const row = lane.querySelector(":scope > small");
      const measured = stamp.utc_us - sample.age_us;
      row.scrollIntoView({ behavior: "instant", block: "center", inline: "nearest" });
      const shown = !document.hidden && row.checkVisibility({
        opacityProperty: true, visibilityProperty: true,
      });
      const range = document.createRange();
      range.selectNodeContents(row);
      const lines = [...range.getClientRects()].filter((r) => r.width > 0);
      const mode = label === "recorded-available" ? "Prior session" : "Live";
      const pressed = [...document.querySelectorAll('.comparison > .row:first-child button[aria-pressed="true"]')];
      if (
        !lane.isConnected || lane.querySelector('[role="alert"]') ||
        pressed.length !== 1 || pressed[0].textContent.trim() !== mode ||
        !lines.length || !lines.every((r) => inside(r, shown) &&
          [r.left + r.width * 0.05, r.right - r.width * 0.05].every(
            (x) => row.contains(document.elementFromPoint(x, r.top + r.height / 2)),
          )) ||
        point.provider !== "phase1.sentinel" || point.descriptor.id !== "free" ||
        point.descriptor.source !== "GlobalMemoryStatusEx" ||
        sample.id !== "free" || sample.quality !== "Good" ||
        !Number.isFinite(sample.value?.Gauge) ||
        !matches(row.textContent, measured, sample.value.Gauge)
      ) throw Error("Dashboard point mismatch");
      if (matches(row.textContent, measured + 1000000, sample.value.Gauge) ||
          inside(lines[0], false) || inside({ ...lines[0].toJSON(), left: -1 }, true) ||
          inside({ ...lines[0].toJSON(), bottom: innerHeight + 1 }, true))
        throw Error("invalid display accepted");
      return point;
    };
    const activeRun = async () =>
      (await invoke("telemetry", { run: "", after: 0, known: {} })).body.run;
    const selectMemory = async () => {
      tab("Catalog");
      await wait("available-search", () => el(".filter input"));
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(
        el(".filter input"), "GlobalMemoryStatusEx",
      );
      el(".filter input").dispatchEvent(new Event("input", { bubbles: true }));
      const pin = '[aria-label="Pin Available"]';
      await wait("available-pin", () => el(pin));
      if (el(pin).ariaPressed !== "true") click(pin);
      await wait("available-pinned", () => el(pin)?.ariaPressed === "true");
      tab("Dashboard");
      await wait("live-lane", () => el(".comparison h2")?.textContent === "Live comparison");
    };
    const showPrior = async (livePoint) => {
      const { boot, run, utc_us } = livePoint.stamp;
      const nextRun = await activeRun();
      if (!nextRun || nextRun === run) throw Error("session unchanged");
      const stored = await invoke("echo_series", {
        provider: livePoint.provider, id: "free", start: utc_us - 1, end: utc_us,
      });
      const rows = stored.epochs.flatMap((e) => e.batches);
      const saved = rows[0];
      if (
        stored.truncated !== false || rows.length !== 1 ||
        saved.sequence !== livePoint.sequence || saved.generation !== livePoint.generation ||
        saved.provider_version !== livePoint.provider_version || saved.gap !== livePoint.gap ||
        JSON.stringify(saved.stamp) !== JSON.stringify(livePoint.stamp) ||
        saved.samples.length !== 1 ||
        JSON.stringify(saved.samples[0]) !== JSON.stringify(livePoint.sample)
      ) throw Error("live Echo mismatch");
      tab("Dashboard");
      const priorButton = () => [...document.querySelectorAll(".comparison button")]
        .find((b) => b.textContent.trim() === "Prior session");
      await wait("prior-button", priorButton);
      priorButton().click();
      await wait("prior-form", () => el('input[name="until"]'));
      const until = el('input[name="until"]');
      until.valueAsNumber = Math.ceil(utc_us / 1000);
      if (!until.validity.valid) throw Error("invalid replay UTC");
      until.form.requestSubmit();
      const key = JSON.stringify([boot, run]);
      const sessions = () => el('[aria-label="Prior Echo session"]');
      await wait("prior-window", () =>
        !until.isConnected &&
        [...sessions().options].filter((o) => o.value === key).length === 1,
      );
      sessions().value = key;
      sessions().dispatchEvent(new Event("change", { bubbles: true }));
      const replay = await readPoint("recorded-available");
      if (
        sessions().value !== key ||
        el(".comparison h2").textContent !== "Prior session replay" ||
        !available().textContent.includes("Recorded identity") ||
        JSON.stringify(replay) !== JSON.stringify(livePoint) ||
        nextRun !== await activeRun()
      ) throw Error("prior session mismatch");
    };
    if (window.__AF_DISK_RESTART__) {
      const storageKey = "af.ci.restart.reference";
      const reference = localStorage.getItem(storageKey);
      const healthy = async () => {
        for (let n = 0; n < 25; n++) {
          const s = await invoke("snapshot");
          if (
            s.observation?.profile !== "Standard" || s.paused !== false ||
            s.faults !== 0 || s.dropped !== 0 || s.mib !== 128 ||
            ["queue_full", "writer_closed", "append_failed", "failed_ticks"].some(
              (k) => s.losses[k] !== 0,
            )
          ) throw Error("writer health");
          if (s.storage === "Recording · Echo" && s.saved > 0 && s.age < 3100)
            return;
          await new Promise((r) => setTimeout(r, 400));
        }
        throw Error("writer not ready");
      };
      click("nav button:nth-child(3)");
      await wait("signals", () => el(".signal"));
      await selectMemory();
      await healthy();
      const current = await readPoint("disk-live");
      if (await activeRun() !== current.stamp.run) throw Error("run changed");
      // The reference is an assertion input only. The renderer must retrieve
      // the prior sample from echo_series through the production replay path.
      const first = reference === null;
      const point = first ? current : JSON.parse(reference);
      if (first) {
        const end = point.stamp.utc_us;
        let ready = false;
        for (let n = 0; n < 24; n++) {
          const p = await invoke("echo_series", {
            provider: point.provider, id: "free", start: end - 1, end,
          });
          const rows = p.epochs.flatMap((e) => e.batches);
          if (!p.truncated && rows.length === 1 &&
              rows[0].sequence === point.sequence &&
              JSON.stringify(rows[0].stamp) === JSON.stringify(point.stamp) &&
              JSON.stringify(rows[0].samples) === JSON.stringify([point.sample])) {
            ready = true;
            break;
          }
          await new Promise((r) => setTimeout(r, 500));
        }
        if (!ready) throw Error("no commit");
      } else {
        if (current.stamp.run === point.stamp.run) throw Error("same run");
        await showPrior(point);
      }
      await healthy();
      if (await activeRun() !== current.stamp.run) throw Error("run changed");
      if (first) localStorage.setItem(storageKey, JSON.stringify(point));
      else localStorage.removeItem(storageKey);
      // The title carries only a stage label and a digest for the supervisor.
      const digest = await crypto.subtle.digest("SHA-256",
        new TextEncoder().encode(JSON.stringify(point)));
      step((first ? "first " : "second ") + btoa(String.fromCharCode(...new Uint8Array(digest))));
      return;
    }
    const checkStill = () => {
      const bars = document.querySelectorAll(".node i");
      if (!bars.length) throw Error("activity bars missing");
      for (const bar of bars) {
        const style = getComputedStyle(bar, "::after");
        if (style.transitionDuration !== "0s" || style.animationName !== "none")
          throw Error("activity bar motion");
      }
    };
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) checkStill();
    if (document.documentElement.scrollWidth > innerWidth) throw Error("width");
    if (!el("header[data-tauri-drag-region]") ||
        document.querySelectorAll(".caption button").length !== 3)
      throw Error("window controls");
    const desktop = window.__TAURI_INTERNALS__;
    const maximized = () => desktop.invoke("plugin:window|is_maximized", { label: "main" });
    const original = await maximized();
    click(".caption button:nth-child(2)");
    await wait("resize", () => el(original ? '[aria-label="Maximize"]' : '[aria-label="Restore"]'));
    if (await maximized() === original) throw Error("maximize");
    click(".caption button:nth-child(2)");
    await wait("restored", () => el(original ? '[aria-label="Restore"]' : '[aria-label="Maximize"]'));
    click('[aria-label="Startup settings"]');
    const choices = document.querySelectorAll(".versions button");
    if (choices.length !== 4) throw Error("appearance");
    choices[1].click();
    choices[3].click();
    await wait("depth", () => el(".spatial-ui .sun.shell .equator"));
    // Pointer travel should move the raised instruments without tilting the
    // engraved rings. Exercise both centerpieces in the actual WebView.
    async function checkDeck() {
      const deck = el(".platform");
      const plane = deck.closest(".space");
      const projector = deck.querySelector(".projector");
      if (deck.querySelector("linearGradient,radialGradient,filter,[fill^='url'],[stroke^='url']") ||
          getComputedStyle(deck).maskImage !== "none" ||
          getComputedStyle(projector).filter !== "none" ||
          getComputedStyle(el(".equator")).filter !== "none" ||
          getComputedStyle(el(".sun .ring.far")).maskImage !== "none")
        throw Error("unstable platform paint");
      // Ignore the one-time camera move on entering Spatial.
      await Promise.allSettled(plane.getAnimations().filter(a => a.transitionProperty === 'transform').map(a => a.finished));
      const fixed = getComputedStyle(plane).transform;
      for (const x of [.12, .88, .5]) {
        window.dispatchEvent(new PointerEvent("pointermove", {
          pointerType: "mouse", clientX: innerWidth*x, clientY: innerHeight*(1-x)
        }));
        await new Promise(resolve => setTimeout(resolve, 100));
        if (fixed !== getComputedStyle(plane).transform ||
            deck !== el(".platform") || projector !== el(".projector"))
          throw Error("ring plane shifted during parallax");
      }
    }
    await checkDeck();
    choices[0].click();
    await wait("spatial-starforge", () => !el(".sun.shell") && el(".projector"));
    await checkDeck();
    choices[2].click();
    click('[aria-label="Close settings"]');
    await wait("starforge", () => !el(".spatial-ui,.shell") && el(".arrival"));
    const memory = el(".node[data-channel=memory]");
    memory.click();
    await wait("inspect", () => memory.ariaPressed === "true" && !el(".subsystems"));
    memory.dispatchEvent(new MouseEvent("dblclick", { bubbles: true, detail: 2 }));
    await wait("open-device", () => el(".subsystems.memory"));
    click("nav button:first-child");
    click('[aria-label="Replay First Ignition"]');
    await wait("replaying", () => el(skip) || el(".native"));
    await new Promise((r) => setTimeout(r, 1150));
    if (el(skip)) {
      click('[aria-label="Pause"]');
      await wait("interrupted", () => el(".ignition.paused"));
      click('[aria-label="Resume"]');
      await wait("playing", () => el(".ignition:not(.paused)"));
      click(skip);
    }
    await wait("released", () => el(".status .on") && !el(".movie"));
    for (const n of ["release", "textures"]) {
      const count = el(".native").dataset[n];
      if (count !== undefined && count !== "0") throw Error(n);
    }
    let hidden = false;
    const hideObserver = new MutationObserver(() => {
      if (el('[data-visible="false"][data-render=suspended]') && !el("canvas"))
        hidden = true;
    });
    hideObserver.observe(el(".native"), {
      attributes: true,
      childList: true,
      subtree: true,
    });
    await wait(await checkpoint("hide"), () => hidden);
    hideObserver.disconnect();
    await wait("shown", () => el('[data-visible="true"]') && el(".status .on"));
    const atlas = el("nav button:nth-child(2)");
    atlas.focus();
    if (document.activeElement !== atlas) throw Error("focus");
    atlas.click();
    await wait("atlas", () => el(".subsystems"));
    click('[aria-label="CPU"]');
    click('[aria-label="Flat"]');
    await wait(
      "flat",
      () => el(".flat") && el("[data-render=suspended]") && !el("canvas"),
    );
    checkStill();
    click('[aria-label="Spatial"]');
    click("nav button:nth-child(3)");
    await wait("signals", () => el(".signal"));
    const input = el(".filter input");
    Object.getOwnPropertyDescriptor(
      HTMLInputElement.prototype,
      "value",
    ).set.call(input, "die");
    input.dispatchEvent(new Event("input", { bubbles: true }));
    await wait(
      "search",
      () =>
        document.querySelectorAll(".signal").length === 1 &&
        el(".signal").textContent.includes("Unsupported"),
    );
    tab("Dashboard");
    await wait("dashboard", () => el(".comparison .lane"));
    Array.from(document.querySelectorAll(".comparison button"))
      .find((b) => b.textContent.trim() === "History")
      .click();
    await wait("echo", () =>
      Array.from(document.querySelectorAll(".lane")).some((l) =>
        /[1-9][0-9]* samples/.test(l.textContent),
      ),
    );
    // Match a real Windows gauge through two separately requested native
    // projections. Never place identifiers or measurements in the window title.
    const hot = await invoke("telemetry", { run: "", after: 0, known: {} });
    const core = hot.body.frames
      .map((f) => f.batch)
      .find(
        (b) =>
          b.provider === "phase1.sentinel" &&
          b.samples.some(
            (s) =>
              s.id === "free" &&
              s.quality === "Good" &&
              Number.isFinite(s.value?.Gauge),
          ),
      );
    if (!core) throw Error("missing Windows memory sample");
    const page = await invoke("echo_series", {
      provider: core.provider,
      id: "free",
      start: core.stamp.utc_us - 1,
      end: core.stamp.utc_us,
    });
    const echo = page.epochs
      .flatMap((e) => e.batches)
      .find(
        (b) =>
          b.generation === core.generation &&
          b.stamp.run === core.stamp.run &&
          b.sequence === core.sequence,
      );
    const sample = core.samples.find((s) => s.id === "free");
    if (
      !echo ||
      echo.stamp.mono_us !== core.stamp.mono_us ||
      echo.stamp.utc_us !== core.stamp.utc_us ||
      echo.samples[0].quality !== sample.quality ||
      echo.samples[0].value.Gauge !== sample.value.Gauge
    )
      throw Error("Echo sequence mismatch");
    tab("Observation");
    await wait(
      "provider",
      () =>
        el(".provider-state") &&
        Array.from(document.querySelectorAll(".provider-state")).some(
          (r) =>
            r.textContent.includes("phase1.sentinel") &&
            r.textContent.includes("Active"),
        ),
    );
    // This feature build refuses elevation in native IPC before UAC or ETW.
    // Exercise the real selector, review action, and visible denial.
    const profile = '[aria-label="Observation profile"]';
    const setProfile = async (value) => {
      const picker = el(profile);
      picker.value = value;
      picker.dispatchEvent(new Event("change", { bubbles: true }));
      await wait(
        "select-profile",
        () => !el(".observation .row button").disabled,
      );
      click(".observation .row button");
    };
    if (el(".etw-review")) throw Error("trace offered by default");
    await setProfile("DeepTrace");
    await wait("etw-choice", () => el(".etw-review button:not(:disabled)"));
    const trace = el('[aria-label="ETW profile"]');
    if (trace.options.length !== 9) throw Error("profile count");
    trace.value = "Scheduling";
    trace.dispatchEvent(new Event("change", { bubbles: true }));
    await wait("etw-scheduling", () =>
      el(".etw-review").textContent.includes("Thread switches"),
    );
    click(".etw-review button");
    await wait("etw-denial", () =>
      el(".etw-review [role=status]").textContent.includes("Access denied"),
    );
    if (!el(profile).querySelector('option[value="Graphics"]')) throw Error("Missing Graphics");
    if (!el(profile).querySelector('option[value="Windows"]')) throw Error("Missing Windows");
    trace.value = "Lifecycle";
    trace.dispatchEvent(new Event("change", { bubbles: true }));
    await wait("etw-cleared", () => !el(".etw-review [role=status]").textContent);
    click('.etw-review button[aria-describedby="etw-windows-once"]');
    await wait("etw-windows-denied", () =>
      el(".etw-review [role=status]").textContent.includes("Access denied"),
    );
    await setProfile("Standard");
    await wait("etw-closed", () => !el(".etw-review") && el(".status .on"));
    tab("Catalog");
    step("explorer-cost");
    await new Promise((r) => setTimeout(r, 8500));
    click("nav button:nth-child(4)");
    await wait("history", () => el(".archive"));
    click("nav button:first-child");
    await wait("core", () => el(".space"));
    await wait(
      "stale",
      () =>
        el(".status strong").textContent === "Stale" &&
        el("[data-render=suspended]") &&
        !el("canvas"),
    );
    await wait("reconnected", () => el(".status .on"));
    const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
    let suspended = false;
    const observer = new MutationObserver(() => {
      if (el('[data-visible="false"][data-render=suspended]') && !el("canvas"))
        suspended = true;
    });
    observer.observe(el(".native"), {
      attributes: true,
      childList: true,
      subtree: true,
    });
    await wait("minimize", () => suspended);
    observer.disconnect();
    await wait(
      "restore",
      () =>
        !document.hidden &&
        el('[data-visible="true"]') &&
        (reduced || el("[data-render=spatial]")),
    );
    await wait("pause", () => el(".status strong").textContent === "Paused");
    await wait("resume", () => el(".status .on"));
    // Allow a new sampler epoch to settle after an intentional tray pause.
    await new Promise((r) => setTimeout(r, 2200));
    // Exercise the actual policy controls after the timing windows. The
    // background continuity check starts from the final Standard run.
    click("nav button:nth-child(3)");
    await wait("settings", () => el(".workspace button"));
    tab("Observation");
    const form = '.observation select[aria-label="Observation profile"]';
    await wait("settings", () => el(form));
    await new Promise((r) => setTimeout(r, 750));
    const apply = async (name) => {
      const control = el(form);
      control.value = name;
      control.dispatchEvent(new Event("change", { bubbles: true }));
      const button = () =>
        Array.from(document.querySelectorAll(".observation button")).find(
          (b) => b.textContent.trim() === "Apply profile",
        );
      await wait("choose-" + name, () => !button().disabled);
      button().click();
      await wait(
        "apply-" + name,
        () => el(".observation h2").textContent === name,
      );
    };
    // The ordinary in-memory smoke test compares two profile epochs.
    await selectMemory();
    const livePoint = await readPoint("live-available");
    const { run } = livePoint.stamp;
    if (!run || run !== await activeRun()) throw Error("wrong live session");
    tab("Observation");
    await wait("settings", () => el(form));
    const prior = (await invoke("snapshot")).latest.run;
    await apply("Dormant");
    await wait(
      "quiet",
      () =>
        el(".status strong").textContent.includes("Dormant") &&
        !el(".provider-state .ok"),
    );
    if (
      (await invoke("snapshot")).latest ||
      (await invoke("explorer_manifest")).length
    )
      throw Error("dormant still publishing");
    await apply("Engineering");
    await wait("active", () => el(".provider-state .ok") && el(".status .on"));
    const display = Array.from(
      document.querySelectorAll(".observation button"),
    ).find((b) => b.textContent.trim() === "Read display");
    display.click();
    const outcome = () => el(".observation p[role=status]").textContent;
    await wait("display", () => outcome().startsWith("Display"));
    const acquired = outcome().includes("signals received");
    if (
      !acquired &&
      !/^Display · (Denied|Unsupported|Unavailable)$/.test(outcome())
    )
      throw Error("display worker " + outcome().split(" · ")[1]?.slice(0, 12));
    const fresh = await invoke("telemetry", { run: "", after: 0, known: {} });
    const batch = fresh.body.frames
      .map((f) => f.batch)
      .find((b) => b.provider === "windows.display");
    if (acquired !== !!batch) throw Error("display subscription");
    if (acquired) {
      const source = (await invoke("explorer_manifest")).find(
        (v) => v.provider === batch.provider,
      );
      const selected = await invoke("explorer_live", {
        provider: batch.provider,
        revision: source.revision,
        id: batch.samples[0].id,
      });
      if (
        selected?.body.sequence !== batch.sequence ||
        selected.body.samples.length !== 1
      )
        throw Error("display projection");
    }
    step(acquired ? "display-read" : "display-unavailable");
    await new Promise((r) => setTimeout(r, 500));
    await apply("Standard");
    await wait(
      "standard",
      () => el(".provider-state .ok") && el(".status .on"),
    );
    if ((await invoke("snapshot")).latest.run === prior)
      throw Error("policy epoch reused");
    if (acquired) {
      const archived = await invoke("echo_series", {
        provider: batch.provider,
        id: batch.samples[0].id,
        start: batch.stamp.utc_us - 1,
        end: batch.stamp.utc_us,
      });
      const restored = archived.epochs
        .flatMap((e) => e.batches)
        .find(
          (b) =>
            b.stamp.run === batch.stamp.run && b.sequence === batch.sequence,
        );
      if (
        JSON.stringify(restored?.samples[0]) !==
        JSON.stringify(batch.samples[0])
      )
        throw Error("display persistence");
    }
    await showPrior(livePoint);
    step("prior-matched");
    await new Promise((resolve) => setTimeout(resolve, 350));
    step(await checkpoint("done"));
  } catch (e) {
    step("failed " + e.message.slice(0, 30));
  }
});
