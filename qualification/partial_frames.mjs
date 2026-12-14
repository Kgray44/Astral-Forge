// Only the five pinned, interrupted T4 sources. Never emit task identifiers.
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

async function verify(stage, root) {
  const moduleAt = (name) =>
    import(pathToFileURL(resolve(stage, "ui", "explorer", name + ".ts")).href);
  const { Sentinel } = await moduleAt("sentinel");
  const { Book, keyOf } = await moduleAt("model");
  const { readRecording } = await moduleAt("recordings");
  const runs = await readdir(root, { withFileTypes: true });
  assert(runs.length <= 128);
  let count = 0;
  for (const entry of runs) {
    if (!entry.isDirectory()) continue;
    const dir = join(root, entry.name);
    const files = await readdir(dir);
    if (!files.includes("events.jsonl") || files.includes("complete.json")) continue;
    const bytes = await bounded(join(dir, "events.jsonl"), 1 << 20);
    const digest = createHash("sha256").update(bytes).digest("hex");
    if (!hashes.has(digest)) continue;
    const meta = JSON.parse(await bounded(join(dir, "start.json"), 65536));
    assert.equal(meta.complete, false);
    const [head, ...frames] = bytes.toString("utf8").trim().split(/\r?\n/).map(JSON.parse);
    assert.equal(frames.length, hashes.get(digest));
    hashes.delete(digest);
    const { book, format } = await readRecording(
      new Blob([bytes]),
      new AbortController().signal,
    );
    assert.equal(format, "Sentinel v1");
    assert.equal(book.complete, false);
    assert.equal(book.samples, frames.length * 29);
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
        count++;
      }
    }
    if (!hashes.size) break;
  }
  assert.equal(hashes.size, 0);
  assert.equal(count, 7453);
  console.log("Preserved 257 partial batches, 7453 fields. Zero completed trials.");
}

verify(...process.argv.slice(2)).catch((err) => {
  console.error("Partial T4 check failed.", err.stack?.match(/partial_frames\.mjs:\d+/)?.[0]);
  process.exitCode = 1;
});
