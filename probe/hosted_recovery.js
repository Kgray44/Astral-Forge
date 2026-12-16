() => {
  // Installed after tracing in the isolated hosted WebView. Observe application
  // notifications without synthesizing lifecycle events or changing visibility.
  const app = document.querySelector(".app.native");
  const sky = app.querySelector(".canopy") || app.querySelector(".camera");
  const compact = app.classList.contains("compact");
  const planes = compact ? ["::before"] : ["::before", "::after"];
  const styles = () => planes.map(p => getComputedStyle(sky, p));
  const stopped = () => app.dataset.visible === "false" &&
    app.dataset.render === "suspended" && !app.querySelector("canvas") &&
    styles().every(s => s.animationName === "none");
  const active = () => window.sceneProfile() && document.hasFocus() && !document.hidden &&
    app.dataset.visible === "true" && app.dataset.render === "spatial" &&
    !!app.querySelector(".status .on") && !!app.querySelector("canvas.world[data-ready]") &&
    styles().every(s => s.animationName !== "none" && s.animationPlayState === "running");
  const identity = () => {
    const info = app.querySelector(".diagnosticSheet").textContent;
    const match = /run (\d+) · sample (\d+) ·/.exec(info);
    const stamp = /uptime (\d+) ms/.exec(info);
    if (!match || !stamp) throw Error("missing rendered batch");
    return [Number(match[1]), Number(match[2]), Number(stamp[1])];
  };
  let phase = "stable", lost = false, order = 0, suspended = 0, restored = 0;
  let suspends = 0, restores = 0, observedHidden = false;
  const onSuspend = () => {
    if (phase === "stable") lost = true;
    suspended = ++order;
    suspends++;
  };
  const onRestore = () => {
    if (phase === "held") lost = true;
    restored = ++order;
    restores++;
  };
  function guard() {
    if (app.classList.contains("compact") !== compact || !app.isConnected || !sky.isConnected ||
        (phase === "held" && !stopped()) ||
        (phase === "stable" && !active())) lost = true;
  }
  const observer = new MutationObserver(guard);
  observer.observe(app, {subtree:true, childList:true, attributes:true,
    attributeFilter:["class", "data-visible", "data-render", "data-ready"]});
  window.addEventListener("forge-suspend", onSuspend);
  window.addEventListener("forge-restore", onRestore);
  document.addEventListener("visibilitychange", guard);
  window.addEventListener("blur", guard);
  window.addEventListener("resize", guard);
  window.recovery = {
    sample() {
      if (lost || !active()) throw Error("scene inactive");
      return [identity(), styles().map(s => s.transform)];
    },
    arm() {
      if (lost || !active()) throw Error("invalid minimize start");
      phase = "minimizing";
      order = suspended = restored = suspends = restores = 0;
    },
    hold() {
      if (lost || !stopped() || suspended <= restored) return false;
      observedHidden = document.hidden;
      phase = "held";
      return true;
    },
    release() {
      guard();
      if (lost || phase !== "held") throw Error("lost suspension");
      phase = "restoring";
    },
    ready([run, seq, mono]) {
      if (lost || restored <= suspended || !active()) return false;
      const [r, s, t] = identity();
      return r === run && s > seq && t > mono;
    },
    settle() {
      phase = "stable";
      guard();
      if (lost || restored <= suspended) throw Error("lost foreground");
      return [suspends, restores, observedHidden];
    },
  };
}
