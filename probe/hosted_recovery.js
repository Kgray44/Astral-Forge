() => {
  // Installed after tracing in the isolated hosted WebView. Observe application
  // notifications without synthesizing lifecycle events or changing visibility.
  const app = document.querySelector(".app.native");
  const sky = app.querySelector(".canopy") || app.querySelector(".camera");
  const quality = () => app.classList.contains("compact");
  let compact = quality();
  const styles = () => (quality() ? ["::before"] : ["::before", "::after"])
    .map(p => getComputedStyle(sky, p));
  const stopped = () => app.dataset.visible === "false" &&
    app.dataset.render === "suspended" && !app.querySelector("canvas") &&
    styles().every(s => s.animationName === "none");
  const problem = () => {
    if (!document.hasFocus() || document.hidden) return "focus";
    if (app.dataset.visible !== "true" || app.dataset.render !== "spatial") return "render";
    if (!app.querySelector(".status .on")) return "feed";
    if (!app.querySelector("canvas.world[data-ready]")) return "canvas";
    if (!window.sceneProfile()) return "profile";
    if (!styles().every(s => s.animationName !== "none" &&
        s.animationPlayState === "running")) return "planes";
    return "";
  };
  const active = () => !problem();
  const identity = () => {
    const info = app.querySelector(".diagnosticSheet").textContent;
    const match = /run (\d+) · sample (\d+) ·/.exec(info);
    const stamp = /uptime (\d+) ms/.exec(info);
    if (!match || !stamp) throw Error("missing rendered batch");
    return [Number(match[1]), Number(match[2]), Number(stamp[1])];
  };
  let phase = "stable", lost = null, order = 0, suspended = 0, restored = 0;
  let suspends = 0, restores = 0, observedHidden = false;
  const onSuspend = () => {
    if (phase === "stable" || phase === "settling") lost ||= "suspend";
    suspended = ++order;
    suspends++;
  };
  const onRestore = () => {
    if (phase === "held") lost ||= "restore";
    restored = ++order;
    restores++;
  };
  function guard() {
    if (!app.isConnected || !sky.isConnected) lost ||= "detached";
    // The production four-second adaptation may reduce quality after restore.
    // Track it only before the next timed interval, never within one.
    if (quality() !== compact) {
      if (compact || (phase !== "restoring" && phase !== "settling")) lost ||= "quality";
      compact = quality();
    }
    if (phase === "held" && !stopped()) lost ||= "motion";
    if (phase === "stable" || phase === "settling") lost ||= problem();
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
      guard();
      if (lost || !active()) throw Error("scene inactive " + (lost || problem()));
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
    settling() {
      phase = "settling";
      guard();
      if (lost || restored <= suspended) throw Error("restore lost " + lost);
    },
    settle() {
      if (phase !== "settling") throw Error("missing settle");
      phase = "stable";
      guard();
      if (lost || restored <= suspended) throw Error("lost foreground " + lost);
      return [suspends, restores, observedHidden];
    },
  };
}
