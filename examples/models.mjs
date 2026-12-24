// Populate an isolated Ollama cache with the two qualified model manifests.
import { createHash, randomBytes } from "node:crypto";
import {
  createReadStream,
  createWriteStream,
  existsSync,
  mkdirSync,
  readFileSync,
  renameSync,
  copyFileSync,
  rmSync,
} from "node:fs";
import { Readable } from "node:stream";
import { pipeline } from "node:stream/promises";
import { dirname, join, resolve } from "node:path";
import { homedir } from "node:os";
import { fileURLToPath } from "node:url";
import { assets } from "./travel/runtime.mjs";
const pins = {
  "all-minilm/22m":
    "1b226e2802dbb772b5fc32a58f103ca1804ef7501331012de126ab22f67475ef",
  "gemma3/latest":
    "a2af6cc3eb7fa8be8504abaf9b04e88f17a119ec3f04a3addf55f92841195f5a",
};
async function hash(path) {
  const h = createHash("sha256");
  for await (const b of createReadStream(path)) h.update(b);
  return h.digest("hex");
}
async function fetchFile(cache, rel, url, digest) {
  const dest = join(cache, rel);
  if (existsSync(dest) && (await hash(dest)) === digest) return;
  mkdirSync(dirname(dest), { recursive: true });
  const tmp = dest + "-" + randomBytes(6).toString("hex");
  try {
    const source = join(
      process.env.OLLAMA_MODELS ?? join(homedir(), ".ollama/models"),
      rel,
    );
    if (existsSync(source))
      await pipeline(
        createReadStream(source),
        createWriteStream(tmp, { flags: "wx" }),
      );
    else {
      const r = await fetch(url, { signal: AbortSignal.timeout(300000) });
      if (!r.ok || new URL(r.url).protocol !== "https:")
        throw new Error("Download failed for " + rel);
      await pipeline(
        Readable.fromWeb(r.body),
        createWriteStream(tmp, { flags: "wx" }),
      );
    }
    if ((await hash(tmp)) !== digest)
      throw new Error("Model checksum mismatch for " + rel);
    renameSync(tmp, dest);
  } finally {
    rmSync(tmp, { force: true });
  }
}
export function declaredModels(manifests) {
  if (!manifests.length) throw new Error("Supply at least one demo manifest");
  const names = new Set();
  for (const file of manifests) {
    const descriptor = JSON.parse(readFileSync(file, "utf8"));
    const { models } = descriptor.schema_version === 2
      ? JSON.parse(readFileSync(join(dirname(file), "launch.json"), "utf8"))
      : descriptor;
    if (!Array.isArray(models)) throw new Error("Missing model declarations");
    for (const model of models) {
      const name = model.name.replace(":", "/");
      if (!Object.hasOwn(pins, name) || model.sha256 !== pins[name])
        throw new Error("Unknown model name or digest");
      names.add(name);
    }
  }
  return [...names];
}

export async function models(names, cache) {
  for (const name of names) {
    const [model, tag] = name.split("/");
    if (!pins[name]) throw new Error("Unsupported model");
    const registry = "https://registry.ollama.ai/v2/library/" + model;
    const rel = "manifests/registry.ollama.ai/library/" + name;
    const snapshot=fileURLToPath(new URL(`./demo-models/${model}-${tag}.manifest`,import.meta.url));
    if(existsSync(snapshot)){
      if((await hash(snapshot))!==pins[name])throw Error("Pinned model metadata snapshot mismatch");
      const destination=join(cache,rel);
      if(!existsSync(destination) || (await hash(destination))!==pins[name]){
        mkdirSync(dirname(destination),{recursive:true});const temporary=destination+"-"+randomBytes(6).toString("hex");
        try{copyFileSync(snapshot,temporary);renameSync(temporary,destination);}finally{rmSync(temporary,{force:true});}
      }
    }else await fetchFile(cache, rel, registry + "/manifests/" + tag, pins[name]);
    const spec = JSON.parse(readFileSync(join(cache, rel), "utf8"));
    for (const layer of [spec.config, ...spec.layers]) {
      if (!/^sha256:[a-f0-9]{64}$/.test(layer.digest))
        throw new Error("Invalid model layer");
      await fetchFile(
        cache,
        "blobs/" + layer.digest.replace(":", "-"),
        registry + "/blobs/" + layer.digest,
        layer.digest.slice(7),
      );
    }
  }
}
if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  const mode = process.argv[2] ?? "embedding";
  if (!["embedding", "both", "manifest"].includes(mode))
    throw new Error("Usage: node examples/models.mjs embedding|both|manifest FILE...");
  const names = mode === "manifest"
    ? declaredModels(process.argv.slice(3))
    : mode === "embedding" ? ["all-minilm/22m"] : Object.keys(pins);
  if (names.length) {
    const cache = join(assets, "pr-07/embedding-models");
    await models(names, cache);
    console.log("Verified Ollama cache:", cache, names);
  }
}
