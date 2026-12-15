import { createPort } from "../experience/first-ignition/integration.mjs";

// Device capability and a working meter are different. Never infer engine
// discovery from the generic GPU channel or a zero reading on the NPU meter.
const inputs = {
  cpu: ["busy", "mhz"],
  gpu: ["gpu", "vtotal"],
  igpu: ["igpu"],
  npu: ["npu"],
  storage: ["read", "write"],
  memory: ["memory"],
  thermal: ["temp"],
  cooling: ["fan"],
  power: ["ac", "charge"],
  network: ["rx", "tx"],
};
function capability(m) {
  if (!m) return "unknown";
  switch (m.quality) {
    case "Measured":
    case "Derived":
    case "Estimated":
      return Number.isFinite(m.value) ? "available" : "unavailable";
    case "Missing":
      return "unavailable";
    case "Denied":
      return "denied";
    case "Stale":
      return "stale";
    case "Unsupported":
      return "unsupported";
    case "Reset":
      return "pending";
    default:
      return "unknown";
  }
}
export function bridge(boot) {
  const { source, publish } = createPort(boot);
  let seq = 0;
  function update(snapshot, state, error, at) {
    const batch = snapshot?.latest;
    if (batch && String(batch.boot) !== boot) return false;
    const send = (kind, status, activity) =>
      publish({
        kind,
        status,
        seq: ++seq,
        at,
        activity,
        boot,
        simulated: false,
      });
    const service = error
      ? "disconnected"
      : ({
          Paused: "paused",
          Stale: "stale",
          Live: "available",
          Incompatible: "error",
        }[state] ?? "pending");
    send("application", "available");
    send(
      "collector",
      error
        ? "disconnected"
        : snapshot
          ? snapshot.paused
            ? "paused"
            : "available"
          : "pending",
    );
    send("telemetry", service);
    send(
      "inventory",
      batch && batch.version === 1 && Object.keys(batch.metrics).length
        ? "available"
        : state === "Incompatible"
          ? "error"
          : "pending",
    );
    for (const [kind, ids] of Object.entries(inputs)) {
      const metrics = batch?.metrics ?? {};
      const first = metrics[ids[0]];
      const reading =
        ids.map((k) => metrics[k]).find((m) => capability(m) === "available") ??
        first;
      const status = service === "available" ? capability(reading) : service;
      const activity =
        status === "available" &&
        reading === first &&
        reading?.unit === "%" &&
        typeof reading.value === "number"
          ? Math.min(1, Math.max(0, reading.value / 100))
          : undefined;
      send(kind, status, activity);
    }
    send("core", "available");
    return true;
  }
  return { source, update };
}
