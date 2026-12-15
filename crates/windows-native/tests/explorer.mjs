// Supply a trusted T9 recordings.ts and a built T1 executable. No output files.
import assert from "node:assert/strict";
import { readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { execFileSync } from "node:child_process";
import { pathToFileURL } from "node:url";
const [, , reader, exe] = process.argv;
const { readRecording } = await import(pathToFileURL(reader));
const { DirectoryIndex, initial, PAGE } = await import(new URL("directory.ts", pathToFileURL(reader)));
const bytes = text => new TextEncoder().encode(text).buffer;
const decode = text => readRecording(new Blob([text]), new AbortController().signal);
let seed;
for (const [command, count] of [["catalog", 0], ["baseline", 4]]) {
  const text = execFileSync(exe, [command, "memory"], { encoding: "utf8" });
  const { book } = await decode(text);
  assert.equal(book.channels.size, 13);
  assert.equal(book.samples, count);
  assert.equal(book.providers.size, 1);
  seed = JSON.parse(text.split("\n")[0]);
}
// Synthetic per-provider files at the original observed aggregate scale.
const synthetic = new DirectoryIndex();
let total = 0;
for (const [i, size] of [8192, 8192, 1627].entries()) {
  const frame = structuredClone(seed);
  const catalog = frame.body.Ok.Catalog;
  catalog.provider = "fixture." + i;
  catalog.metrics = Array.from({length: size}, (_, index) => ({
    ...catalog.metrics[0], id: "fixture." + index
  }));
  const text = JSON.stringify(frame);
  assert.ok(Buffer.byteLength(text) < 8 * 1024 * 1024);
  const { book } = await decode(text);
  assert.equal(book.channels.size, size);
  assert.equal(book.samples, 0);
  synthetic.load(bytes(text));
  total += size;
}
assert.equal(total, 18011);
assert.equal(synthetic.view(initial).total, total);
const stale = synthetic.view(initial).rows[0].target;
const next = structuredClone(seed);
next.body.Ok.Catalog.provider = "fixture.0";
assert.throws(() => synthetic.load(bytes(JSON.stringify(next))));
next.body.Ok.Catalog.generation++;
synthetic.load(bytes(JSON.stringify(next)));
assert.equal(synthetic.view(initial).total, total - 8192 + 13);
assert.throws(() => synthetic.pick(stale));
console.log("T9 accepted T1 catalog and baseline, plus 18,011 synthetic descriptors across three independent files.");


// Optional private reference capture from the original inspection. Only change
// Envelope<Reply> to Envelope<Response>. Never print descriptors or readings.
const reference = process.argv[4];
if (reference) {
  const groups = JSON.parse(execFileSync(exe, ["manifest"])).providers;
  const directory = new DirectoryIndex();
  let series = 0, observations = 0, largest = 0;
  for (const { group } of groups) {
    const path = join(reference, group + ".jsonl");
    assert.ok(statSync(path).size <= 8 * 1024 * 1024);
    const frames = readFileSync(path, "utf8").trim().split(/\r?\n/).map(line => {
      const { version, body } = JSON.parse(line);
      return { version, body: { Ok: body } };
    });
    const text = frames.map(f => JSON.stringify(f)).join("\n") + "\n";
    largest = Math.max(largest, Buffer.byteLength(text));
    assert.ok(largest <= 8 * 1024 * 1024);
    const { book } = await decode(text);
    assert.equal(book.channels.size, frames[0].body.Ok.Catalog.metrics.length);
    assert.equal(book.samples, frames.reduce((n,f) => n + (f.body.Ok.Batch?.samples.length ?? 0), 0));
    directory.load(bytes(text));
    series += book.channels.size;
    observations += book.samples;
  }
  assert.equal(series, 18011);
  const view = directory.view(initial);
  assert.equal(view.total, series);
  assert.equal(view.sources.length, groups.length);
  assert.equal(view.rows.length, PAGE);
  assert.equal(view.pages, Math.ceil(series / PAGE));
  assert.equal(directory.view({ ...initial, page: view.pages - 1 }).rows.length, series % PAGE);
  console.log({ series, observations, largest, pages: view.pages, sources: view.sources.length });
}
