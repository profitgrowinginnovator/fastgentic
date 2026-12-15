import { copyFile, mkdir } from "node:fs/promises";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";

const output = resolve(process.argv[2] ?? "../target/catalogue-gallery");
await mkdir(output, { recursive: true });
await build({
  entryPoints: [fileURLToPath(new URL("gallery.tsx", import.meta.url))],
  bundle: true,
  format: "iife",
  platform: "browser",
  outfile: resolve(output, "gallery.js"),
});
await copyFile(new URL("index.html", import.meta.url), resolve(output, "index.html"));
