import { requireValid as check, type Book } from "./model.ts";
import { fileLimit, readRecording } from "./recordings.ts";

const graphics = "graphics.presentmon";
const header = 32 + 64 + 4;
export function frameRecording(book: Book) {
  return book.providers.has(graphics);
}

// The only entry point is the native picker. A detached SDK tape, even one
// containing a claimed receipt, never acquires this in-memory group identity.
export async function readSequence(bytes: ArrayBuffer, signal: AbortSignal) {
  signal.throwIfAborted();
  check(bytes instanceof ArrayBuffer && bytes.byteLength > 1);
  const view = new DataView(bytes);
  const count = view.getUint8(0);
  check(count === 1 || count === 2);
  check(bytes.byteLength <= 1 + count * (header + fileLimit));
  let pos = 1;
  const decode = new TextDecoder("utf-8", { fatal: true });
  const runs = new Set<string>();
  const group = Symbol("verified sequence");
  const recordings = [];
  for (let i = 0; i < count; i++) {
    check(pos + header <= bytes.byteLength);
    const id = decode.decode(new Uint8Array(bytes, pos, 32));
    const sha256 = decode.decode(new Uint8Array(bytes, pos + 32, 64));
    const size = view.getUint32(pos + 96, true);
    pos += header;
    check(/^[a-f0-9]{32}$/.test(id) && !runs.has(id));
    check(/^[a-f0-9]{64}$/.test(sha256));
    check(size > 0 && size <= fileLimit && pos + size <= bytes.byteLength);
    runs.add(id);
    const payload = new Uint8Array(bytes, pos, size);
    pos += size;
    const hash = await crypto.subtle.digest("SHA-256", payload);
    signal.throwIfAborted();
    check(
      Array.from(new Uint8Array(hash), (b) =>
        b.toString(16).padStart(2, "0"),
      ).join("") === sha256,
    );
    const data = await readRecording(new Blob([payload]), signal);
    check(
      data.id === id &&
        data.book.complete &&
        data.book.providers.size === 1 &&
        frameRecording(data.book) &&
        data.run === id &&
        data.book.samples > 0,
    );
    recordings.push({
      ...data,
      name: "Frame capture " + (i + 1),
      sequence: { group, sha256, count, position: i },
    });
  }
  signal.throwIfAborted();
  check(pos === bytes.byteLength);
  return recordings;
}
export type FrameSequence = Awaited<
  ReturnType<typeof readSequence>
>[number]["sequence"];

export function comparableTapes(
  files: { id?: string; book: Book; sequence?: FrameSequence }[],
) {
  if (files.length !== 2 || !files.every((f) => f.id && f.book.complete))
    return false;
  if (!files.some((f) => frameRecording(f.book))) return true;
  const [a, b] = files.map((f) => f.sequence);
  return (
    !!a &&
    !!b &&
    a.group === b.group &&
    a.count === 2 &&
    b.count === 2 &&
    a.position === 0 &&
    b.position === 1
  );
}
