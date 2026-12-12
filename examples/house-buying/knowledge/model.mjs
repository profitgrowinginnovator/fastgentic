import assert from "node:assert/strict";
import { join } from "node:path";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { setTimeout as delay } from "node:timers/promises";
import { assets } from "../../travel/runtime.mjs";
import { models } from "../../models.mjs";
import { preparedAddress } from "../../demo-endpoint.mjs";
export const adviceAddress = preparedAddress("127.0.0.1:49328");
export async function startAdviceModels(local) {
  const cache = join(assets, "pr-07/embedding-models");
  await models(["gemma3/latest", "all-minilm/22m"], cache);
  // Prepared qualification already has a Rust-owned, dynamically allocated
  // model service. Never load a second model on the historical source port.
  const prepared = Boolean(process.env.FASTGENTIC_DEMO_PORTS);
  const child = prepared ? null : await local.launch("ollama", ["serve"], {
    stdio: "ignore",
    env: {
      ...process.env,
      OLLAMA_HOST: adviceAddress,
      OLLAMA_MODELS: cache,
      OLLAMA_NO_CLOUD: "1",
    },
  });
  for (let i = 0; ; i++) {
    if ((child && child.exitCode !== null) || i > 100)
      throw Error("Local model failed to start");
    let response;
    try {
      response = await fetch("http://" + adviceAddress + "/api/tags", {
        signal: AbortSignal.timeout(500),
      });
    } catch {}
    if (response?.ok) {
      const tags = await response.json();
      for (const [model,tag] of [["gemma3","latest"],["all-minilm","22m"]]) {
        const digest=createHash("sha256").update(readFileSync(join(cache,"manifests/registry.ollama.ai/library",model,tag))).digest("hex");
        assert.ok(tags.models?.some(entry=>entry.name===`${model}:${tag}` && entry.digest===digest),"Advice model endpoint does not match its verified model contents");
      }
      break;
    }
    await delay(150);
  }
  const warm = await fetch("http://" + adviceAddress + "/api/generate", {
    method: "POST",
    body: JSON.stringify({
      model: "gemma3:latest",
      prompt: "",
      stream: false,
      keep_alive: "10m",
    }),
    signal: AbortSignal.timeout(180000),
  });
  assert.equal(warm.status,200,"Owned advice model warmup was rejected");
  assert.equal((await warm.json()).done, true);
  return {prepared,reused:prepared,address:adviceAddress};
}
