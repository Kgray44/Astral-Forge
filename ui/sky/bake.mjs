// Rebuild the original transparent gas and point layers with Node 24.
// The desktop ships just the PNGs. No noise loops or per-star DOM at runtime.
import { writeFileSync } from "node:fs";
import { deflateSync, crc32 } from "node:zlib";

let seed = 1717;
const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
const grid = Float32Array.from({ length: 256 * 256 }, random);
const at = (x, y) => grid[(x & 255) + ((y & 255) << 8)];
const smooth = (t) => t * t * (3 - 2 * t);
const unit = (x) => Math.max(0, Math.min(1, x));
const mix = (a, b, t) => a + (b - a) * t;
function noise(x, y) {
  const i = Math.floor(x), j = Math.floor(y);
  const u = smooth(x - i), v = smooth(y - j);
  return mix(mix(at(i,j), at(i+1,j), u), mix(at(i,j+1), at(i+1,j+1), u), v);
}
function fbm(x, y, octaves = 6) {
  let value = 0, amplitude = 0.48;
  for (let i = 0; i < octaves; ++i) {
    value += amplitude * (noise(x, y) - 0.5);
    const next = 1.67 * x + 1.21 * y + 13;
    y = 1.67 * y - 1.21 * x + 4;
    x = next;
    amplitude *= 0.56;
  }
  return value;
}
function word(v) {
  const b = Buffer.alloc(4);
  b.writeUInt32BE(v);
  return b;
}
function chunk(tag, data = Buffer.alloc(0)) {
  const body = Buffer.concat([Buffer.from(tag), data]);
  return Buffer.concat([word(data.length), body, word(crc32(body))]);
}
function png(name, width, height, palette, pixels) {
  const rows = Buffer.alloc((width + 1) * height);
  for (let y = 0; y < height; ++y)
    rows.set(pixels.subarray(y * width, (y + 1) * width), (width + 1) * y + 1);
  writeFileSync(new URL(name + ".png", import.meta.url), Buffer.concat([
    Buffer.from("89504e470d0a1a0a","hex"),
    chunk("IHDR", Buffer.concat([word(width), word(height), Buffer.from([8,3,0,0,0])])),
    chunk("PLTE", Buffer.from(palette.flatMap(p => p.slice(0,3)))),
    chunk("tRNS", Buffer.from(palette.map(p => p[3]))),
    chunk("IDAT", deflateSync(rows, { level: 9 })), chunk("IEND"),
  ]));
}

// A whorl with a dark interior and narrow, scattering rims. Offset the
// inner dust lanes against the emitting gas before projecting the density.
function wisp(name, offset, colours) {
  const width = 896, height = 704;
  const pixels = new Uint8Array(width * height);
  for (let i = 0; i < pixels.length; ++i) {
    const x = (i % width) * 2 / width - 1;
    const y = Math.floor(i / width) * 2 / height - 1;
    const r = Math.hypot(x, y);
    if (r >= 1) continue;
    const falloff = smooth(unit((1 - r) * 3.5));
    const a = 3.5 * (1 - r) ** 2 + 0.48 * fbm(x * 4, y * 4 + offset);
    const u = x * Math.cos(a) - y * Math.sin(a);
    const v = x * Math.sin(a) + y * Math.cos(a);
    const q = u + 0.39 * fbm(u * 4 + offset, v * 5);
    const t = v + 0.45 * fbm(u * 3, v * 5 - offset);
    const lace = fbm(q * 16, t * 27 + offset, 5);
    const d = t + q * 0.34 + 0.08 * lace;
    const stream = Math.exp(-Math.abs(d) * 4.8);
    const rim = Math.exp(-Math.abs(d + lace * 0.16 - 0.105) * 31);
    const dust = fbm(q * 7 + 8, t * 9 + offset + lace * 1.3, 7);
    const density = (0.12 + stream + 0.65 * rim) * Math.max(0, 0.47 + dust * 1.5 + lace);
    const alpha = unit(falloff * density * 0.95);
    const tint = unit(0.43 - q * 0.55 + dust + 0.25 * lace);
    pixels[i] = Math.round(tint * 3) * 64 + Math.round(63 * alpha);
  }
  const palette = colours.flatMap(rgb => Array.from({length:64}, (_,i) => {
    const f = i / 63;
    return [...rgb.map(c => mix(c * 0.47, c, f) + 36 * f ** 3), 242 * f];
  }));
  png(name, width, height, palette, pixels);
}
wisp("ion", 32, [[109,94,206],[78,109,205],[53,151,205],[114,204,216]]);
wisp("veil", 11, [[212,146,110],[148,94,179],[99,111,209],[91,179,216]]);

const w = 1536, h = 1024;
const points = new Uint8Array(w * h);
for (let i = 0; i < 2100; ++i) {
  const x = 12 + random() * (w - 24);
  const y = 12 + random() * (h - 24);
  const power = random() ** 7;
  const size = 0.43 + power * 0.68;
  const range = power > 0.8 ? 11 : 3;
  for (let j = -range; j <= range; j++) {
    for (let k = -range; k <= range; k++) {
      const px = Math.round(x) + k, py = Math.round(y) + j;
      const r2 = (px-x)**2 + (py-y)**2;
      const light = (0.48 + power) * Math.exp(-r2 / (size*size))
        + 0.16 * power ** 3 * Math.exp(-r2 / 25);
      const index = py * w + px;
      points[index] = Math.max(points[index], Math.round(255 * unit(light)));
    }
  }
}
png("stars", w, h, Array.from({length:256}, (_,i) => [
  113 + i * 0.48, 178 + i * 0.29, 255, i,
]), points);
