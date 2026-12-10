import { createServer } from "node:net";
import { once } from "node:events";
import assert from "node:assert/strict";
import { join } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { assets } from "../../travel/runtime.mjs";
export async function startLegalModel(procs) {
  const addr = "127.0.0.1:49273";
  const probe = createServer();
  probe.listen({ host: "127.0.0.1", port: 49273, exclusive: true });
  try {
    await once(probe, "listening");
  } catch (error) {
    throw Error("Cannot start the legal model. Check loopback port 49273.", {
      cause: error,
    });
  }
  await new Promise((resolve, reject) =>
    probe.close((error) => (error ? reject(error) : resolve())),
  );
  const model = await procs.launch("ollama", ["serve"], {
    stdio: "ignore",
    env: {
      ...process.env,
      OLLAMA_HOST: addr,
      OLLAMA_MODELS: join(assets, "pr-07/embedding-models"),
      OLLAMA_NO_CLOUD: "1",
    },
  });
  for (let i = 0; ; i++) {
    if (model.exitCode !== null || i > 100)
      throw Error("Local model failed to start");
    try {
      if (
        (
          await fetch("http://" + addr + "/api/tags", {
            signal: AbortSignal.timeout(500),
          })
        ).ok
      )
        break;
    } catch {}
    await delay(150);
  }
  const warm = await fetch("http://" + addr + "/api/generate", {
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
