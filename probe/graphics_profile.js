// Install only in the dedicated offline First Light test page.
() => {
  if (typeof window.ingest !== "function" || window.forgeProfile) throw Error("Unavailable");
  const start = performance.now(), original = window.ingest;
  const timers = [], observers = [], samples = {};
  let lost = 0, updates = 0, frames = 0, prior, raf, lastUpdate;
  const add = (key, value) => {
    if (!Number.isFinite(value) || value < 0) return;
    const list = samples[key] ??= [];
    if (list.length < 16384) list.push(value);
    else lost++;
  };
  function frame(now) {
    if (!document.hidden && prior !== undefined) add("rafInterval", now - prior);
    prior = document.hidden ? undefined : now;
    if (!document.hidden) frames++;
    raf = requestAnimationFrame(frame);
  }
  function reset() { prior = undefined; }
  document.addEventListener("visibilitychange", reset);
  raf = requestAnimationFrame(frame);
  const supported = [];
  for (const type of ["longtask", "long-animation-frame", "event"]) {
    if (!PerformanceObserver.supportedEntryTypes.includes(type)) continue;
    const collect = entries => {
      for (const e of entries) {
        add(type, e.duration);
        if (type === "event") add("eventQueue", e.processingStart - e.startTime);
      }
    };
    const o = new PerformanceObserver(list => collect(list.getEntries()));
    o.observe(type === "event" ? {type, durationThreshold: 16} : {type});
    supported.push(type);
    observers.push(() => { collect(o.takeRecords()); o.disconnect(); });
  }
  let expected = start + 100;
  timers.push(setInterval(() => {
    const now = performance.now();
    if (!document.hidden) add("timerDelay", Math.max(0, now - expected));
    expected = now + 100;
  }, 100));
  const status = document.querySelector(".status");
  if (!status) throw Error("Missing First Light status");
  const mutations = new MutationObserver(() => {
    const now = performance.now();
    if (lastUpdate !== undefined) add("statusInterval", now - lastUpdate);
    lastUpdate = now;
    updates++;
  });
  mutations.observe(status, {subtree:true, characterData:true, childList:true});
  let ingested = 0, clockErrors = 0;
  window.ingest = data => {
    const elapsed = Date.now() - 1000 * data.t;
    if (Number.isFinite(elapsed) && elapsed >= 0 && elapsed < 60000) add("delivery", elapsed);
    else clockErrors++;
    ingested++;
    original(data);
  };
  window.forgeProfile = () => {
    const seconds = (performance.now() - start) / 1000;
    cancelAnimationFrame(raf);
    document.removeEventListener("visibilitychange", reset);
    timers.forEach(clearInterval);
    observers.forEach(stop => stop());
    mutations.disconnect();
    window.ingest = original;
    delete window.forgeProfile;
    const stats = {};
    for (const [key, values] of Object.entries(samples)) {
      values.sort((a,b) => a-b);
      stats[key] = {n:values.length, mean:values.reduce((a,b) => a+b,0)/values.length,
        p95:values[Math.ceil(.95*values.length)-1], max:values.at(-1)};
    }
    return {seconds, rafHz:frames/seconds, statusUpdatesHz:updates/seconds,
      ingestHz:ingested/seconds, lost, clockErrors, supported, statsMs:stats,
      runningAnimations:document.getAnimations().filter(a=>a.playState==="running").length,
      canvases:document.querySelectorAll("canvas").length};
  };
}
