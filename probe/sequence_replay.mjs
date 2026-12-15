// The ignored native integration test supplies a synthetic sequence over stdin.
import assert from "node:assert/strict";
import { readSequence, comparableTapes } from "../ui/explorer/frames.ts";
const parts = [];
let bytes = 0;
for await (const part of process.stdin) {
  bytes += part.length;
  assert.ok(bytes <= 2 * (8 * 1024 * 1024 + 100) + 1);
  parts.push(part);
}
const payload = Uint8Array.from(Buffer.concat(parts)).buffer;
const pair = await readSequence(payload, new AbortController().signal);
assert.deepEqual(
  pair.map((x) => x.id),
  ["b".repeat(32), "a".repeat(32)],
);
assert.ok(comparableTapes(pair));
for (const { book } of pair) {
  assert.equal(book.samples, 27);
  assert.equal(
    [...book.channels.values()].find((s) => s.id === "FrameTime")?.points
      .length,
    3,
  );
}
console.log(
  "Synthetic T4 sequence verified in Explorer, two ordered runs, 54 observations.",
);
