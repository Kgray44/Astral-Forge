// Starforge construction grid. Origin at the celestial crossing, positive Y down.
export const star =
  "M0 -414 C38 -69 57 -42 356 0 C92 15 30 44 0 307 C-30 44 -92 15 -356 0 C-57 -42 -38 -69 0 -414Z";
export const heart =
  "M0 -184 C9 -24 20 -12 144 -7 C20 -2 10 8 0 153 C-10 8 -20 -2 -144 -7 C-20 -12 -9 -24 0 -184Z";
export const anvil =
  "M-431 154 Q-421 170 -400 188 Q-330 254 -191 292 C-108 315 -98 405 -211 453 L-237 515 H-84 C-41 455 41 455 84 515 H237 L211 453 C60 391 108 231 370 222 Q391 220 431 154 H48 Q12 218 0 377 Q-12 218 -48 154Z";
export const lip =
  "M-431 154 H-48 L-39 175 Q-369 172 -431 154Z M431 154 H48 L39 175 Q369 172 431 154Z";
export const base =
  "M-136 515 C-84 390 84 390 136 515 H84 C41 455 -41 455 -84 515Z";
const arc =
  "M49 -302 C191 -282 303 -173 331 -28 L285 -34 C269 -150 179 -265 49 -302Z M330 28 Q322 85 293 133 L254 133 Q277 86 285 32Z";
const mirror = (s) => s.replace(/([0-9]+) (-?[0-9]+)/g, "-$1 $2");
export const orbit =
  arc +
  " " +
  mirror(arc) +
  " M145 346 Q190 327 251 254 Q228 259 198 279 Q168 311 145 346Z M-226 303 Q-199 329 -145 346 L-181 319Z";
export const parts = { orbit, anvil, base, lip, star, heart };
export const micro = {
  orbit:
    "M-332 -56 Q-290 -253 -77 -294 Q-233 -219 -240 -69Z M332 -56 Q290 -253 77 -294 Q233 -219 240 -69Z",
  star: "M0 -440 Q32 -40 384 0 Q48 19 0 255 Q-48 19 -384 0 Q-32 -40 0 -440Z",
  anvil:
    "M-450 155 H-117 L0 378 L117 155 H450 Q420 225 334 240 C154 268 123 358 218 431 L252 515 H87 Q0 421 -87 515 H-252 L-218 431 Q-85 316 -252 276 Q-385 233 -450 155Z",
};
// Single-line capitals. Drawn at cap height 100. Optical spacing belongs to the run.
const glyphs = {
  A: [92, "M0 100L46 0L92 100 M24 64H68"],
  S: [76, "M73 12C54 -6 5 -3 5 24C5 56 72 38 72 74C72 103 25 108 1 87"],
  T: [84, "M0 0H84 M42 0V100"],
  R: [78, "M4 100V0H43C86 0 86 54 43 54H4 M39 54L79 100"],
  L: [68, "M4 0V100H68"],
  F: [70, "M4 100V0H70 M4 48H58"],
  O: [96, "M48 0C111 0 111 100 48 100C-15 100 -15 0 48 0Z"],
  G: [94, "M87 15C57 -17 1 1 1 50C1 98 53 114 89 88V55H53"],
  E: [71, "M71 0H4V100H71 M4 48H59"],
  B: [78, "M4 0V100H43C87 100 86 48 43 48H4 M4 0H43C80 0 80 48 43 48"],
  V: [90, "M0 0L45 100L90 0"],
  U: [86, "M4 0V61C4 113 82 113 82 61V0"],
  N: [90, "M4 100V0L86 100V0"],
  D: [88, "M4 0V100H34C102 100 102 0 34 0Z"],
  I: [8, "M4 0V100"],
  C: [88, "M84 15C56 -16 1 1 1 50C1 99 56 116 84 85"],
  ".": [10, "M5 90V100"],
  " ": [61, ""],
};
export function run(text, gap = 40) {
  let w = 0;
  const letters = Array.from(text, (char, i) => {
    const [width, path] = glyphs[char];
    const x = w;
    w +=
      width +
      gap -
      (["TA", "RA", "AL", "TR"].includes(text.slice(i, i + 2)) ? 9 : 0);
    return { x, path };
  });
  return { letters, width: w - gap };
}
export function wordmark() {
  const { letters, width } = run("ASTRAL FORGE");
  return (
    '<g fill="none" stroke="currentColor" stroke-width="8" stroke-linejoin="round" transform="translate(' +
    -width / 2 +
    ' 0)">' +
    letters
      .map(
        ({ x, path }) =>
          '<path transform="translate(' + x + ')" d="' + path + '"/>',
      )
      .join("") +
    "</g>"
  );
}
