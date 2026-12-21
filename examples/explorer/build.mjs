import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
const sdk = createRequire(new URL("../../sdk/package.json", import.meta.url)),
  here = dirname(fileURLToPath(import.meta.url));
export async function buildExplorer(destination) {
  const out = resolve(destination);
  mkdirSync(out, { recursive: true });
  await sdk("esbuild").build({
    entryPoints: [join(here, "app.jsx")],
    bundle: true,
    minify: true,
    format: "esm",
    outfile: join(out, "app.js"),
    nodePaths: [dirname(dirname(sdk.resolve("react/package.json")))],
    define: { "process.env.NODE_ENV": '"production"' },
  });
  const css = readFileSync(
    sdk.resolve("@fastgentic/react/operations.css"),
    "utf8",
  );
  writeFileSync(
    join(out, "index.html"),
    readFileSync(join(here, "index.html"), "utf8").replace(
      "</head>",
      () => "<style>" + css + "</style></head>",
    ),
  );
}
if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
)
  await buildExplorer(process.argv[2]);
