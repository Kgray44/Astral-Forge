// Download only the three selected CSS components into ignored private storage.
import { mkdir, writeFile } from "node:fs/promises";
const key = process.env.REACTBITS_LICENSE_KEY;
if (!key) throw Error("Private registry key required");
const out = new URL("restricted-assets/", import.meta.url);
await mkdir(out, { recursive: true });
for (const name of ["binary-orbits", "luminous-type", "staggered-text"]) {
  const res = await fetch(
    "https://pro.reactbits.dev/api/r/starter/" + name + "-css.json",
    {
      headers: { Authorization: "Bearer " + key },
      redirect: "error",
      signal: AbortSignal.timeout(15000),
    },
  );
  if (!res.ok) throw Error(name + " HTTP " + res.status);
  for (const { path, content } of (await res.json()).files) {
    const file = path.split("/").pop();
    if (!/^[\w-]+\.(tsx|ts|css)$/.test(file) || content.length > 500000)
      throw Error("Unexpected file");
    await writeFile(new URL(file, out), content);
    console.log(file);
  }
}
