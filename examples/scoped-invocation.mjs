// Expose one signed operation in a private, temporary public-CLI project.
import { deliveryOwner } from "./parent-delivery.mjs";
import { once } from "node:events";
import {
  mkdtempSync,
  mkdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { join, resolve } from "node:path";
import { tmpdir } from "node:os";
import { services } from "./services.mjs";
import { native } from "./travel/runtime.mjs";

const json = (path) => JSON.parse(readFileSync(path, "utf8"));
export async function invokeScoped(dir, application, actor, route, body) {
  const owner = deliveryOwner(dir);
  if (owner) return owner(actor, route, body);
  const alias = application + "." + route;
  const work = mkdtempSync(join(tmpdir(), "fastgentic-invocation-"));
  const procs = services();
  try {
    const deployment = join(dir, "deployment.json");
    const component = resolve(dir, json(deployment).routes[route].component);
    mkdirSync(join(work, ".fastgentic"), { mode: 0o700 });
    writeFileSync(
      join(work, "fastgentic.json"),
      JSON.stringify({ public: { [alias]: route } }),
      { mode: 0o600 },
    );
    writeFileSync(join(work, "request.json"), JSON.stringify(body), {
      mode: 0o600,
    });
    const child = await procs.launch(
      "fastgentic",
      ["run", component, "--deployment", deployment, "--identity", actor],
      { cwd: work, stdio: ["ignore", "pipe", "inherit"] },
    );
    await Promise.race([
      once(child.stdout, "data", { signal: AbortSignal.timeout(30000) }),
      once(child, "exit").then(() => {
        throw Error("Private CLI receiver stopped");
      }),
    ]);
    const options = { cwd: work, timeout: 120000 };
    let reply = await native(
      "fastgentic",
      ["invoke", alias, "--input", "request.json"],
      options,
    );
    for (let i = 0; i < 12 && reply.status === "runnable"; i++)
      reply = await native("fastgentic", ["resume", reply.execution], options);
    if (reply.status !== "completed")
      throw Error("Signed receiver rejected the delivery");
    return JSON.parse(reply.output_json);
  } finally {
    await procs.close();
    rmSync(work, { recursive: true, force: true });
  }
}
