// Injected only in the hosted scale pass of the existing smoke build.
window.addEventListener("DOMContentLoaded", async () => {
  const $ = (s) => document.querySelector(s);
  const status = (s) => {
    document.title = "AF test " + s;
  };
  const frame = () => new Promise((r) => requestAnimationFrame(r));
  const now = () => performance.now();
  let stage = "startup";
  async function until(label, ok) {
    stage = label;
    const deadline = now() + 25000;
    while (!ok()) {
      if (now() > deadline) throw Error(label);
      await frame();
    }
    await frame();
  }
  function click(s) {
    $(s).click();
  }
  const dir = () => $(".directory");
  const input = () => $('[aria-label="Search directory"]');
  const count = () => Number(dir()?.dataset.count);
  const samples = () => Number($(".directory [data-samples]")?.dataset.samples);
  const first = () => $('.directory [data-row="0"]');
  const group = () => $('[aria-label="Group directory"]');
  function groupBy(field) {
    group().value = field;
    group().dispatchEvent(new Event("change", { bubbles: true }));
  }
  function search(text) {
    Object.getOwnPropertyDescriptor(
      HTMLInputElement.prototype,
      "value",
    ).set.call(input(), text);
    input().dispatchEvent(new Event("input", { bubbles: true }));
  }
  const percentile = (list, p = 0.5) =>
    [...list].sort((a, b) => a - b)[Math.ceil(list.length * p) - 1] ?? 0;
  try {
    const skip = '[aria-label="Skip First Ignition"]';
    await until("ignition", () => $(skip) || $(".native"));
    if ($(skip)) click(skip);
    await until("startup", () => $(".status .on") && !$(" .movie"));
    click("nav button:nth-child(3)");
    await until("signals", () => $(".signal"));
    const invoke = (cmd, args) => window.__TAURI_INTERNALS__.invoke(cmd, args);
    for (const size of [20000, 32768, 65536, 100000]) {
      stage = "populate";
      status("prepare " + size);
      await invoke("smoke_directory", { size });
      const times = [],
        blocking = [],
        find = [],
        filter = [],
        navigation = [],
        topology = [];
      let ticking = true,
        prior = now();
      function tick() {
        if (!ticking) return;
        const t = now();
        times.push(t - prior);
        prior = t;
        requestAnimationFrame(tick);
      }
      const observer = new PerformanceObserver((list) => {
        for (const e of list.getEntries()) blocking.push(e.duration);
      });
      observer.observe({ entryTypes: ["longtask"] });
      requestAnimationFrame(tick);
      const started = now();
      Array.from(document.querySelectorAll(".workspace button"))
        .find((b) => b.textContent.trim() === "Directory")
        .click();
      await until("first-page", () => first());
      const firstMs = now() - started;
      await until(
        "full-directory",
        () => Number(dir().dataset.total) === size && count() === size,
      );
      const loadMs = now() - started;
      const bytes = Number(dir().dataset.bytes);
      const mounted = document.querySelectorAll(
        ".directory .metric-row",
      ).length;
      if (
        !bytes ||
        mounted > 32 ||
        document.documentElement.scrollWidth > innerWidth
      )
        throw Error("bounded");
      first().click();
      await until(
        "subscribed",
        () => samples() > 0 && $(".directory .scope svg"),
      );
      const begin = now(),
        before = samples();
      const lastPage = Math.ceil(size / 128) - 1;
      for (let n = 0; n < 5; n++) {
        const key = "metric-" + String(size - 1 - n).padStart(6, "0");
        let start = now();
        search(key);
        await until(
          "search",
          () => count() === 1 && first()?.textContent.includes(key),
        );
        find.push(now() - start);
        search("");
        await until("reset", () => count() === size);
        start = now();
        click('[aria-label="Last directory page"]');
        await until(
          "last",
          () => Number(dir().dataset.page) === lastPage && !!first(),
        );
        navigation.push(now() - start);
        click('[aria-label="First directory page"]');
        await until("first", () => Number(dir().dataset.page) === 0);
        start = now();
        groupBy("domain");
        await until("domains", () => first()?.textContent.includes("Process"));
        first().click();
        await until(
          "devices",
          () =>
            group().value === "device" &&
            first()?.textContent.includes("Synthetic task"),
        );
        topology.push(now() - start);
        first().click();
        await until(
          "family",
          () => count() === 8 && first()?.textContent.includes("Load"),
        );
        first().click();
        await until(
          "leaf",
          () => count() === 4 && first()?.textContent.includes("metric-000000"),
        );
        $(".directory .find").parentElement.querySelector("button").click();
        await until("clear", () => count() === size);
        groupBy("state");
        await until("states", () =>
          $('.directory [data-row="1"]')?.textContent.includes("Unsupported"),
        );
        start = now();
        click('.directory [data-row="1"]');
        await until(
          "filter",
          () =>
            count() === size / 16 &&
            first()?.textContent.includes("metric-000007"),
        );
        filter.push(now() - start);
        $(".directory .find").parentElement.querySelector("button").click();
        await until("clear", () => count() === size);
      }
      if (samples() <= before) throw Error("starved");
      await until(
        "chart",
        () =>
          samples() >= before + 8 &&
          $(".directory .scope path")?.getAttribute("d")?.includes("L"),
      );
      const duration = now() - begin,
        delivered = samples() - before;
      ticking = false;
      observer.disconnect();
      const values = {
        size,
        bytes,
        mounted,
        firstMs,
        loadMs,
        searchMs: percentile(find),
        filterMs: percentile(filter),
        navigationMs: percentile(navigation),
        topologyMs: percentile(topology),
        frameP95Us: percentile(times, 0.95) * 1000,
        frames: times.length,
        elapsedMs: now() - started,
        longTasks: blocking.length,
        maxBlockMs: Math.max(0, ...blocking),
        blockingMs: blocking.reduce((s, n) => s + n, 0),
        heapBytes: performance.memory?.usedJSHeapSize ?? 0,
        delivered,
        subscriptionMs: duration,
      };
      stage = "receipt";
      await invoke("smoke_result", {
        values: Object.fromEntries(
          Object.entries(values).map(([k, v]) => [k, Math.round(v)]),
        ),
      });
      status("measured " + size);
      await new Promise((r) => setTimeout(r, 1000));
      click(".workspace button:first-child");
      await until("closed", () => $(".signal") && !dir());
    }
    status("scaled");
  } catch (e) {
    status(("failed " + stage + " " + String(e)).slice(0, 50));
  }
});
