// Included by the smoke binary only. Keep title receipts short and numeric.
// No recording path, machine identity, sensor value or raw exception leaves this document.
(() => {
  // Same reader projection as native/src/archive.rs, independently
  // compared with the stored batch. Report only counts, never the data.
  function checkSeries(first, points, epochs) {
    const requireMatch = (value) => {
      if (!value) throw Error("Core series mismatch");
    };
    const rows = new Map();
    const boot = "phase1." + first.boot;
    const run = boot + "." + first.run;
    for (const { catalog, batches } of epochs) {
      const d = catalog.metrics[0];
      requireMatch(
        catalog.provider === "phase1.sentinel" &&
          catalog.metrics.length === 1 &&
          d.id === "memory" &&
          d.class === "Derived",
      );
      for (const b of batches) {
        requireMatch(
          b.provider === catalog.provider &&
            b.generation === catalog.generation &&
            b.provider_version === catalog.provider_version &&
            b.stamp.boot === boot &&
            b.stamp.run === run &&
            b.samples.length === 1 &&
            b.samples[0].id === d.id &&
            !rows.has(b.sequence),
        );
        rows.set(b.sequence, { b, d });
      }
    }
    let marked = 0, initial = 0, epoch = 0, spacing = 0, clock = 0,
      missing = 0, unknown = 0, invalid = 0, maxInterval = 0;
    for (const p of points) {
      const { b, d } = rows.get(p.seq) ?? {};
      requireMatch(!!b && !!p.metric);
      const s = b.samples[0];
      const quality = s.quality === "Good"
        ? "Derived"
        : ["Unsupported", "Denied", "Reset", "Stale"].includes(s.quality)
          ? s.quality
          : "Missing";
      requireMatch(
        p.run === first.run &&
          p.utc * 1000 === b.stamp.utc_us &&
          p.gap === b.gap &&
          p.metric.quality === quality &&
          ["unit", "source", "device", "name"].every((k) => p.metric[k] === d[k]) &&
          s.age_us === 0 &&
          Number.isSafeInteger(s.interval_us) &&
          s.interval_us >= 0 &&
          (s.quality === "Good"
            ? Number.isFinite(s.value?.Gauge) && p.metric.value === s.value.Gauge
            : s.value === null && p.metric.value === null),
      );
      if (quality !== "Derived") invalid++;
      const before = rows.get(p.seq - 1)?.b;
      const start = p.seq === 1;
      if (start) requireMatch(s.interval_us === 0);
      if (before)
        requireMatch(b.stamp.mono_us - before.stamp.mono_us === s.interval_us);
      const changed = before && before.generation !== b.generation;
      const late = !start && (s.interval_us < 500000 || s.interval_us > 2100000);
      const drift = before &&
        Math.abs(b.stamp.utc_us - before.stamp.utc_us - s.interval_us) > 500000;
      maxInterval = Math.max(maxInterval, s.interval_us);
      if (start || changed || late || drift) requireMatch(p.gap);
      if (!p.gap) continue;
      marked++;
      // These signals can coincide. Don't force them into one category.
      if (start) initial++;
      if (changed) epoch++;
      if (late) spacing++;
      if (drift) clock++;
      if (!start && !before) missing++;
      if (!start && !changed && !late && !drift) unknown++;
    }
    return [points.length, marked, initial, epoch, spacing, clock, missing,
      unknown, invalid, Math.round(maxInterval / 1000)];
  }
  if (typeof window === "undefined") return checkSeries;
  const reduce = "(prefers-reduced-motion: reduce)";
  const media = window.matchMedia.bind(window);
  const emulated = media(reduce).matches;
  if (emulated) window.matchMedia = (q) => media(q === reduce ? "not all" : q);
  window.addEventListener("DOMContentLoaded", async () => {
    let step = "startup";
    const find = (q) => document.querySelector(q);
    const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
    const now = () => performance.now();
    const ensure = (ok) => {
      if (!ok) throw Error();
    };
    const show = (...fields) => {
      const title = "AF test " + fields.join(" ");
      ensure(title.length < 64);
      document.title = title;
    };
    const wait = async (test) => {
      const deadline = now() + 22000;
      while (!test()) {
        ensure(now() < deadline);
        await sleep(70);
      }
    };
    const app = () => find(".native");
    const shown = () => !document.hidden && app()?.dataset.visible === "true";
    const visible = () => shown() && find(".native .status .on");
    const grove = () => app()?.dataset.universe === "emberwild";
    const canvas = () => find(".ew-canvas canvas");
    const quality = () => find('select[aria-label="Quality"]');
    const picker = () => find('select[aria-label="Inspect artifact"]');
    const mode = () => {
      if (
        !shown() ||
        !grove() ||
        !picker()?.querySelector('option[value="memory"]')
      )
        return;
      if (find(".ew-failure") && find(".ew-index button")) return "folio";
      const c = canvas();
      if (!c || !(Number(c.dataset.frame) > 0)) return;
      if (c.dataset.lifecycle === "running") return "running";
      if (c.dataset.lifecycle === "on demand") return "static";
    };
    const select = (element, value) => {
      element.value = value;
      element.dispatchEvent(new Event("change", { bubbles: true }));
    };
    const invoke = (cmd, args) => window.__TAURI_INTERNALS__.invoke(cmd, args);
    async function change(world) {
      step = "switch";
      const old = canvas(),
        start = now();
      find('button[aria-label="Presentation universe"]').click();
      await wait(() =>
        find('dialog[open] button[data-universe-option="' + world + '"]'),
      );
      find('dialog[open] button[data-universe-option="' + world + '"]').click();
      await wait(() =>
        world === "emberwild"
          ? visible() && mode()
          : visible() &&
            app()?.dataset.universe === "astral" &&
            find(".camera") &&
            !canvas(),
      );
      if (old) ensure(!old.isConnected && old.dataset.lifecycle === "released");
      return Math.round(now() - start);
    }

    // Observe changes to the frame counter after renderer.render returns.
    // This measures draw submission, never GPU completion or display refresh.
    // a six-second interval after one second of settling, plus two seconds of
    // margin for the external process-tree observation to finish.
    async function measure(arm, profile) {
      step = "profile" + arm;
      const start = now(),
        old = canvas(),
        replacing = quality().value !== profile;
      if (replacing) select(quality(), profile);
      await wait(
        () =>
          app().dataset.profile === profile &&
          quality()?.value === profile &&
          (!replacing || !old || !old.isConnected) &&
          visible() &&
          mode(),
      );
      const setup = Math.round(now() - start),
        c = canvas(),
        kind = mode();
      if (kind === "folio") {
        // Display availability can vary on hosted workers. A shader,
        // asset-loading or subsequent frame failure is still a regression.
        step = "fallback" + arm;
        const notice = find(".ew-failure");
        ensure(
          notice.getClientRects().length &&
            find(".ew-index button").getClientRects().length,
        );
        ensure(
          notice.textContent.startsWith(
            "WebGL 2 or scene resources unavailable",
          ),
        );
      }
      // An aging reading is a data-quality failure, independent of whether
      // this is the same visible scene. Never count an affected arm as clean.
      const issue = () =>
        !shown()
          ? "hidden"
          : c !== canvas()
            ? "replaced"
            : app().dataset.profile !== profile
              ? "setting"
              : mode() !== kind
                ? "lifecycle"
                : "";
      const frames = [];
      const begin = now();
      let invalid = "",
        unavailable = 0;
      const observer = new MutationObserver(() => {
        const t = now() - begin;
        if (t >= 1000 && t < 7000 && frames.length < 2000) frames.push(t);
      });
      if (kind !== "folio")
        observer.observe(c, {
          attributes: true,
          attributeFilter: ["data-frame"],
        });
      let priorCheck = begin,
        firstMiss,
        checks = 0,
        oldest = -1,
        slowest = -1;
      const bounded = (value) =>
        Number.isFinite(Number(value))
          ? Math.min(999999, Math.max(0, Math.round(Number(value))))
          : -1;
      const monitor = setInterval(() => {
        const t = now();
        invalid ||= issue();
        if (t - begin >= 1000 && t - begin < 7000) {
          checks++;
          oldest = Math.max(oldest, bounded(app()?.dataset.displayedAgeMs));
          slowest = Math.max(slowest, bounded(app()?.dataset.transitMs));
        }
        if (!visible()) {
          unavailable++;
          // Only an allowlisted status and bounded timings leave the worker.
          const status = find(".native .status strong")?.textContent;
          firstMiss ??= [
            [
              "Stale",
              "Disconnected",
              "Waiting",
              "Paused",
              "Dormant",
              "Incompatible",
            ].includes(status)
              ? status
              : "Unknown",
            bounded(t - begin),
            bounded(app()?.dataset.displayedAgeMs),
            bounded(app()?.dataset.transitMs),
            bounded(t - priorCheck),
          ];
        }
        priorCheck = t;
      }, 250);
      step = "measure" + arm;
      show("EW", arm, profile, kind, setup);
      try {
        await sleep(9000);
      } finally {
        observer.disconnect();
        clearInterval(monitor);
      }
      invalid ||= issue();
      step = (invalid || "visibility") + arm;
      ensure(!invalid);
      step = "draws" + arm;
      ensure(kind !== "running" || frames.length > 0);
      const intervals = frames
        .slice(1)
        .map((n, i) => n - frames[i])
        .sort((a, b) => a - b);
      const p95 = intervals[Math.ceil(0.95 * intervals.length) - 1];
      step = "counters" + arm;
      const result = await snapshot();
      show(
        "EW",
        "draw",
        arm,
        frames.length,
        p95 == null ? "na" : p95.toFixed(1),
        result.acquisition_us ?? "na",
        c?.dataset.acceleration === "software" ? "sw" : "na",
        unavailable,
        checks,
        oldest,
        slowest,
      );
      await sleep(900);
      if (firstMiss) {
        show("EW", "miss", arm, ...firstMiss);
        await sleep(900);
      }
      step = "fresh" + arm;
      await wait(visible);
    }

    async function background() {
      step = "minimize";
      const before = await snapshot(),
        publication = Number(app().dataset.publication),
        prior = canvas(),
        kind = mode();
      await new Promise((resolve, reject) => {
        let stopped = false,
          count;
        const end = (ok) => {
          clearTimeout(timer);
          observer.disconnect();
          ok ? resolve() : reject(Error());
        };
        const timer = setTimeout(() => end(false), 22000);
        const observer = new MutationObserver(() => {
          const hidden = app()?.dataset.visible === "false";
          if (
            !stopped &&
            hidden &&
            (kind === "folio" || prior?.dataset.lifecycle === "suspended")
          ) {
            count = prior?.dataset.frame;
            stopped = true;
            show(9, "suspended");
          } else if (
            stopped &&
            hidden &&
            (prior?.dataset.frame !== count ||
              (kind !== "folio" && prior?.dataset.lifecycle !== "suspended"))
          )
            end(false);
          else if (stopped && !hidden) {
            show(9, "restoring");
            end(true);
          }
        });
        observer.observe(document.body, {
          attributes: true,
          childList: true,
          subtree: true,
        });
        show(9, "minimized");
      });
      step = "restore";
      await wait(
        () =>
          visible() &&
          Number(app().dataset.publication) > publication &&
          mode() === kind &&
          (kind === "folio" || canvas() === prior),
      );
      const after = await snapshot();
      ensure(after.latest.seq >= before.latest.seq + 2);
    }

    let first, latest;
    async function snapshot() {
      const data = await invoke("snapshot");
      const b = data.latest;
      ensure(
        b &&
          !data.paused &&
          data.observation.profile === "Standard" &&
          data.saved === data.echo_batches &&
          !data.dropped &&
          !data.faults &&
          Object.values(data.losses).every((x) => x === 0),
      );
      if (latest) ensure(latest.run === b.run && latest.seq <= b.seq);
      first ??= b;
      latest = b;
      return data;
    }
    async function verifyInspector() {
      step = "select-memory";
      select(picker(), "memory");
      const details = () =>
        [...document.querySelectorAll(".ew-compass button")].find(
          (b) => b.textContent === "Details",
        );
      await wait(
        () => picker()?.value === "memory" && (find(".ew-ledger") || details()),
      );
      step = "open-journal";
      if (!find(".ew-ledger")) details().click();
      await wait(() => find(".ew-ledger strong"));
      // A slow frame can leave the journal one publication behind the IPC
      // reply. Match the two observers by UTC, with a bounded lifetime.
      // Require two different sequences and timestamps and exact text.
      const batches = new Map(),
        matched = new Set();
      const deadline = now() + 14000;
      let previousTime;
      while (now() < deadline && matched.size < 2) {
        step = "validate-memory";
        const { latest: b } = await snapshot();
        const m = b.metrics.memory;
        if (m.value != null) batches.set(new Date(b.utc).toISOString(), b);
        step = "match-journal-" + matched.size;
        const ledger = find(".ew-ledger");
        const stamp = ledger?.querySelector("strong + p + p")?.textContent;
        const seen = batches.get(stamp);
        if (
          seen &&
          stamp !== previousTime &&
          visible() &&
          picker()?.value === "memory" &&
          ledger.getClientRects().length
        ) {
          const measurement = seen.metrics.memory;
          step = "journal-value";
          ensure(
            ledger.querySelector("strong").textContent ===
              measurement.value + " " + measurement.unit,
          );
          matched.add(seen.seq);
          previousTime = stamp;
        }
        if (matched.size < 2) await sleep(340);
      }
      step = "match-journal-" + matched.size;
      ensure(matched.size === 2);
      step = "close-journal";
      select(picker(), "");
      await wait(() => picker()?.value === "" && !find(".ew-ledger"));
    }
    async function history() {
      step = "echo";
      const last = (await snapshot()).latest;
      const deadline = now() + 16000;
      const read = async (start, end) => {
        const h = await invoke("history", { id: "memory", start, end });
        ensure(!h.truncated && !h.damaged);
        return h.points;
      };
      // Await the last committed sample before paging the full window.
      // Keep each request inside Echo's 64-epoch limit even during churn.
      ensure(last.utc > first.utc && last.utc - first.utc <= 210000);
      while (!(await read(last.utc - 1, last.utc + 1)).length) {
        ensure(now() < deadline);
        await sleep(1100);
      }
      const points = [];
      for (let start = first.utc; start <= last.utc; start += 30000) {
        const end = Math.min(last.utc + 1, start + 29999);
        points.push(...(await read(start, end)));
      }
      ensure(
        points.length === last.seq - first.seq + 1 &&
          points.every(
            (p, i) => p.run === first.run && p.seq === first.seq + i,
          ),
      );
      for (const [p, b] of [
        [points[0], first],
        [points.at(-1), last],
      ]) {
        const m = b.metrics.memory;
        ensure(
          p.utc === b.utc &&
            p.metric.device === m.device &&
            p.metric.unit === m.unit &&
            p.metric.quality === m.quality &&
            m.value != null &&
            p.metric.value != null &&
            Math.abs(p.metric.value - m.value) < 1e-10,
        );
      }
      // Reuse the existing read-only command after all timed windows.
      // Include a bounded predecessor window. Never infer a run boundary
      // from the position of a point within a single page.
      step = "recorded-series";
      const epochs = [];
      for (let start = first.utc - 30000; start <= last.utc; start += 30000) {
        const page = await invoke("echo_series", {
          provider: "phase1.sentinel",
          id: "memory",
          start: start * 1000,
          end: Math.min(last.utc, start + 29999) * 1000,
        });
        ensure(!page.truncated);
        epochs.push(...page.epochs);
      }
      step = "recorded-match";
      const proof = checkSeries(first, points, epochs);
      show("EW", "series", ...proof);
      await sleep(1000);
      const data = await snapshot();
      show(
        "EW",
        "counts",
        data.saved,
        data.dropped,
        data.faults,
        points.length,
        points.filter((p) => p.gap).length,
      );
    }

    try {
      await wait(() => find('[aria-label="Skip First Ignition"]') || app());
      find('[aria-label="Skip First Ignition"]')?.click();
      await wait(() => visible() && find(".camera"));
      await snapshot();
      let entry = await change("emberwild");
      const enable = find("[data-enable-software]");
      if (enable) {
        step = "software";
        const idle = () =>
          visible() &&
          mode() === "folio" &&
          !canvas()?.dataset.frame &&
          find("[data-enable-software]") === enable;
        ensure(idle());
        show("EW", "automatic", entry);
        for (let n = 0; n < 36; n++) {
          await sleep(250);
          ensure(idle());
        }
        const start = now();
        enable.click();
        await wait(
          () => !find("[data-enable-software]") && visible() && mode(),
        );
        entry = Math.round(now() - start);
      }
      await verifyInspector();
      show("EW", "policy", emulated ? "emulated" : "native", entry);
      await sleep(900);
      let arm = 0;
      for (const profiles of [
        ["Eco", "Balanced", "Immersive", "Showcase"],
        ["Showcase", "Immersive", "Balanced", "Eco"],
        ["Immersive", "Eco", "Balanced", "Showcase", "Gaming"],
      ]) {
        for (const profile of profiles) {
          await measure(++arm, profile);
          if (arm === 2) await background();
        }
        const leave = await change("astral"),
          back = await change("emberwild");
        ensure(quality().value === profiles.at(-1));
        show("EW", "switch", arm, leave, back);
        await sleep(900);
      }
      await history();
    } catch {
      show("failed", "EW", step);
    }
  });
})();
