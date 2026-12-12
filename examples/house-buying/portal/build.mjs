import { createRequire } from "node:module";
import { mkdirSync, copyFileSync, readFileSync } from "node:fs";
import { dirname, resolve, join } from "node:path";
import { fileURLToPath } from "node:url";
const sdk = createRequire(
  new URL("../../../sdk/package.json", import.meta.url),
);
const src = dirname(fileURLToPath(import.meta.url));
const dest = process.argv[2];
if (!dest)
  throw Error(
    "Usage: node examples/house-buying/portal/build.mjs OUTPUT_DIRECTORY",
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
  define: {
    "process.env.NODE_ENV": '"production"',
    __SHOWCASE_ADVISORY_ROLES__: JSON.stringify(
      Object.keys(
        JSON.parse(
          readFileSync(join(src, "../knowledge/buyer-firm.json"), "utf8"),
        ).capabilities,
      ),
    ),
  },
});
copyFileSync(join(src, "index.html"), join(dest, "index.html"));
