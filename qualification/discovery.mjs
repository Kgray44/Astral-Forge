// T0 v1 envelopes cross a real process boundary. Never append synthetic data to a live Book.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { createInterface } from "node:readline";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const [stage, exe, scope] = process.argv.slice(2);
const hosted = scope === "--hosted";
assert(
  stage &&
    exe &&
    (scope === "--check" || (hosted && process.env.GITHUB_ACTIONS === "true")),
);
const moduleAt = (name) =>
  import(
    pathToFileURL(join(resolve(stage), "ui", "explorer", name + ".ts")).href
  );
const { Book, MAX_SERIES } = await moduleAt("model");
const { Sentinel } = await moduleAt("sentinel");
const { DirectoryIndex, PAGE, initial } = await moduleAt("directory");
const tiers = hosted ? [8192, 20000, 32768, 65536, 100000] : [128];

async function run(total, rep) {
  const reader = new Sentinel(new Book());
  const index = new DirectoryIndex();
  const selected = new Sentinel(new Book(true, 1));
  const directory = { load_us: 0, browse_us: 0, search_us: 0, apply_us: 0 };
  let finalTarget, pages = 0;
  const us = (n) => Math.round(n * 1000);
  const child = spawn(resolve(exe), [String(total)], {
    windowsHide: true,
    timeout: 110000,
    stdio: ["pipe", "pipe", "inherit"],
  });
  const done = new Promise((resolve, reject) => {
    child.once("error", reject);
    child.once("close", (code) => resolve(code));
  });
  let bytes = 0,
    parsed = 0,
    decode = 0,
    install = 0,
    apply = 0,
    blocked = 0,
    seen = 0,
    report;
  try {
    for await (const line of createInterface({
      input: child.stdout,
      crlfDelay: Infinity,
    })) {
      assert.equal(report, undefined);
      assert(line.length <= 8388608);
      bytes += Buffer.byteLength(line) + 1;
      assert(bytes <= 68 * 1024 * 1024);
      if (!line.startsWith('{"version":')) {
        report = JSON.parse(line);
        continue;
      }
      child.stdin.write("r");
      let t = performance.now();
      const frame = JSON.parse(line);
      decode += performance.now() - t;
      assert.equal(frame.version, 1);
      t = performance.now();
      if (frame.body.metrics) {
        const prior = reader.book.channels.size;
        parsed += frame.body.metrics.length;
        try {
          reader.consume(frame);
          assert.equal(
            reader.book.channels.size,
            prior + frame.body.metrics.length,
          );
        } catch (err) {
          assert.match(err.message, /Catalog limit reached/);
          assert(prior + frame.body.metrics.length > MAX_SERIES);
          assert.equal(reader.book.channels.size, prior);
          assert(!reader.book.providers.has(frame.body.provider));
          blocked++;
        }
        install += performance.now() - t;
        const input = new TextEncoder().encode(line);
        t = performance.now();
        index.load(input.buffer);
        directory.load_us += us(performance.now() - t);
        if (parsed === total) {
          const last = frame.body.metrics.at(-1);
          t = performance.now();
          const first = index.view(initial);
          const tail = index.view({ ...initial, page: first.pages - 1 });
          directory.browse_us = us(performance.now() - t);
          pages = first.pages;
          assert.equal(first.count, total);
          assert.equal(pages, Math.ceil(total / PAGE));
          assert.equal(tail.rows.length, total - (pages - 1) * PAGE);
          finalTarget = tail.rows.at(-1).target;
          assert.equal(finalTarget.provider, frame.body.provider);
          assert.equal(finalTarget.id, last.id);
          t = performance.now();
          const found = index.view({
            ...initial,
            text: last.id,
            filters: [{ field: "provider", value: frame.body.provider }],
          });
          directory.search_us = us(performance.now() - t);
          assert(found.rows.some((r) => r.target?.id === last.id));
          const choice = index.pick(finalTarget);
          assert.deepEqual(choice.catalog.metrics, [last]);
          selected.catalog(choice.catalog);
        }
      } else {
        assert.equal(frame.body.lost, 0);
        seen += frame.body.batches.reduce((n, b) => n + b.samples.length, 0);
        for (const b of frame.body.batches) {
          if (b.provider !== finalTarget.provider) continue;
          const samples = b.samples.filter((s) => s.id === finalTarget.id);
          if (!samples.length) continue;
          const start = performance.now();
          selected.batch({ ...b, samples });
          directory.apply_us += us(performance.now() - start);
          const channel = selected.book.channels.values().next().value;
          assert.deepEqual(channel.latest.raw.sample, samples[0]);
        }
        if (!blocked) {
          reader.consume(frame);
          apply += performance.now() - t;
        }
      }
      child.stdin.write("d");
    }
  } finally {
    child.stdin.end();
  }
  assert.equal(await done, 0);
  assert.equal(report.series, total);
  assert.equal(parsed, total);
  assert.equal(seen, 192);
  if (!blocked) assert.equal(reader.book.samples, seen);
  assert.equal(reader.book.channels.size, Math.min(total, MAX_SERIES));
  const selectedSamples = selected.book.samples;
  assert.equal(selectedSamples, report.providers === 1 ? 4 : 2);
  const frontend = {
    directory: { ...directory, pages, total, selectedSamples },
    installed: reader.book.channels.size,
    rejected_catalogs: blocked,
    decode_us: us(decode),
    install_attempt_us: us(install),
    page_apply_us: blocked ? null : us(apply),
    complete: blocked === 0,
  };
  if (hosted)
    console.log("T8_DISCOVERY", JSON.stringify({ rep, ...report, frontend }));
  else
    console.log(
      "Checked discovery, process transfer, Explorer and Echo",
      total,
    );
}

for (let rep = 1; rep <= (hosted ? 3 : 1); rep++) {
  for (const total of rep === 2 ? [...tiers].reverse() : tiers)
    await run(total, rep);
}
