import { build } from "esbuild";
import { writeFile } from "node:fs/promises";
import { existsSync } from "node:fs";
import { resolve } from "node:path";
const licensed =
  ["astral-shell", "staggered-text", "particle-chart"].every((name) =>
    existsSync("restricted-assets/" + name + ".tsx"),
  ) && !process.argv.includes("--plain");
await build({
  entryPoints: ["ui/main.jsx"],
  bundle: true,
  minify: true,
  jsx: "automatic",
  plugins: [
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
  alias: { "motion-kit": licensed ? "./ui/pro.jsx" : "./ui/plain.jsx" },
  loader: { ".woff2": "dataurl", ".woff": "dataurl" },
  outfile: "dist/core.js",
  define: { "process.env.NODE_ENV": '"production"' },
});
await writeFile(
  "dist/index.html",
  `<!doctype html><html lang="en"><head>
<meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'self' 'unsafe-inline'; script-src 'self'; font-src data:; img-src data: blob:; worker-src blob:">
<title>Astral Forge · First Light</title><link rel="stylesheet" href="core.css"></head>
<body><div id="root">Connecting to Sentinel…</div><script src="core.js"></script></body></html>`,
);
console.log(
  licensed ? "Private React Bits Pro build" : "Public static motion fallback",
);
