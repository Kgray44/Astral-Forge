import { build } from "esbuild";
import { writeFile, readFile, copyFile, rm } from "node:fs/promises";
import { existsSync } from "node:fs";
import { resolve } from "node:path";
const native = process.argv.includes("--native");
const out = native ? "dist/native" : "dist";
const ignition = "./experience/first-ignition";
const production = process.env.ASTRAL_IGNITION;
const score =
  native &&
  !process.argv.includes("--plain") &&
  !!production &&
  ["First-Ignition.wav", "Awakening.wav"].every((file) =>
    existsSync(resolve(production, "Score", file)),
  );
const plate = score && existsSync(resolve(production, "Approach.png"));
const licensed =
  (!native ||
    ["binary-orbits", "luminous-type", "staggered-text"].every((k) =>
      existsSync(ignition + "/restricted-assets/" + k + ".tsx"),
    )) &&
  ["astral-shell", "staggered-text", "particle-chart"].every((name) =>
    existsSync("restricted-assets/" + name + ".tsx"),
  ) &&
  !process.argv.includes("--plain");
const directory = native
  ? (
      await build({
        entryPoints: ["ui/explorer/directory.worker.ts"],
        bundle: true,
        minify: true,
        write: false,
        format: "iife",
      })
    ).outputFiles[0].text
  : "";
await build({
  entryPoints: [native ? "ui/native.tsx" : "ui/main.jsx"],
  bundle: true,
  minify: true,
  jsx: "automatic",
  assetNames: "[name]",
  plugins: [
    {
      name: "sky-plates",
      setup(b) {
        // CSS and the preload scanner share each file. Keep the film
        // texture embedded for WebGL in offline file previews.
        b.onLoad({ filter: /[\\/]sky[\\/].*\.png$/ }, async ({ path }) => ({
          contents: await readFile(path),
          loader: "file",
        }));
      },
    },
    {
      name: "private-shell-cadence",
      setup(b) {
        b.onResolve({ filter: /^@react-three\/fiber$/ }, (args) => {
          if (args.importer.endsWith("astral-shell.tsx"))
            return { path: resolve("ui/cadence.jsx") };
        });
      },
    },
  ],
  alias: {
    "motion-kit": licensed ? "./ui/pro.jsx" : "./ui/plain.jsx",
    "ignition-kit": ignition + (licensed ? "/private.jsx" : "/plain.jsx"),
  },
  loader: {
    ".woff2": "dataurl",
    ".woff": "dataurl",
    ".png": "dataurl",
    ".svg": "dataurl",
  },
  outfile: out + "/core.js",
  define: {
    "process.env.NODE_ENV": '"production"',
    __SCORE__: JSON.stringify(score),
    __DIRECTORY_WORKER__: JSON.stringify(directory),
    __PLATE__: JSON.stringify(plate),
  },
});
if (native) {
  // Optional Emberwild scans stay out of the shell, Astral and Folio.
  // Bundle to classic local scripts to support both WebView2 and offline
  // file previews under the existing CSP. No fetch or remote font access.
  const scans = { bark: "bark_willow_02", stone: "mossy_rock", floor: "forest_ground_04" };
  const materials = "./ui/universes/emberwild/materials/";
  for (const pass of ["color", "relief"]) {
    const normal = pass === "relief";
    const values = {};
    for (const [slot, source] of Object.entries(scans)) {
      const file = materials + source + (normal ? "_nor_gl" : "_diff") + "_1k.jpg";
      values[slot + (normal ? "Normal" : "")] =
        "data:image/jpeg;base64," + (await readFile(file)).toString("base64");
    }
    if (!normal)
      values.sky = (await readFile(materials + "forest_slope_1k.hdr")).toString("base64");
    await writeFile(out + "/grove-" + pass + ".js",
      "document.currentScript.maps=" + JSON.stringify(values) + ";");
  }
  for (const file of ["First-Ignition.wav", "Awakening.wav", "Approach.png"]) {
    const dest = resolve(out, file);
    const image = file.endsWith(".png");
    if (image ? plate : score)
      await copyFile(resolve(production, image ? "." : "Score", file), dest);
    else await rm(dest, { force: true });
  }
}
await writeFile(
  out + "/index.html",
  `<!doctype html><html lang="en"><head>
<meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
${native ? "" : `<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'self' 'unsafe-inline'; script-src 'self'; font-src data:; img-src data: blob:; worker-src blob:">`}
${native ? ["stars", "ion", "veil"].map(name => '<link rel="preload" as="image" href="' + name + '.png">').join("") : ""}
<title>Astral Forge · ${native ? "Ignite the Core" : "First Light"}</title><link rel="stylesheet" href="core.css"></head>
<body><div id="root">Connecting to Sentinel…</div><script src="core.js"></script></body></html>`,
);
console.log(
  licensed ? "Private React Bits Pro build" : "Public static motion fallback",
);
