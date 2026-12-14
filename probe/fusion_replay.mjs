// Test-only stdin from recorded_restart. No paths, bytes or identifiers in receipts.
import { isDeepStrictEqual } from "node:util";
import { Book, keyOf } from "../ui/explorer/model.ts";
import { Stream, historical } from "../ui/explorer/stream.ts";
import { Sentinel } from "../ui/explorer/sentinel.ts";

const check = (value) => {
  if (!value) throw Error("Replay mismatch");
};
try {
  let bytes = 0;
  const chunks = [];
  for await (const chunk of process.stdin) {
    bytes += chunk.byteLength;
    check(bytes <= 8 * 1024 * 1024);
    chunks.push(chunk);
  }
  const { updates, history, count, nulls } = JSON.parse(
    Buffer.concat(chunks).toString("utf8"),
  );
  const book = new Book(true),
    stream = new Stream(book);
  let live = 0,
    missing = 0,
    reopened = 0;
  for (const update of updates) {
    check(update.body.frames.length >= 1);
    for (const frame of update.body.frames) {
      stream.consume(
        {
          version: update.version,
          body: {
            ...update.body,
            frames: [frame],
            cursor: stream.request().after + 1,
          },
        },
        0,
      );
      const { batch } = frame;
      for (const p of batch.samples) {
        const lane = book.channels.get(keyOf(batch.provider, p.id));
        const point = lane.latest;
        check(lane.verification === "Recorded");
        check(
          point.us === batch.stamp.utc_us - p.age_us &&
            point.seq === batch.sequence,
        );
        check(
          point.quality === p.quality && isDeepStrictEqual(point.raw.sample, p),
        );
        if (p.value === null) check(point.number === null);
        else if ("Gauge" in p.value) check(point.number === p.value.Gauge);
        live++;
        if (p.value === null) missing++;
      }
    }
  }
  for (const page of history) {
    check(!page.truncated);
    for (const epoch of page.epochs) {
      const checkBook = new Book();
      const wire = new Sentinel(checkBook);
      wire.catalog(epoch.catalog);
      for (const b of epoch.batches) {
        wire.batch(b);
        for (const s of b.samples) {
          const p = checkBook.channels.get(keyOf(b.provider, s.id)).latest;
          check(
            p.seq === b.sequence &&
              p.quality === s.quality &&
              isDeepStrictEqual(p.raw.sample, s),
          );
          reopened++;
        }
      }
      const selected = epoch.batches[0]?.samples[0]?.id;
      if (selected) {
        const lane = checkBook.channels.get(
          keyOf(epoch.catalog.provider, selected),
        );
        const result = historical({ epochs: [epoch], truncated: false }, lane);
        check(!result.message && result.points.length === lane.points.length);
      }
    }
  }
  check(live === count && missing === nulls && reopened === count && count > 0);
} catch {
  process.exitCode = 1;
}
