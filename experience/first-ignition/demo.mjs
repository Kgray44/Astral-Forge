import { createPort, families } from "./integration.mjs";
// The standalone fixture lives outside the reusable presentation.
export function fixture() {
  const { publish, source } = createPort("demo", true);
  let seq = 0;
  const states = new Map();
  function set(kind, status) {
    states.set(kind, status);
    publish({
      kind,
      status,
      seq: ++seq,
      at: performance.now(),
      boot: "demo",
      simulated: true,
    });
    if (kind === "telemetry" && status === "available") {
      for (const id of families.slice(3, 11))
        if (states.has(id)) set(id, states.get(id));
    }
  }
  for (const kind of families)
    set(
      kind,
      ["cooling", "npu"].includes(kind)
        ? "unavailable"
        : kind === "thermal"
          ? "pending"
          : "available",
    );
  return { source, set };
}
