// Prepare the qualified MCP adapter and its application for the public CLI.
import { randomBytes, createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { resolve, join } from "node:path";
import { fileURLToPath } from "node:url";

if (process.argv.length !== 3)
  throw new Error("Usage: node examples/invoice/serve-mcp.mjs NEW_DIRECTORY");
const root = join(
  process.env.FASTGENTIC_EXAMPLE_ASSETS ??
    fileURLToPath(new URL("../../target", import.meta.url)),
  "pr-08",
);
const project = resolve(process.argv[2]);
const wasm = join(root, "application/application.wasm");
const infra = join(root, "profile/local-mcp.wasm");
const load = async (path) => JSON.parse(await readFile(path, "utf8"));
const save = (name, data) =>
  writeFile(join(project, name), JSON.stringify(data, null, 2) + "\n");
const digest = (bytes) => createHash("sha256").update(bytes).digest("hex");
const appHash = digest(await readFile(wasm));
const profile = await load(join(root, "profile/definition.json"));
if (profile.bindings.mcp.application_sha256 !== appHash)
  throw new Error("MCP profile and application digests differ");
const lock = join(root, "profile/local-mcp.lock.json");
if ((await load(lock)).composed !== digest(await readFile(infra)))
  throw new Error("MCP profile lock mismatch");
const cli = (args, cwd) =>
  execFileSync("fastgentic", args, { cwd, stdio: "inherit", timeout: 120000 });
cli(["init", project]);
await mkdir(join(project, ".fastgentic/mcp"));
const token = randomBytes(32).toString("hex");
await writeFile(join(project, ".fastgentic/mcp-token"), token, {
  mode: 0o600,
  flag: "wx",
});
const listener = "127.0.0.1:49408";
const scopes = [
  "invoke:validate",
  "tcp:listen:" + listener,
  "http:token-sha256:" + digest(token),
];
await save(".fastgentic/mcp/app.lock", { composed: appHash });
const routes = {};
let trust;
for (const [route, contract, component, componentLock, grants] of [
  ["validate", "invoice.validate@1", wasm, ".fastgentic/mcp/app.lock", []],
  ["mcp", "local.mcp@1", infra, lock, scopes],
]) {
  const bindings = `.fastgentic/mcp/${route}-bindings.json`;
  const output = `.fastgentic/mcp/${route}`;
  await save(bindings, {
    routes: { [route]: { capability: route, contract, max_grants: grants } },
    identities: {},
  });
  cli(
    [
      "package-profile",
      "--component",
      component,
      "--lock",
      componentLock,
      "--bindings",
      bindings,
      "--signing-key",
      ".fastgentic/development.pem",
      "--key-id",
      "development",
      "--tenant",
      "acme",
      "--expiry-ms",
      "2000000000000",
      "--output",
      output,
    ],
    project,
  );
  const deployment = await load(join(project, output, "deployment.json"));
  trust = deployment.trust_roots;
  const entry = deployment.routes[route];
  routes[route] = {
    ...entry,
    infrastructure: route === "mcp",
    component: join(output, entry.component),
    release: join(output, entry.release),
  };
}
await save("deployment.json", {
  routes,
  trust_roots: trust,
  identities: {
    operator: {
      tenant: "acme",
      actor: "alice",
      scopes: ["invoke:mcp", ...scopes],
    },
  },
  execution_limits: {
    fuel: 2000000000,
    deadline_ms: 120000,
    dispatch_depth: 8,
  },
});
await save("input.json", { listen: listener });
const config = await load(join(project, "fastgentic.json"));
await save("fastgentic.json", { ...config, public: { "invoice.mcp": "mcp" } });
console.log("Inside the project, run:");
console.log(
  "fastgentic run .fastgentic/mcp/mcp/infrastructure.wasm --deployment deployment.json --identity operator",
);
console.log(
  "In another terminal in the project, run: fastgentic invoke invoice.mcp --input input.json",
);
