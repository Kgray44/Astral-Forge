// Consume only the synthetic example. No hardware provider, network, UI or live sampling.
import { strict as assert } from "node:assert";
import { execFileSync } from "node:child_process";
import { statSync, statfsSync, readdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const [stage, exe, scope] = process.argv.slice(2);
const hosted = scope === "--hosted";
assert(
  stage &&
    exe &&
    (scope === "--check" || (hosted && process.env.GITHUB_ACTIONS === "true")),
);
const modes = ["passive", "standard", "engineering", "benchmark", "diagnostic"];
const runs = hosted ? 4 : 1;
const root = resolve(stage);
const moduleAt = (name) =>
  import(pathToFileURL(join(root, "ui", "explorer", name + ".ts")).href);
const { keyOf } = await moduleAt("model");
const { readRecording } = await moduleAt("recordings");
const files = hosted && process.platform === "linux";
if (files) {
  const disk = statfsSync(root);
  assert(
    disk.bavail * disk.bsize > 512 * 1024 * 1024,
    "insufficient scratch space",
  );
}
const output = execFileSync(resolve(exe), [scope], {
  cwd: root,
  timeout: 100_000,
  encoding: "utf8",
  maxBuffer: 16 * 1024 * 1024,
  windowsHide: true,
});
const lines = output.trim().split(/\r?\n/);
assert.equal(lines.length, runs * modes.length);
const seen = new Set();
const scratch = join(root, "echo-qualification");
if (files)
  assert.equal(
    readdirSync(scratch).length,
    lines.length + runs * 2,
    "unexpected journal or missing file",
  );
for (const line of lines) {
  const { wire, ...record } = JSON.parse(line);
  const { rep, mode, width, period_us, base, candidate } = record;
  assert(
    Number.isInteger(rep) && rep >= 0 && rep < runs && modes.includes(mode),
  );
  const key = mode + "/" + rep;
  assert(!seen.has(key));
  seen.add(key);
  const time = performance.now();
  const { format, book } = await readRecording(
    new Blob([wire]),
    new AbortController().signal,
  );
  record.explorer_us = Math.round((performance.now() - time) * 1000);
  assert.equal(format, "Sentinel v1");
  assert.equal(book.channels.size, width + 1);
  let total = 0;
  let visualBreaks = 0;
  for (const [provider, n, period] of [
    ["fast", width, period_us],
    ["slow", 1, 5000000],
  ]) {
    for (let i = 0; i < n; i++) {
      const s = book.channels.get(keyOf(provider, "test." + i));
      assert.equal(s.verification, "Synthetic");
      assert.equal(s.points.length, 20000000 / period);
      for (const [index, p] of s.points.entries()) {
        const at = index * period;
        assert.equal(p.seq, index + 1);
        assert.equal(p.mono, at);
        assert.equal(p.us, 1700000000000000 + at);
        // Preserve source loss separately from a UI line break after stale time.
        assert.equal(s.stale, 3100000);
        assert.equal(p.raw.gap, index === 0);
        assert.equal(p.gap, index === 0 || period > s.stale);
        if (p.gap && !p.raw.gap) visualBreaks++;
        assert.equal(p.quality, "Good");
        assert.equal(p.number, (at / 1000 + i) % 101);
        total++;
      }
    }
  }
  record.freshness_breaks = visualBreaks;
  assert.equal(visualBreaks, mode === "passive" ? 9 : 3);
  assert.equal(total, base.samples);
  assert.equal(total, candidate.samples);
  assert.equal(candidate.echo.history.verified_batches, base.batches);
  assert.equal(candidate.echo.reopened, files);
  if (files) {
    const file = statSync(
      join(scratch, rep + "-" + modes.indexOf(mode) + ".sqlite"),
    );
    assert.equal(file.size, candidate.echo.db_bytes_5s.at(-1));
    record.allocated_bytes = file.blocks * 512;
  }
  if (mode === "diagnostic") {
    const arms = [...candidate.write_comparison].sort(
      (a, b) => a.max_group - b.max_group,
    );
    assert.deepEqual(
      arms.map((a) => a.max_group),
      [1, 8],
    );
    assert.equal(arms[0].writes, 204);
    assert(arms[1].writes < arms[0].writes);
    for (const arm of arms) {
      assert.equal(arm.history.verified_batches, 204);
      if (files) {
        const name =
          rep +
          "-" +
          modes.indexOf(mode) +
          ".group-" +
          arm.max_group +
          ".sqlite";
        assert.equal(statSync(join(scratch, name)).size, arm.db_bytes);
      }
    }
  }
  if (hosted) console.log("T8_PIPELINE", JSON.stringify(record));
  else
    console.log(
      "Verified",
      mode,
      total,
      "samples across Sentinel, Echo and Explorer",
    );
}
