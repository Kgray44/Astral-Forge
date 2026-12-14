import { parts, micro, wordmark } from "./paths.mjs";
import { mkdirSync, writeFileSync } from "node:fs";
import colors from "../color/tokens.json" with { type: "json" };
const defs =
  "<defs>" +
  Object.entries({
    ice: ["#195575", "#26d7f3", "#0f5479"],
    steel: ["#294559", "#111b28", "#ff9037"],
    night: ["#a1deef", "#47718c", "#ffaf52"],
    hot: ["#ffdc83", "#f98c36", "#4a2318"],
    body: ["#ab5230", "#1b2433", "#101621"],
    blue: ["#14cef5", "#97ffff", "#fff8de"],
  })
    .map(
      ([id, stops]) =>
        '<linearGradient id="' +
        id +
        '" x2="0" y2="1">' +
        stops
          .map(
            (color, i) =>
              '<stop offset="' + i / 2 + '" stop-color="' + color + '"/>',
          )
          .join("") +
        "</linearGradient>",
    )
    .join("") +
  "</defs>";
const svg = (box, content, color = colors.obsidian) =>
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="' +
  box +
  '" color="' +
  color +
  '" role="img" aria-label="Astral Forge">' +
  content +
  "</svg>";
function save(name, body) {
  const path = new URL("../" + name + ".svg", import.meta.url);
  mkdirSync(new URL(".", path), { recursive: true });
  writeFileSync(path, body + "\n");
}
const palettes = {
  primary: ["ice", "body", "#101621", "hot", "steel", "blue"],
  dark: ["ice", "#54728a", "#254259", "hot", "night", "blue"],
  light: ["#08627c", "body", "#101621", "#b9510d", "steel", "blue"],
  flat: [
    "#138eae",
    colors.obsidian,
    "#080f1a",
    "#ffa340",
    "#1d394a",
    colors.cyan,
  ],
  white: ["#fff"],
  black: ["#000"],
  micro: [colors.cyan, colors.white, colors.gold],
  icon: [colors.cyan, "#aac1d2", "#7091ae", colors.gold, "#e4f4fc", "#0882a5"],
};
function mark(name) {
  const pal = palettes[name];
  return Object.entries(name === "micro" ? micro : parts)
    .map(([key, path], i) => {
      if (pal.length === 1 && ["base", "lip", "heart"].includes(key)) return "";
      let fill = pal[i] || pal[0];
      if (!fill.startsWith("#")) fill = "url(#" + fill + ")";
      return (
        '<path id="' +
        key +
        '" fill="' +
        fill +
        '" fill-rule="evenodd" d="' +
        path +
        (key === "star" && pal.length === 1 ? parts.heart : "") +
        '"/>'
      );
    })
    .join("");
}
for (const name of Object.keys(palettes))
  save("emblem/" + name, svg("-500 -450 1000 1000", defs + mark(name)));
save(
  "emblem/loading",
  svg(
    "-500 -450 1000 1000",
    defs +
      mark("dark") +
      "<style>@media(prefers-reduced-motion:no-preference){#heart,#orbit{animation:pulse 1.8s ease-in-out infinite alternate}#orbit{animation-delay:-.55s}@keyframes pulse{from{opacity:.48}to{opacity:1}}}</style>",
  ),
);
for (const theme of ["light", "dark"]) {
  const ink = theme === "dark" ? colors.white : colors.obsidian;
  save(
    "wordmark/horizontal-" + theme,
    svg(
      "-795 -54 1590 210",
      '<g transform="translate(-690 40) scale(.19)">' +
        defs +
        mark(theme) +
        '</g><g transform="translate(96 0)">' +
        wordmark() +
        "</g>",
      ink,
    ),
  );
  save(
    "wordmark/signature-" + theme,
    svg(
      "-830 -490 1660 1500",
      defs +
        '<g transform="translate(0 -40) scale(.93)">' +
        mark(theme) +
        '</g><g transform="translate(0 560)">' +
        wordmark() +
        '</g><g text-anchor="middle" fill="currentColor"><text y="792" font-family="Arial,sans-serif" font-size="41" letter-spacing="8">ADAPTIVE PERFORMANCE INTELLIGENCE</text><text y="895" font-family="Georgia,serif" font-style="italic" font-size="48">Observe. Understand. Refine. Transcend.</text></g>',
      ink,
    ),
  );
}
save("wordmark/astral-forge", svg("-710 -12 1420 124", wordmark()));
