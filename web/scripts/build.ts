import { mkdir, rm } from "node:fs/promises";
import path from "node:path";
import tailwindPlugin from "bun-plugin-tailwind";

const rootDir = path.resolve(import.meta.dir, "..");
const distDir = path.join(rootDir, "dist");

await rm(distDir, { recursive: true, force: true });
await mkdir(distDir, { recursive: true });

const result = await Bun.build({
  entrypoints: [path.join(rootDir, "src", "main.tsx")],
  outdir: distDir,
  target: "browser",
  format: "esm",
  minify: true,
  reactCompiler: true,
  naming: {
    entry: "app.[ext]",
    asset: "asset-[hash].[ext]",
  },
  plugins: [tailwindPlugin],
});

if (!result.success) {
  for (const log of result.logs) {
    console.error(log);
  }
  process.exit(1);
}

const cssOutputs = result.outputs.filter((output) => output.path.endsWith(".css"));
const cssOutput = cssOutputs[0];
if (cssOutput) {
  const targetCssPath = path.join(distDir, "app.css");
  if (cssOutput.path !== targetCssPath) {
    await Bun.write(targetCssPath, await cssOutput.text());
    await rm(cssOutput.path, { force: true });
  }
}

const html = `<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>Kindle Wi-Fi Setup · Agent Runway</title>
    <link rel="stylesheet" href="/app.css" />
  </head>
  <body>
    <div id="root"></div>
    <script type="module" src="/app.js"></script>
  </body>
</html>
`;

await Bun.write(path.join(distDir, "index.html"), html);
