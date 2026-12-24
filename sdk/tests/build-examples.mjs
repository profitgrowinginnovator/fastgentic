import { build } from "esbuild";
import { fileURLToPath } from "node:url";
const path = (p) => fileURLToPath(new URL(p, import.meta.url));
for (const [entry, platform, out] of [
  ["embedded-headless/run.mjs", "node", "headless.mjs"],
  ["embedded-headless/work.mjs", "node", "work.mjs"],
  ["embedded-react/app.jsx", "browser", "app.js"],
]) {
  await build({
    entryPoints: [path("../../examples/" + entry)],
    platform,
    format: "esm",
    bundle: true,
    minify: true,
    jsx: "automatic",
    define: { "process.env.NODE_ENV": '"production"' },
    nodePaths: [path("../node_modules")],
    outfile: path("../../target/pr-14/" + out),
  });
}
