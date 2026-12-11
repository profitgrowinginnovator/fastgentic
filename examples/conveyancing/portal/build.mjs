import { createRequire } from "node:module";
import { mkdirSync, copyFileSync } from "node:fs";
import { dirname, resolve, join } from "node:path";
import { fileURLToPath } from "node:url";
const sdk = createRequire(
  new URL("../../../sdk/package.json", import.meta.url),
);
const src = dirname(fileURLToPath(import.meta.url));
const dest = process.argv[2];
if (!dest)
  throw Error(
    "Usage: node examples/conveyancing/portal/build.mjs OUTPUT_DIRECTORY",
  );
mkdirSync(dest, { recursive: true });
await sdk("esbuild").build({
  entryPoints: [join(src, "app.jsx")],
  bundle: true,
  minify: true,
  loader: { ".jpg": "dataurl" },
  format: "esm",
  outfile: resolve(dest, "app.js"),
  nodePaths: [dirname(dirname(sdk.resolve("react/package.json")))],
  define: { "process.env.NODE_ENV": '"production"' },
});
copyFileSync(join(src, "index.html"), join(dest, "index.html"));
