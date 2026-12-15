// One instance per boot. This port has no authority to start or stop any service.
export const families = [
  "application",
  "telemetry",
  "inventory",
  "cpu",
  "gpu",
  "igpu",
  "npu",
  "memory",
  "storage",
  "thermal",
  "cooling",
  "environment",
  "profiles",
  "core",
  "collector",
  "power",
  "network",
];
export const statuses = [
  "pending",
  "available",
  "unavailable",
  "stale",
  "error",
  "unsupported",
  "denied",
  "disconnected",
  "unknown",
  "paused",
];
export function createPort(boot, simulated = false) {
  if (typeof boot !== "string" || !boot) throw Error("Boot identity required");
  const listeners = new Set();
  let snapshot = Object.freeze({});
  function publish(event) {
    if (
      !event ||
      event.boot !== boot ||
      event.simulated !== simulated ||
      !families.includes(event.kind) ||
      !statuses.includes(event.status) ||
      !Number.isSafeInteger(event.seq) ||
      event.seq < 0 ||
      !Number.isFinite(event.at) ||
      event.at < 0
    )
      return false;
    const { kind, status, seq, at, activity } = event;
    if (snapshot[kind] && (seq <= snapshot[kind].seq || at < snapshot[kind].at))
      return false;
    if (
      activity !== undefined &&
      (status !== "available" ||
        !Number.isFinite(activity) ||
        activity < 0 ||
        activity > 1)
    )
      return false;
    // A restored service cannot revive readings from a previous connection.
    const next = { ...snapshot };
    if (kind === "telemetry" && status !== "available") {
      for (const id of [...families.slice(3, 11), "power", "network"]) {
        const old = next[id];
        if (old?.status === "available")
          next[id] = Object.freeze({
            ...old,
            status: "stale",
            activity: undefined,
          });
      }
    }
    snapshot = Object.freeze({
      ...next,
      [kind]: Object.freeze({ kind, status, seq, at, activity }),
    });
    listeners.forEach((fn) => fn());
    return true;
  }
  const source = Object.freeze({
    simulated,
    read: () => snapshot,
    subscribe: (fn) => {
      listeners.add(fn);
      return () => listeners.delete(fn);
    },
  });
  return { publish, source };
}
export function device(state, key) {
  const entry = state[key] ?? { status: "pending" };
  const service = state.telemetry?.status;
  if (entry.status === "available" && service !== "available")
    return { status: service === "pending" || !service ? "pending" : "stale" };
  return entry;
}
