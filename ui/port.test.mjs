import test from "node:test";
import assert from "node:assert/strict";
import { bridge } from "./port.mjs";
const good = { value: 42, unit: "%", quality: "Measured" };
const snap = {
  latest: {
    boot: 12,
    version: 1,
    metrics: {
      gpu: good,
      igpu: { quality: "Unsupported" },
      npuW: good,
      npu: { quality: "Unsupported" },
      temp: { quality: "Denied" },
      zone: { quality: "Measured", value: 89.05, unit: "°C" },
      read: { quality: "Missing" },
      busy: { quality: "Reset" },
      ac: { value: 0, quality: "Measured" },
    },
  },
};
test("production projection distinguishes meter, denial, absence and hardware", () => {
  const port = bridge("12");
  assert.equal(port.source.simulated, false);
  port.update(undefined, "Waiting", false, 1);
  assert.equal(port.source.read().collector.status, "pending");
  port.update(snap, "Live", false, 2);
  const s = port.source.read();
  assert.equal(s.gpu.activity, 0.42);
  for (const [k, q] of Object.entries({
    cpu: "pending",
    memory: "unknown",
    power: "available",
    storage: "unavailable",
    igpu: "unsupported",
    npu: "unsupported",
    thermal: "denied",
  }))
    assert.equal(s[k].status, q);
});
test("loss and expiry clear activities and changed boots require another bridge", () => {
  const port = bridge("12");
  port.update(snap, "Live", false, 1);
  port.update(snap, "Live", true, 2);
  assert.equal(port.source.read().gpu.status, "disconnected");
  assert.equal(port.source.read().gpu.activity, undefined);
  port.update(snap, "Stale", false, 3);
  assert.equal(port.source.read().gpu.status, "stale");
  port.update(snap, "Paused", false, 4);
  assert.equal(port.source.read().telemetry.status, "paused");
  assert.equal(port.update({ latest: { boot: 13 } }, "Live", false, 5), false);
  port.update(snap, "Live", false, 6);
  assert.equal(port.source.read().gpu.activity, 0.42);
});
