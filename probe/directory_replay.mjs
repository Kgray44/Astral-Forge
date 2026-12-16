// Offline only. Give the 12 original T1 group files or interrupted T4
// events.jsonl paths. No filenames, descriptors or values in the receipt.
import assert from "node:assert/strict";
import { readFileSync, statSync } from "node:fs";
import {
  DirectoryIndex,
  initial,
  FRAME,
  PAGE,
} from "../ui/explorer/directory.ts";
import { readRecording } from "../ui/explorer/recordings.ts";

const files = process.argv.slice(2);
assert(files.length > 0 && files.length <= 256);
const inventory = new DirectoryIndex();
let batches = 0,
  samples = 0,
  partial = 0,
  largest = 0;
for (const file of files) {
  const size = statSync(file).size;
  assert(size > 0 && size <= FRAME);
  largest = Math.max(largest, size);
  const data = readFileSync(file);
  const { book } = await readRecording(
    new Blob([data]),
    new AbortController().signal,
  );
  const rows = data
    .toString("utf8")
    .trim()
    .split(/\r?\n/)
    .map((line) => JSON.parse(line).body);
  const raw = !!rows[0].metrics;
  // Interrupted graphics files are independent sessions with the same provider.
  const directory = raw ? new DirectoryIndex() : inventory;
  const before = directory.view(initial).total;
  directory.load(Uint8Array.from(data).buffer);
  assert.equal(directory.view(initial).total - before, book.channels.size);
  if (raw) {
    assert.equal(book.complete, false);
    partial++;
  }
  const series = new Map(
    [...book.channels.values()].map((s) => [s.id, s.points.values()]),
  );
  let n = 0;
  for (const body of rows) {
    const batch = raw ? body : (body.Ok?.Batch ?? body.Batch);
    if (!batch?.samples) continue;
    batches++;
    for (const sample of batch.samples) {
      const reading = series.get(sample.id).next().value;
      assert.equal(reading.us, batch.stamp.utc_us - sample.age_us);
      assert.equal(reading.seq, batch.sequence);
      assert.deepEqual(reading.raw.sample, sample);
      assert.deepEqual(reading.raw.stamp, batch.stamp);
      n++;
    }
  }
  assert.equal(book.samples, n);
  samples += n;
}
const { total, pages, sources } = inventory.view(initial);
let seen = 0;
for (let page = 0; page < pages; page++) {
  const result = inventory.view({ ...initial, page });
  assert(result.rows.length <= PAGE);
  for (const row of result.rows) {
    assert(row.target);
    seen++;
  }
}
assert.equal(seen, total);
console.log({
  files: files.length,
  partial,
  batches,
  samples,
  largest,
  providers: sources.length,
  series: total,
  pages: total ? pages : 0,
});
