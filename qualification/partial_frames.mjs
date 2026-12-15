// Digest-pinned T4 receipts. Never emit task identifiers or infer completion from raw rows.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { open, readdir } from "node:fs/promises";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const hashes = new Map([
  ["01f4dbed1f703e40f81bb7379853b81a6c3ac93b7eae0e7a076b4f82e0e49d46", 31],
  ["1b795f2f923ec6552e32fd122ea22d43e631da350e3b68dfcf1b5ba0621dd753", 30],
  ["bdfcb6eeb136686873b10f11e041a3ea1c3cd7b72022efc92cb06a6f036d5a43", 30],
  ["4892598674ed8a83c2e784ad28e920c6e3c268d54953591b0b9a102efc458532", 52],
  ["21b9126e3b0e6151f75cd298ed8b5d5826134d6cb71d2bafe3abe0091bcd21dd", 114],
]);

const closed = new Map([
  ["69fb62d2aeed09a2615ea0391dbe4331a1a446afa6971b0906cecc14b6cf4f10",
    ["12694b6e89dab64481740e14d1df76f1043bd938e65c469515294ad8106e4f80", 53, 58]],
  ["12db3af0fde973b55bb2e2da3cffbcfc01c1df256208bfa59226caf332f0ecb1",
    ["037f3a8588bf60a67ccbc7a5e12e33361281ca3d984c04d4172ecd93cb98e9c7", 55, 59]],
]);

const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");

async function bounded(path, cap) {
  const f = await open(path, "r");
  try {
    const st = await f.stat();
    assert(st.isFile() && st.size > 0 && st.size <= cap);
    const buf = Buffer.alloc(st.size);
    assert.equal((await f.read(buf)).bytesRead, st.size);
    return buf;
  } finally {
    await f.close();
  }
}

async function completed(dir, digest, head, frames, original, readRecording) {
  const [expected, rows, calls] = closed.get(digest);
  const raw = await bounded(join(dir, "complete.json"), 65536);
  assert.equal(sha(raw), expected);
  const meta = JSON.parse(raw);
  assert.equal(meta.complete, true);
  assert.equal(meta.sha256, digest);
  assert.equal(meta.traceReleased, true);
  assert.equal(meta.consoleExitCode, 0);
  assert.equal(meta.sessionObservation.ownObserved, true);
  assert.equal(meta.sessionObservation.conflict, false);
  assert.equal(meta.production.governorChecks, 8);
  assert.equal(meta.conditions.seconds, 2);
  assert.equal(meta.conditions.v2, true);
  const bytes = await bounded(join(dir, "surface.json"), 16384);
  assert.equal(sha(bytes), meta.surfaceSha256);
  const surface = JSON.parse(bytes);
  assert.equal(surface.pid, meta.pid);
  assert.equal(surface.controllerStopped, true);
  assert.equal(surface.otherStatus, 0);
  assert.equal(surface.d3d9PresentOk, calls);
  assert.equal(surface.qpcIntervals.length, calls);
  const intervals = surface.qpcIntervals.map((pair) => pair.map(BigInt));
  for (const [i, [lo, hi]] of intervals.entries())
    assert(lo > 0n && lo <= hi && (!i || lo > intervals[i - 1][1]));
  assert.equal(frames.length, rows);
  // Stronger than checking the overall range. Exactly one distinct ordered
  // API bracket per reported CPUStartQPC, with unmatched calls only at the end.
  for (const [i, { body }] of frames.entries()) {
    const good = new Map(body.samples.filter((s) => s.quality === "Good").map((s) => [s.id, s.value]));
    const t = BigInt(good.get("CPUStartQPC").Enumeration);
    assert(intervals[i][0] <= t && t <= intervals[i][1]);
    assert.equal(good.get("PresentRuntime").Enumeration, "D3D9");
    assert.equal(good.get("FrameType").Enumeration, "Application");
    assert(good.get("DisplayedTime").Gauge > 0);
  }
  const exported = await bounded(join(dir, "explorer.json"), 1 << 20);
  const tape = JSON.parse(exported);
  assert.equal(tape.body.closed, true);
  assert.deepEqual(tape.body.catalog, head.body);
  assert.deepEqual(tape.body.batches, frames.map((f) => f.body));
  const { book, id } = await readRecording(new Blob([exported]), new AbortController().signal);
  assert.equal(id, meta.run);
  assert.equal(book.complete, true);
  assert.equal(book.samples, original.samples);
  for (const [key, series] of original.channels)
    assert.deepEqual(book.channels.get(key).points, series.points);
  closed.delete(digest);
  return meta;
}

async function verify(stage, root, option) {
  assert(option === undefined || option === "--functional");
  const functional = option === "--functional";
  const moduleAt = (name) =>
    import(pathToFileURL(resolve(stage, "ui", "explorer", name + ".ts")).href);
  const { Sentinel } = await moduleAt("sentinel");
  const { Book, keyOf } = await moduleAt("model");
  const { readRecording } = await moduleAt("recordings");
  const runs = await readdir(root, { withFileTypes: true });
  assert(runs.length <= 128);
  let count = 0, matched = 0;
  const spans = [];
  for (const entry of runs) {
    if (!entry.isDirectory()) continue;
    const dir = join(root, entry.name);
    const files = await readdir(dir);
    if (!files.includes("events.jsonl") || (files.includes("complete.json") && !functional)) continue;
    const bytes = await bounded(join(dir, "events.jsonl"), 1 << 20);
    const digest = sha(bytes);
    const done = files.includes("complete.json");
    if (!(done ? closed : hashes).has(digest)) continue;
    const meta = JSON.parse(await bounded(join(dir, "start.json"), 65536));
    assert.equal(meta.complete, false);
    const [head, ...frames] = bytes.toString("utf8").trim().split(/\r?\n/).map(JSON.parse);
    const { book, format } = await readRecording(
      new Blob([bytes]),
      new AbortController().signal,
    );
    assert.equal(format, "Sentinel v1");
    assert.equal(book.complete, false);
    assert.equal(book.samples, frames.length * 29);
    if (done) {
      const final = await completed(dir, digest, head, frames, book, readRecording);
      for (const key of ["boot", "run", "pid", "creationTicks"])
        assert.equal(meta[key], final[key]);
      spans.push([final.startedUtcUs, final.endedUtcUs]);
    } else {
      assert.equal(frames.length, hashes.get(digest));
      hashes.delete(digest);
    }
    const reader = new Sentinel(new Book());
    reader.consume(head);
    const task = head.body.devices[0].anchor.Task;
    assert.equal(task.boot, meta.boot);
    assert.equal(String(task.id), String(meta.pid));
    assert.equal(String(task.creation_ticks), meta.creationTicks);
    for (const [i, frame] of frames.entries()) {
      const b = frame.body;
      assert.equal(frame.version, 1);
      assert.equal(b.sequence, i + 1);
      assert.equal(b.gap, false);
      assert.equal(b.stamp.run, meta.run);
      assert.equal(b.stamp.boot, meta.boot);
      assert.equal(b.samples.length, 29);
      reader.batch(b);
      for (const sample of b.samples) {
        const channel = reader.book.channels.get(keyOf(b.provider, sample.id));
        const point = book.channels.get(channel.key).points[i];
        assert.deepEqual(point.raw, channel.latest.raw);
        assert.deepEqual(channel.latest.raw.sample, sample);
        assert.deepEqual(channel.latest.raw.stamp, b.stamp);
        if (sample.id === "ProcessID")
          assert.equal(String(sample.value.Enumeration), String(meta.pid));
        if (done) matched++;
        else count++;
      }
    }
    if (!hashes.size && (!functional || !closed.size)) break;
  }
  assert.equal(hashes.size, 0);
  assert.equal(count, 7453);
  console.log("Preserved 257 partial batches, 7453 fields. All five interrupted runs excluded.");
  if (functional) {
    assert.equal(closed.size, 0);
    assert.equal(matched, 3132);
    spans.sort((a, b) => a[0] - b[0]);
    assert(spans[0][1] < spans[1][0]);
    console.log("Two functional captures, 108 distinct QPC matches, 3132 fields. No benchmark.");
  }
}

verify(...process.argv.slice(2)).catch((err) => {
  console.error("Partial T4 check failed.", err.stack?.match(/partial_frames\.mjs:\d+/)?.[0]);
  process.exitCode = 1;
});
