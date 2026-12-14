import { writeFile, mkdir } from "node:fs/promises";

// Pull only known components. Neither the credential nor the response belongs in Git.
const key = process.env.REACTBITS_LICENSE_KEY;
if (!key) throw Error("Set REACTBITS_LICENSE_KEY in your private environment.");
await mkdir("restricted-assets", { recursive: true });
for (const name of ["astral-shell", "staggered-text", "particle-chart"]) {
  const response = await fetch(
    "https://pro.reactbits.dev/api/r/starter/" + name + "-css.json",
    {
      headers: { Authorization: "Bearer " + key },
      redirect: "error",
      signal: AbortSignal.timeout(15000),
    },
  );
  if (!response.ok) throw Error(name + " registry HTTP " + response.status);
  const item = await response.json();
  for (const file of item.files) {
    const leaf = file.path.split("/").pop();
    if (!/^[\w.-]+\.(css|tsx|ts)$/.test(leaf) || file.content.length > 500000)
      throw Error("Unexpected registry file");
    await writeFile("restricted-assets/" + leaf, file.content);
    console.log(leaf, file.content.length);
  }
}
