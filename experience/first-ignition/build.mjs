import { build } from "esbuild";
import { mkdir, writeFile, copyFile } from "node:fs/promises";
import { existsSync } from "node:fs";
import { fileURLToPath } from "node:url";
process.chdir(fileURLToPath(new URL(".", import.meta.url)));
const pro =
  !process.argv.includes("--plain") &&
  ["binary-orbits", "staggered-text", "luminous-type"].every((k) =>
    existsSync("restricted-assets/" + k + ".tsx"),
  );
await mkdir("dist", { recursive: true });
for (const name of ["capture", "preview"]) {
  const input = name === "capture" ? "capture.js" : "index.jsx";
  if (!existsSync(input)) continue;
  await build({
    absWorkingDir: process.cwd(),
    entryPoints: [input],
    bundle: true,
    minify: true,
    jsx: "automatic",
    alias: { "motion-kit": pro ? "./private.jsx" : "./plain.jsx" },
    define: { "process.env.NODE_ENV": '"production"' },
    loader: {
      ".woff2": "dataurl",
      ".woff": "dataurl",
      ".svg": "dataurl",
      ".wav": "dataurl",
      ".png": "dataurl",
    },
    outfile: "dist/" + name + ".js",
  });
  await writeFile(
    "dist/" + (name === "capture" ? "capture" : "index") + ".html",
    `<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; font-src data:; img-src data: blob:; media-src 'self' data:; worker-src blob:"><title>First Ignition · Astral Forge</title>` +
      (name === "preview" ? '<link rel="stylesheet" href="preview.css">' : "") +
      '</head><body style="margin:0;background:#040b16">' +
      (name === "preview" ? '<div id="root"></div>' : "<canvas></canvas>") +
      '<script src="' +
      name +
      '.js"></script></body></html>',
  );
}
if (existsSync("preview.jsx")) {
  const score = process.env.OUT;
  if (!score) throw Error("Point OUT to the score output directory");
  for (const song of ["Awakening", "First-Ignition"])
    await copyFile(score + "/Score/" + song + ".wav", "dist/" + song + ".wav");
}
console.log(pro ? "Private Pro adapters selected" : "Plain adapters selected");
