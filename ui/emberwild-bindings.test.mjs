// Synthetic observations exercise the read-only desktop projection.
// No IPC, device access, acquisition source or recording is involved.
import test from "node:test";
import assert from "node:assert/strict";
import {
  bind,
  smooth,
  hasHistory,
  identity,
  instrumentCaption,
  traceReading,
} from "./universes/emberwild/bindings.ts";

const time = 1785000000000;
const sample = (
  value,
  device = "cpu",
  unit = "%",
  quality = "Measured",
  name = "Load",
) => ({ name, value, quality, unit, device, source: "Windows PDH" });
const target = (metrics, epoch) =>
  bind(metrics, "Live", time, undefined, undefined, epoch);
const stone = (data, id) => data.relics.find((r) => r.id === id);

test("a selected instrument names one source across different draw and feed rates", () => {
  const cpu = (n, quality) =>
    stone(target({ busy: sample(n, "cpu", "%", quality) }), "busy");
  const old = cpu(30);
  const next = cpu(41);
  assert.equal(instrumentCaption(old, true), "CPU · Measured");
  assert.equal(instrumentCaption(next, true), instrumentCaption(old, true));
  assert.equal(old.reading, "30.0 %");
  assert.equal(next.reading, "41.0 %");
  assert.equal(instrumentCaption(next, false), "CPU · 41.0 % · Measured");
  assert.equal(instrumentCaption(cpu(41, "Stale"), true), "CPU · Stale");
  const card = stone(target({ gpu: sample(22, "gpu.2") }), "gpu");
  assert.equal(instrumentCaption(card, true), "GPU · Measured · gpu.2");
});

test("Device focus survives DXCore coverage changes but never follows a reused alias", () => {
  const a = {
    ...sample(20, "luid.2"),
    name: "Busiest engine",
    source: "Windows DXCore",
  };
  const partial = { ...a, name: a.name + " · partial coverage", value: 42 };
  assert.equal(identity(a), identity(partial));
  for (const field of ["device", "name", "source", "unit"]) {
    assert.notEqual(identity(a), identity({ ...a, [field]: "replacement" }));
  }
  const disk = sample(0, "disk.0.a", "MiB/s");
  assert.notEqual(identity(disk), identity({ ...disk, device: "disk.0.b" }));
});

test("Emberwild uses only reported activity and doesn't count memory occupancy or meter power as utilization", () => {
  assert.deepEqual(target({}).relics, []);
  const m = {
    memory: sample(89, "ram", "%", "Derived"),
    charge: sample(0, "battery"),
    npuW: sample(8, "npu", "W"),
    npu: sample(null, "npu", "%", "Unsupported"),
    systemW: sample(200, "unverified", "W"),
    igpuW: sample(35, "unassigned", "W"),
    fan: sample(3800, "cooling", "RPM", "Estimated"),
  };
  const scene = target(m);
  assert.equal(scene.activity, null);
  assert.equal(scene.wind, null);
  assert.equal(stone(scene, "fan").reading, "3800 RPM");
  assert.equal(stone(scene, "npuW").level, 0.4);
  assert.equal(stone(scene, "charge").level, 0);
  assert.equal(stone(scene, "memory").level, 0.89);
  assert.equal(stone(scene, "systemW").level, null);
  assert.equal(stone(scene, "igpuW").level, null);
  assert.equal(target({ ...m, busy: sample(28) }).activity, 0.28);
  assert.equal(target({ ...m, npu: sample(40, "npu") }).activity, 0.4);
  assert.equal(target({ ...m, fan: sample(7100, "cooling", "RPM") }).wind, 1);
});

test("Emberwild matches topology by device and retains exact detail values", () => {
  const metrics = {
    busy: sample(8.321456),
    "lp.1,10": sample(62, "cpu", "%", "Measured", "Core 33 · LP 1,10"),
    "lp.1,2": sample(35, "cpu", "%", "Measured", "Processor · LP 1,2"),
    "lp.0,3": sample(21, "cpu.2"),
  };
  const cpu = stone(target(metrics), "busy");
  assert.equal(cpu.metric.value, 8.321456);
  assert.equal(cpu.reading, "8.3 %");
  assert.deepEqual(
    cpu.details.map((d) => d.key),
    ["lp.1,2", "lp.1,10"],
  );
  assert.equal(cpu.details[1].metric.name, "Core 33 · LP 1,10");
  assert.equal(cpu.observed, time);
  assert.equal(cpu.details[0].observed, time);
});

test("Emberwild missing, unsupported, denied, reset, stale and malformed samples never become measured zero", () => {
  for (const quality of [
    "Denied",
    "Unsupported",
    "Stale",
    "Reset",
    "Missing",
  ]) {
    const scene = target({ busy: sample(0, "cpu", "%", quality) });
    const cpu = stone(scene, "busy");
    assert.equal(cpu.metric.value, null);
    assert.equal(cpu.reading, "—");
    assert.equal(cpu.quality, quality);
    assert.equal(scene.activity, null);
  }
  for (const v of [null, NaN, Infinity, -1, 101]) {
    const data = target({ busy: sample(v) });
    assert.equal(data.activity, null);
    assert.equal(stone(data, "busy").quality, "Missing");
  }
  assert.equal(target({ busy: sample(70, "cpu", "MHz") }).activity, null);
  const estimate = target({ busy: sample(19, "cpu", "%", "Estimated") });
  assert.equal(stone(estimate, "busy").quality, "Estimated");
  assert.equal(stone(estimate, "busy").reading, "19.0 %");
  assert.equal(estimate.activity, null);
});

test("Emberwild stale and paused cadences remove all effects immediately and recover without mutating the source", () => {
  const m = Object.freeze({
    busy: Object.freeze(sample(0)),
    mhz: sample(1900, "cpu", "MHz"),
  });
  const previous = target({ busy: sample(89) });
  for (const state of [
    "Disconnected",
    "Paused",
    "Stale",
    "Waiting",
    "Dormant",
    "Incompatible",
  ]) {
    const inactive = smooth(previous, bind(m, state, time), 1 / 60);
    assert.equal(inactive.activity, null);
    assert.equal(inactive.cpu, null);
    const cpu = stone(inactive, "busy");
    assert.equal(cpu.quality, state);
    assert.equal(cpu.metric.value, null);
    assert.equal(cpu.details[0].reading, "—");
    assert.equal(smooth(inactive, target(m), 1 / 60).cpu, 0);
  }
  assert.equal(m.busy.value, 0);
});

test("Emberwild directional effects pair only one source and device, independently of aliases or disk ordinal", () => {
  const throughput = (n, device = "storage") =>
    sample(n, device, "MiB/s", "Derived");
  const rows = {
    read: throughput(8),
    write: throughput(0),
    rx: throughput(0, "network"),
    tx: throughput(0.00002, "network"),
    "disk.2.read": throughput(0, "disk.2.ab"),
    "disk.2.write": throughput(8000, "disk.2.ab"),
    "disk.9.read": throughput(23, "disk.9.foo"),
    "disk.9.write": throughput(8, "disk.9.bar"),
    "network.3.rx": throughput(8, "network.3"),
    "network.3.tx": throughput(23, "network.3"),
  };
  const scene = target(rows);
  const disk = stone(scene, "read"),
    network = stone(scene, "rx");
  assert(disk.incoming > 0 && disk.outgoing === 0);
  assert(network.incoming === 0 && network.outgoing > 0);
  assert.equal(network.details[0].reading, "2.0e-5 MiB/s");
  assert.equal(stone(scene, "disk.2.read").outgoing, 1);
  assert.equal(stone(scene, "disk.2.read").incoming, 0);
  assert.equal(stone(scene, "disk.9.read").outgoing, null);
  assert(stone(scene, "disk.9.write").outgoing > 0);
  assert(
    stone(scene, "network.3.rx").outgoing >
      stone(scene, "network.3.rx").incoming,
  );
  assert.equal(
    scene.activity,
    target({ read: rows.read, write: rows.write, rx: rows.rx, tx: rows.tx })
      .activity,
  );
  const reversed = smooth(
    scene,
    target({
      ...rows,
      read: throughput(0),
      write: throughput(22),
      tx: throughput(null, "network"),
    }),
    1 / 60,
  );
  assert.equal(stone(reversed, "read").incoming, 0);
  assert(stone(reversed, "read").outgoing > 0);
  assert.equal(stone(reversed, "rx").outgoing, null);
  const replaced = target({
    ...rows,
    "disk.2.read": throughput(75, "disk.2.new"),
  });
  assert.equal(
    stone(smooth(scene, replaced, 1 / 60), "disk.2.read").level,
    stone(replaced, "disk.2.read").level,
  );
});

test("Emberwild uses the validated Graphics lanes and their own observation times without joining PCI and LUID by label", () => {
  const engine = {
    ...sample(
      55,
      "luid.1",
      "%",
      "Derived",
      "Busiest engine · partial coverage",
    ),
    source: "Windows DXCore",
  };
  const igpu = { ...engine, device: "luid.2", value: 89 };
  const power = {
    ...sample(123.456, "pci.4318.0.9.0.0", "W", "Derived", "NVIDIA power"),
    source: "NVIDIA NVML",
  };
  const temp = { ...power, unit: "°C", value: 95, quality: "Measured" };
  const metrics = { gpu: engine, igpu, temp };
  const lane = (metric) => ({
    series: { latest: { us: time * 1000 - 400000 } },
    metric,
  });
  const graphics = {
    archive: {
      gpu: lane(engine),
      igpu: lane(igpu),
      gpuWatts: lane(power),
      temp: lane(temp),
    },
    power: {
      observed: time * 1000 - 200000,
      device: power.device,
      temperature: { observed: time * 1000 - 100000 },
    },
  };
  const scene = bind(metrics, "Live", time, graphics);
  assert.equal(scene.gpu, 0.89);
  assert.equal(scene.activity, 0.89);
  assert.equal(scene.thermal, 1);
  assert.equal(stone(scene, "gpu").observed, time - 400);
  assert.equal(stone(scene, "gpuWatts").reading, "123.456 W");
  assert.equal(stone(scene, "gpuWatts").observed, time - 200);
  assert.equal(stone(scene, "temp").observed, time - 100);
  assert.deepEqual(stone(scene, "gpu").details, []);
  assert.deepEqual(scene.warnings, []);
  assert(hasHistory("gpuWatts"));
  assert.equal(stone(target({}), "gpuWatts"), undefined);
});

test("Emberwild reports only attributable thermal flags, never a temperature-based guess or CPU die proxy", () => {
  const zone = sample(108, "zone.other", "°C");
  const throttle = sample(2, "zone.other", "mask");
  const unverified = target({ zone });
  assert.equal(unverified.thermal, null);
  assert.equal(target({ temp: zone }).thermal, null);
  assert.equal(
    target({
      temp: { ...zone, device: "gpu.1", source: "NVIDIA NVML (inactive)" },
    }).thermal,
    null,
  );
  assert.deepEqual(unverified.warnings, []);
  const warning = target({ zone, throttle });
  assert.match(
    warning.warnings.join(" "),
    /Unmapped Windows zone · throttle flags 2/,
  );
  assert.equal(stone(warning, "zone").level, null);
  const temp = { ...sample(92, "gpu.1", "°C"), source: "NVIDIA NVML" };
  const ceiling = { ...temp, value: 90 };
  assert.deepEqual(target({ temp }).warnings, []);
  assert.deepEqual(
    target({ temp, ceiling: { ...ceiling, device: "gpu.2" } }).warnings,
    [],
  );
  assert.deepEqual(
    target({ temp, ceiling: { ...ceiling, quality: "Stale" } }).warnings,
    [],
  );
  assert.match(
    target({ temp, ceiling }).warnings.join(" "),
    /NVML threshold of 90 °C/,
  );
  assert.deepEqual(
    bind({ temp, ceiling, zone, throttle }, "Stale", time).warnings,
    [],
  );
});

test("Emberwild interpolation has a deadband, bounded asymmetric response, immediate numerics, and resets across runs or gaps", () => {
  const obs = (v, epoch) => target({ busy: sample(v) }, epoch);
  const start = obs(0, { run: 1, seq: 1, gap: true });
  const high = obs(100, { run: 1, seq: 2, gap: false });
  const rise = smooth(start, high, 0.1);
  assert(rise.activity > 0 && rise.activity < 1);
  assert.equal(stone(rise, "busy").reading, "100.0 %");
  assert.equal(stone(rise, "busy").metric.value, 100);
  assert(rise.activity > 1 - smooth(high, obs(0), 0.1).activity);
  assert.equal(smooth(obs(50), obs(50.1), 0.5).activity, 0.5);
  for (const epoch of [
    { run: 2, seq: 2 },
    { run: 1, seq: 2, gap: true },
    { run: 1, seq: 3 },
  ]) {
    assert.equal(smooth(start, obs(100, epoch), 1 / 60).activity, 1);
  }
  let d = high;
  for (let i = 0; i < 600; i++) d = smooth(d, obs(0), 1 / 30);
  assert.equal(d.activity, 0);
});

function platform() {
  const provider = "hardware.platform",
    run = "phase1.1.44";
  const stream = {
    run,
    providers: [{ provider, status: "Active", health: { state: "Available" } }],
  };
  const live = {
    live: true,
    status: "Live",
    snapshot: { observation: { profile: "Engineering" } },
    channels: new Map(),
  };
  function field(device, name, unit, number) {
    const id = device + ":" + name;
    const s = {
      provider,
      source: provider,
      id,
      name,
      device,
      canonical: "battery/" + device,
      domain: "Battery",
      family: "battery.windows",
      origin: "DriverReport",
      verification: "Observed",
      state: "Available",
      kind: "Gauge",
      unit,
      received: performance.now(),
      age: 0,
      stale: 90e6,
      latest: { run, us: time * 1000 - 500000, quality: "Good", number },
    };
    live.channels.set(id, s);
    return s;
  }
  return { feed: { book: live, live, stream }, field };
}

test("Emberwild signed pack rates and critical flag come only from fresh, enabled, real provider records", () => {
  const { feed, field } = platform();
  const metrics = {
    charge: sample(76, "battery"),
    ac: sample(0, "power", "0/1"),
  };
  const rate = field("a", "Rate", "mW", -38000);
  const flags = field("a", "PowerState", "bitmask", 10);
  field("b", "Rate", "relative/h", 100);
  const current = () => bind(metrics, "Live", time, undefined, feed);
  const id = "pack:a:Rate",
    other = "pack:b:Rate";
  const scene = current();
  assert.equal(stone(scene, id).outgoing, 0.38);
  assert.equal(stone(scene, id).incoming, 0);
  assert.equal(stone(scene, id).observed, time - 500);
  assert.equal(stone(scene, other).outgoing, 0);
  assert.equal(stone(scene, other).incoming, 1);
  assert.equal(stone(scene, "charge").outgoing, null);
  assert(!hasHistory(id));
  assert(!hasHistory(stone(scene, id).details[0].key));
  assert.match(scene.warnings.join(" "), /critical battery/);
  flags.age = 90e6;
  assert.deepEqual(current().warnings, []);
  rate.age = 90e6;
  assert.equal(stone(current(), id).outgoing, null);
  rate.age = 0;
  for (const [obj, key, value] of [
    [feed, "book", { live: false }],
    [feed.stream, "run", "other"],
    [feed.stream.providers[0], "status", "Stopped"],
    [feed.live.snapshot.observation, "profile", "Standard"],
    [rate, "verification", "Synthetic"],
    [rate, "unit", "W"],
    [rate, "canonical", null],
  ]) {
    const old = obj[key];
    obj[key] = value;
    assert.equal(stone(current(), id), undefined, key);
    obj[key] = old;
  }
});

test("the River keeps invalid samples as gaps after a live reading returns", () => {
  const hot = sample(84, "gpu", "°C");
  const stale = { ...hot, quality: "Stale" };
  const recovered = { ...hot, value: 57 };
  const rows = [hot, stale, recovered].map((temp, i) => ({
    temp: traceReading(temp, time + i * 1000),
    cpu: traceReading(sample(i), time + i * 1000),
  }));
  assert.deepEqual(
    rows.map((r) => r.temp),
    [84, null, 57],
  );
  assert.deepEqual(
    rows.map((r) => r.cpu),
    [0, 1, 2],
  );
  for (const m of [
    undefined,
    { ...hot, source: "NVML (inactive)" },
    sample(NaN),
    sample(-1),
    sample(101),
    sample(1, "cpu", "%", "Reset"),
  ])
    assert.equal(traceReading(m, time), null);
  assert.equal(traceReading(hot, null), null);
  assert.equal(traceReading({ ...hot, value: -1 }, time), -1);
  assert.equal(traceReading(sample(0, "cpu", "%", "Estimated"), time), 0);
});
