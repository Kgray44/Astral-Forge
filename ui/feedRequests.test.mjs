import assert from "node:assert/strict";
import test from "node:test";
import { feedRequests } from "./feedRequests.ts";

function setup() {
  let hidden = false;
  const calls = [];
  const output = [];
  const feed = feedRequests(
    () => hidden,
    () => output.push("hide"),
    async (current) => {
      const call = Promise.withResolvers();
      calls.push(call);
      const { value, projection } = await call.promise;
      if (!current()) return;
      if (projection) await projection;
      if (current()) output.push(value);
    },
    () => output.push("failed"),
  );
  return { ...feed, calls, output, setHidden: (v) => { hidden = v; feed.visibility(); } };
}

test("a pending foreground reply cannot undo a native suspension", async () => {
  const f = setup();
  const request = f.poll();
  f.suspend();
  f.calls[0].resolve({value: 1});
  await request;
  assert.deepEqual(f.output, ["hide"]);
  assert.equal(f.calls.length, 1);
});

test("restore waits for a new reply and combines a burst of resize events", async () => {
  const f = setup();
  const request = f.poll();
  f.suspend();
  for (let i = 0; i < 25; i++) f.restore();
  assert.equal(f.calls.length, 1);
  f.calls[0].reject(Error("obsolete"));
  await new Promise((r) => setImmediate(r));
  assert.equal(f.calls.length, 2);
  assert.deepEqual(f.output, ["hide"]);
  f.calls[1].resolve({value: 2});
  await request;
  assert.deepEqual(f.output, ["hide", 2]);
  assert.equal(f.calls.length, 2);
});

test("document hide during projection invalidates the old result through restore", async () => {
  const f = setup();
  const projection = Promise.withResolvers();
  const request = f.poll();
  f.calls[0].resolve({value: 1, projection: projection.promise});
  await Promise.resolve();
  f.setHidden(true);
  await f.poll();
  f.restore();
  assert.equal(f.calls.length, 1);
  f.setHidden(false);
  projection.resolve();
  await new Promise((r) => setImmediate(r));
  assert.deepEqual(f.output, ["hide"]);
  f.calls[1].resolve({value: 3});
  await request;
  assert.deepEqual(f.output, ["hide", 3]);
});

test("a second suspend cancels the queued read and a later restore still works", async () => {
  const f = setup();
  const request = f.poll();
  f.suspend();
  f.restore();
  f.suspend();
  f.calls[0].resolve({value: 1});
  await request;
  assert.equal(f.calls.length, 1);
  f.restore();
  f.calls[1].resolve({value: 4});
  await new Promise((r) => setImmediate(r));
  assert.deepEqual(f.output, ["hide", "hide", 4]);
});

test("report current failures and suppress late work after unmount", async () => {
  const f = setup();
  const request = f.poll();
  await f.poll();
  f.calls[0].reject(Error("failed"));
  await request;
  assert.deepEqual(f.output, ["failed"]);
  const last = f.poll();
  f.suspend();
  f.restore();
  f.close();
  f.calls[1].reject(Error("unmounted"));
  await last;
  await f.poll();
  assert.equal(f.calls.length, 2);
  assert.deepEqual(f.output, ["failed", "hide"]);
});

test("a timer read started while minimized cannot publish across restore", async () => {
  const f = setup();
  f.suspend();
  const timer = f.poll(); // WebView2 can keep document.hidden false.
  f.restore();
  f.calls[0].resolve({value: 1});
  await new Promise((r) => setImmediate(r));
  assert.deepEqual(f.output, ["hide"]);
  f.calls[1].resolve({value: 2});
  await timer;
  assert.deepEqual(f.output, ["hide", 2]);
});
