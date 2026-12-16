import { gzipSync } from "node:zlib";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
const sdk = createRequire(new URL("../../sdk/package.json", import.meta.url));
export async function compileCatalogue(directory) {
  const {
    outputFiles: [bundle],
  } = await sdk("esbuild").build({
    entryPoints: [
      fileURLToPath(new URL("./catalogue-app.jsx", import.meta.url)),
    ],
    nodePaths: [
      fileURLToPath(new URL("../../sdk/node_modules/", import.meta.url)),
    ],
    bundle: true,
    minify: true,
    legalComments: "eof",
    platform: "browser",
    format: "iife",
    write: false,
    supported: { "inline-script": true },
    define: { "process.env.NODE_ENV": '"production"' },
  });
  if (bundle.contents.length > 1024 * 1024 || /<\/script/i.test(bundle.text))
    throw Error("Catalogue bundle exceeds the signed script limits");
  const compressed = gzipSync(bundle.contents);
  if (compressed.length > 256 * 1024)
    throw Error("Compressed catalogue exceeds 256 KiB");
  const file = join(directory, "catalogue-app.js.gz.b64");
  writeFileSync(file, compressed.toString("base64"));
  return {
    file,
    integrity: createHash("sha256").update(bundle.contents).digest("base64"),
    styleIntegrity: createHash("sha256")
      .update(
        readFileSync(
          new URL("../../sdk/packages/react/presentation.css", import.meta.url),
        ),
      )
      .digest("base64"),
  };
}
