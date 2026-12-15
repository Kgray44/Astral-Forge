import {
  Book,
  keyOf,
  finite,
  validInt,
  requireValid as check,
  SECOND,
  type Trial,
} from "./model.ts";
import { Sentinel } from "./sentinel.ts";

const labFields: Record<string, string[]> = {
  busy: ["CPU", "Processor time", "%"],
  mhz: ["CPU", "Reported frequency", "MHz"],
  cpuW: ["CPU", "CPU meter", "W"],
  apuW: ["CPU", "APU meter", "W"],
  systemW: ["System", "System meter", "W"],
  npuW: ["NPU", "NPU meter", "W"],
  igpuW: ["Unassigned", "Unassigned GPU meter", "W"],
  zone: ["Thermal", "Unmapped zone", "°C"],
  limit: ["Thermal", "Passive limit", "%"],
  throttle: ["Thermal", "Throttle reasons", "mask"],
  gpu: ["GPU", "GPU utilization", "%"],
  power: ["GPU", "GPU power", "W"],
  temp: ["GPU", "GPU temperature", "°C"],
  vram: ["GPU", "Memory in use", "MiB"],
  vtotal: ["GPU", "Memory total", "MiB"],
  graphics: ["GPU", "Graphics clock", "MHz"],
  reasons: ["GPU", "Clock throttle reasons", "mask"],
  ceiling: ["GPU", "Threshold 3", "°C"],
  memory: ["Memory", "Memory in use", "%"],
  free: ["Memory", "Available", "MiB"],
  total: ["Memory", "Total", "MiB"],
  ac: ["Battery", "AC connected", "0/1"],
  charge: ["Battery", "Charge", "%"],
  read: ["Storage", "Read", "MiB/s"],
  write: ["Storage", "Write", "MiB/s"],
  rx: ["Network", "Receive", "MiB/s"],
  tx: ["Network", "Transmit", "MiB/s"],
};
const toUs = (t: unknown) => {
  check(finite(t) && t > 0 && validInt(Math.round(t * SECOND)));
  return Math.round(t * SECOND);
};
export const resultUnits: Record<string, string> = {
  seconds: "s",
  medianMs: "ms",
  p95Ms: "ms",
  cyclesPerSecond: "cycles/s",
  writeMiBs: "MiB/s",
  readMiBs: "MiB/s",
  flushBatchMs: "ms",
  cycles: "cycles",
};
function labSample(book: Book, row: Record<string, unknown>, seq: number) {
  const us = toUs(row.t),
    provider = "First Light";
  check(us > book.last, "Out-of-order lab sample");
  for (const [id, [domain, name, unit]] of Object.entries(labFields)) {
    if (!Object.hasOwn(row, id)) continue;
    const key = keyOf(provider, id),
      source =
        domain === "GPU"
          ? "NVML (index 0)"
          : ["Memory", "Storage", "Network", "Battery"].includes(domain)
            ? "psutil"
            : "Windows PDH";
    const s =
      book.channels.get(key) ??
      book.describe({
        id,
        key,
        provider,
        name,
        domain,
        device: domain,
        label: domain,
        unit,
        source,
        kind: id === "ac" ? "Boolean" : "Gauge",
        family: unit,
        state: "Available",
        origin: source.startsWith("NVML")
          ? "Driver report"
          : unit === "MiB/s"
            ? "Derived"
            : "Unspecified",
        verification: "Recorded",
        stale: 3_100_000,
        raw: { id, name, unit, source, reader: "probe/sensors.py" },
      });
    const raw = row[id],
      number =
        typeof raw === "boolean" && id === "ac"
          ? Number(raw)
          : finite(raw) &&
              (unit !== "%" || (raw >= 0 && raw <= 100)) &&
              (unit === "°C" || raw >= 0)
            ? raw
            : null;
    book.add(s, {
      us,
      seq,
      run: "First Light",
      gap: false,
      number,
      exact: number === null ? "—" : String(raw),
      quality:
        raw === null ? "Missing" : number === null ? "Invalid" : "Recorded",
      raw: { t: row.t, age: row.age, id, value: raw },
    });
  }
}
export const fileLimit = 8 * 1024 * 1024;
export async function readRecording(file: Blob, signal: AbortSignal) {
  check(
    file.size > 0 && file.size <= fileLimit,
    "Choose a nonempty JSONL file up to 8 MiB",
  );
  const input = await file.text();
  const book = new Book(),
    sentinel = new Sentinel(book);
  signal.throwIfAborted();
  // SDK Tape is one Envelope, often pretty printed. A response stream is JSONL.
  let frame;
  try {
    frame = JSON.parse(input);
  } catch {
    /* Multi-frame recording, parse below. */
  }
  if (frame?.body?.catalog) {
    const { id, catalog, batches, closed } = frame.body;
    check(
      frame.version === 1 &&
        closed === true &&
        typeof id === "string" &&
        id.trim() &&
        new TextEncoder().encode(id).length <= 512 &&
        !/[\u0000-\u001f\u007f-\u009f]/.test(id) &&
        Array.isArray(batches) &&
        batches.length > 0 &&
        batches.length <= 4096,
      "Invalid Sentinel tape",
    );
    sentinel.catalog(catalog);
    const { boot, run } = batches[0].stamp;
    let next = performance.now() + 8;
    for (const b of batches) {
      if (performance.now() > next) {
        await new Promise((r) => setTimeout(r, 0));
        next = performance.now() + 8;
      }
      signal.throwIfAborted();
      check(
        b.stamp.boot === boot && b.stamp.run === run,
        "Mixed tape sessions",
      );
      sentinel.batch(b);
    }
    book.complete = true;
    return { format: "Sentinel v1 tape", book, id, run };
  }
  let format = "",
    seq = 0,
    trial: Trial | undefined;
  let start = 0,
    deadline = performance.now() + 8,
    lines = 0;
  while (start < input.length) {
    if (performance.now() > deadline) {
      await new Promise((r) => setTimeout(r, 0));
      deadline = performance.now() + 8;
    }
    signal.throwIfAborted();
    let end = input.indexOf("\n", start);
    if (end < 0) end = input.length;
    const line = input.slice(start, end).trim();
    start = end + 1;
    if (!line) continue;
    check(++lines <= 65536, "Line limit exceeded");
    let row;
    try {
      row = JSON.parse(line);
    } catch {
      throw new Error("Invalid JSON on line " + lines);
    }
    check(row && typeof row === "object" && !Array.isArray(row));
    // Original T1 inspection archives used Envelope<Reply>. Keep the
    // compatibility normalization file-only and distinct from live Response.
    const archive = row.body?.Catalog || row.body?.Batch || row.body?.Health;
    const type = archive
      ? "Sentinel v1 reply archive"
      : "body" in row
        ? "Sentinel v1"
        : "metrics" in row
          ? "Phase 1"
          : "First Light";
    if (!format) format = type;
    check(format === type, "Mixed protocols");
    if (archive) {
      check(
        Object.keys(row.body).length === 1 &&
          (row.body.Catalog || book.providers.size === 1),
        "Expected a reply catalog first",
      );
      sentinel.reply({ version: row.version, body: { Ok: row.body } });
    } else if (type === "Sentinel v1") {
      // A T4 events file is a raw Catalog followed by raw Batches.
      // Completion and integrity belong to its separate capture manifest.
      if (row.version === 1 && row.body?.samples) {
        check(
          book.complete === false && book.providers.size === 1,
          "Expected a raw Sentinel catalog first",
        );
        sentinel.batch(row.body);
      } else {
        sentinel.consume(row);
        if (row.body?.metrics) book.complete = false;
      }
    } else if (type === "Phase 1") {
      check(
        row.version === 1 &&
          typeof row.gap === "boolean" &&
          [row.utc, row.boot, row.run, row.seq, row.interval, row.mono].every(
            validInt,
          ) &&
          [row.utc, row.mono, row.interval].every((t) => validInt(t * 1000)) &&
          row.seq > 0 &&
          typeof row.cpu === "string" &&
          typeof row.gpu === "string" &&
          row.gpu.length <= 512 &&
          row.cpu.length <= 512 &&
          row.metrics &&
          typeof row.metrics === "object" &&
          !Array.isArray(row.metrics),
      );
      book.ingest({
        latest: row,
        age: 0,
        paused: false,
        faults: 0,
        dropped: 0,
        storage: "Recording",
        days: 0,
        saved: 0,
        mib: 0,
      });
    } else {
      check(book.complete === undefined);
      if (row.sample) labSample(book, row.sample, ++seq);
      else if (typeof row.complete === "boolean")
        book.complete = row.complete && !trial;
      else if ("start" in row) {
        check(
          !trial &&
            typeof row.case === "string" &&
            row.case.length <= 128 &&
            validInt(row.rep) &&
            book.trials.length < 256,
        );
        trial = { name: row.case, rep: row.rep, start: toUs(row.start) };
        book.trials.push(trial);
        book.note({
          us: trial.start,
          title: "Started",
          detail: trial.name + " · " + (trial.rep + 1),
        });
      } else {
        check(trial && row.case === trial.name && row.rep === trial.rep);
        if (row.result && typeof row.result === "object") {
          trial.end = toUs(row.end);
          check(trial.end >= trial.start);
          trial.result = Object.fromEntries(
            Object.keys(resultUnits)
              .filter((k) => finite(row.result[k]))
              .map((k) => [k, row.result[k]]),
          );
          book.note({
            us: trial.end,
            title: "Finished",
            detail: trial.name + " · " + (trial.rep + 1),
          });
        } else check("incomplete" in row);
        trial = undefined;
      }
    }
  }
  check(book.channels.size, "No supported catalog or samples");
  if (format === "First Light" && book.complete === undefined)
    book.complete = false;
  return { format, book, id: undefined, run: undefined };
}
export function compareTrials(a: Trial, b: Trial) {
  if (!a.result || !b.result || a.name !== b.name) return [];
  const second = b.result;
  return Object.entries(a.result).flatMap(([id, value]) =>
    finite(second[id])
      ? [
          {
            id,
            a: value,
            b: second[id],
            delta: second[id] - value,
            unit: resultUnits[id],
          },
        ]
      : [],
  );
}
