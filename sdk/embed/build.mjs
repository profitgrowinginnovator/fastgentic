import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";

await build({
  entryPoints: [fileURLToPath(new URL("webchat.tsx", import.meta.url))],
  outfile: resolve(process.argv[2] ?? "../target/webchat-embed/webchat.js"),
  bundle: true,
  platform: "browser",
  format: "iife",
  globalName: "Fastgentic",
  minify: true,
});
