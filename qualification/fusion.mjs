// Recorded batches, synthetic T10 transport and transit times. No native IPC.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { open } from "node:fs/promises";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

// Exercise whole pages, including a malformed tail after an otherwise valid
// frame. Reset exactly as Session.pull does before requesting a fresh catalog.
function exerciseReader({ Book, Stream, historical, keyOf }, catalog, batches) {
  const { provider } = catalog;
  const id = batches[0].samples[0].id;
  const book = new Book(true);
  const stream = new Stream(book);
  const update = { version: 1, body: {
    run: batches[0].stamp.run, mono_us: batches.at(-1).stamp.mono_us,
    cursor: batches.length, lost: 0, skipped: 0, dropped: 0, providers: [],
    frames: batches.map((batch, i) => ({ catalog: i ? null : catalog, batch })),
  } };
  const lane = () => book.channels.get(keyOf(provider, id));
  const page = { truncated: false, epochs: [{ catalog, batches }] };
  stream.consume(update, 0);
  assert.equal(lane().points.length, 0);
  assert.deepEqual(lane().latest.raw.sample, batches.at(-1).samples[0]);
  book.watch([keyOf(provider, id)]);
  assert.deepEqual(lane().points, [lane().latest]);
  stream.reset();
  stream.consume(update, 0);
  assert.deepEqual(lane().points.map((p) => p.raw.sample), batches.map((b) => b.samples[0]));
  assert.deepEqual(historical(page, lane()).points, lane().points);
  assert.equal(historical({ ...page, truncated: true }, lane()).message, "Partial history · query limit");
  // Vary a single identity dimension while the persistent system anchor stays fixed.
  for (const change of [
    (epoch) => { epoch.batches[0].stamp.run += ".other"; },
    (epoch) => { epoch.batches[0].stamp.boot += ".other"; },
    (epoch) => {
      epoch.catalog.provider_version = "2.0.0";
      for (const b of epoch.batches) b.provider_version = "2.0.0";
    },
    (epoch) => { epoch.catalog.metrics[0].cadence.stale_us += 1; },
    (epoch) => { epoch.catalog.devices[0].anchor.Persistent += ".replacement"; },
  ]) {
    const prior = structuredClone(page.epochs[0]);
    change(prior);
    const result = historical({ ...page, epochs: [prior, ...page.epochs] }, lane());
    assert.equal(result.message, "Different device or definition excluded");
    assert.deepEqual(result.points, lane().points);
  }
  for (const corrupt of [
    (u) => { u.version++; },
    (u) => { u.body.cursor++; },
    (u) => { u.body.mono_us--; },
    (u) => { u.body.frames.at(-1).batch.sequence--; },
    (u) => { u.body.frames.at(-1).batch.samples[0].age_us = -1; },
    (u) => { u.body.frames.at(-1).batch.samples[0].id += ".unknown"; },
    (u) => { u.body.frames.at(-1).batch.stamp.run += ".other"; },
    (u) => { u.body.frames[0].catalog = null; },
  ]) {
    stream.reset();
    const bad = structuredClone(update);
    corrupt(bad);
    assert.throws(() => stream.consume(bad, 0));
    stream.reset();
    assert.equal(book.channels.size, 0);
    assert.deepEqual(stream.request(), { run: "", after: 0, known: {} });
    stream.consume(update, 0);
    assert.deepEqual(lane().points.map((p) => p.raw.stamp), batches.map((b) => b.stamp));
  }
}

async function replay(stage, battery) {
  const moduleAt = (name) =>
    import(pathToFileURL(resolve(stage, "fusion/ui/explorer", name + ".ts")).href);
  const { Book, keyOf, current } = await moduleAt("model");
  const { Stream, historical } = await moduleAt("stream");
  const inputs = [
    ["sentinel/tests/fixtures/psapi-process-count.json", 5],
    ["gpu/src/radeon.json", 6],
    ["etw/fixtures/memory-info.json", 4],
  ];
  if (battery) inputs.push([null, 8]);
  const book = new Book(true);
  const stream = new Stream(book);
  let total = 0;
  for (const [path, expected] of inputs) {
    const file = await open(path ? join(stage, "crates", path) : battery, "r");
    let data;
    try {
      const st = await file.stat();
      assert(st.isFile() && st.size > 0 && st.size <= 1 << 20);
      data = Buffer.alloc(st.size);
      assert.equal((await file.read(data)).bytesRead, st.size);
    } finally {
      await file.close();
    }
    if (!path)
      assert.equal(
        createHash("sha256").update(data).digest("hex"),
        "6b22f1287d92ad365d5c2af6dd047e1694ee9e0d1c1a900796d25c8e4488f899",
      );
    const { version, body } = JSON.parse(data);
    const { catalog, batches, closed } = body;
    assert.equal(version, 1);
    assert.equal(closed, true);
    const { provider } = catalog;
    if (provider === "windows.performance")
      exerciseReader({ Book, Stream, historical, keyOf }, catalog, batches);
    const run = batches[0].stamp.run;
    stream.reset();
    assert.deepEqual(stream.request(), { run: "", after: 0, known: {} });
    let seen = 0;
    for (const [i, batch] of batches.entries()) {
      const update = {
        version,
        body: {
          run, mono_us: batch.stamp.mono_us + 2000, cursor: i + 1,
          lost: 0, dropped: 0, skipped: 0, providers: [],
          frames: [{ catalog: i === 0 ? catalog : null, batch }],
        },
      };
      stream.consume(update, 1.25);
      assert.deepEqual(stream.request(), {
        run, after: i + 1, known: { [provider]: catalog.generation },
      });
      for (const sample of batch.samples) {
        const s = book.channels.get(keyOf(provider, sample.id));
        assert.deepEqual(s.latest.raw.sample, sample);
        assert.deepEqual(s.latest.raw.stamp, batch.stamp);
        assert.equal(s.age, sample.age_us + 3250);
        if (sample.value === null) assert.equal(s.latest.number, null);
        if (s.state === "Available" && sample.quality === "Good") {
          const expired = current(s, true, s.received + s.stale / 1000 + 1, "Live");
          assert.equal(expired.quality, "Stale");
          assert.equal(expired.value, "—");
          assert.equal(current(s, true, s.received, "Paused").value, "—");
        }
        seen++;
      }
      assert.throws(() => stream.consume(update, 0), /Bad cursor/);
    }
    assert.equal(seen, expected);
    total += seen;
    const sample = batches[0].samples[0];
    const lane = book.channels.get(keyOf(provider, sample.id));
    const page = { truncated: false, epochs: [{ catalog, batches }] };
    const restored = historical(page, lane);
    assert.equal(restored.message, undefined);
    assert.deepEqual(restored.points[0].raw.sample, sample);
    const changed = structuredClone(page);
    changed.epochs[0].catalog.metrics.find((m) => m.id === sample.id).original_id += ".changed";
    assert.equal(historical(changed, lane).points.length, 0);
    const status = { run, mono_us: batches.at(-1).stamp.mono_us + 3000,
      cursor: batches.length + 2, lost: 2, skipped: 1, dropped: 3, providers: [], frames: [] };
    status.changes = [{ cursor: status.cursor, utc_us: batches.at(-1).stamp.utc_us,
      device: "synthetic", from: "D3", to: "D0" }];
    status.lost_changes = 1;
    stream.consume({ version, body: status }, 0);
    assert.equal(stream.lostChanges, 1);
    assert.equal(book.events.at(-2).title, "Adapter power state");
    assert.equal(stream.skipped, 1);
    assert.equal(stream.dropped, 3);
    assert(stream.wire.interrupted.has(provider));
    stream.consume({ version, body: { ...status, run: run + ".next", cursor: 0, lost: 0, changes: [], lost_changes: 0 } }, 0);
    assert.equal(stream.lostChanges, 0);
    assert.equal(book.channels.size, 0);
    assert.deepEqual(stream.request().known, {});
  }
  console.log("T10 Stream and historical replay", inputs.length, "tapes", total, "observations");
}

replay(...process.argv.slice(2)).catch((err) => {
  console.error("Fusion replay failed.", err.stack?.match(/fusion\.mjs:\d+/)?.[0]);
  process.exitCode = 1;
});
