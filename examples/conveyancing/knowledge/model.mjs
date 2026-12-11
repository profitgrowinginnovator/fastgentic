import assert from "node:assert/strict";
import { join } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { assets } from "../../travel/runtime.mjs";
import { models } from "../../models.mjs";
export const adviceAddress = "127.0.0.1:49328";
export async function startAdviceModels(local) {
  const cache = join(assets, "pr-07/embedding-models");
  await models(["gemma3/latest", "all-minilm/22m"], cache);
  const child = await local.launch("ollama", ["serve"], {
    stdio: "ignore",
    env: {
      ...process.env,
      OLLAMA_HOST: adviceAddress,
      OLLAMA_MODELS: cache,
      OLLAMA_NO_CLOUD: "1",
    },
  });
  for (let i = 0; ; i++) {
    if (child.exitCode !== null || i > 100)
      throw Error("Local model failed to start");
    try {
      if (
        (
          await fetch("http://" + adviceAddress + "/api/tags", {
            signal: AbortSignal.timeout(500),
          })
        ).ok
      )
        break;
    } catch {}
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
  assert.equal((await warm.json()).done, true);
}
