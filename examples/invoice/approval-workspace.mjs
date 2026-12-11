// Serve with the public SDK gateway using the releases signed by fastgentic build.
import { mkdirSync, readFileSync, copyFileSync, writeFileSync } from "node:fs";
import { join, resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";
const [source, destination] = process.argv.slice(2);
if (!source || !destination)
  throw Error("Supply the built invoice project and a new workspace directory");
const project = resolve(source),
  work = resolve(destination);
const load = (name) => JSON.parse(readFileSync(join(project, name), "utf8"));
const approval = load("application.routes.json").validate;
const policy = JSON.parse(approval.manifest);
if (
  policy.capability !== "validate" ||
  policy.contract !== "invoice.validate@1" ||
  policy.max_grants.length !== 0
)
  throw Error(
    "Build the standard invoice application before preparing its approval workspace",
  );
const store = JSON.parse(load("infrastructure.release.json").manifest);
if (
  store.contract !== "local.execution-store@1" ||
  store.tenant !== policy.tenant
)
  throw Error(
    "Build the matching local infrastructure before preparing its approval workspace",
  );
process.umask(0o077);
mkdirSync(work, { mode: 0o700 });
const save = (name, value) =>
  writeFileSync(join(work, name), JSON.stringify(value), {
    flag: "wx",
    mode: 0o600,
  });
mkdirSync(join(work, "state"));
save("validate.release.json", approval);
save("deployment.json", {
  trust_roots: load(".fastgentic/trust.json"),
  identities: {
    reviewer: {
      tenant: policy.tenant,
      actor: "invoice-reviewer",
      scopes: ["invoke:validate"],
    },
    store: {
      tenant: policy.tenant,
      actor: "store",
      scopes: ["invoke:execution-store", "execution-store.manage", "fs:state"],
    },
  },
  routes: {
    validate: {
      component: join(project, "application.wasm"),
      release: join(work, "validate.release.json"),
    },
    "execution-store": {
      component: join(project, "infrastructure.wasm"),
      release: join(project, "infrastructure.release.json"),
      infrastructure: true,
      files: [
        {
          scope: "fs:state",
          path: join(work, "state"),
          guest_path: "/data",
          read_only: false,
        },
      ],
    },
  },
  execution_store: {
    identity: "store",
    route: "execution-store",
    contract: store.contract,
    policy_ref: "local",
  },
  execution_limits: { deadline_ms: 60000, fuel: 200000000, dispatch_depth: 4 },
});
save("profile.json", {
  actor: "reviewer",
  workspace_deployment: "deployment.json",
  public: { "invoice.validate": ["validate", policy.contract] },
  components: ["TaskActions@1", "ExecutionStatus@1"],
});
const here = dirname(fileURLToPath(import.meta.url)),
  sdk = createRequire(new URL("../../sdk/package.json", import.meta.url));
await sdk("esbuild").build({
  entryPoints: [join(here, "approval.jsx")],
  bundle: true,
  minify: true,
  format: "esm",
  outfile: join(work, "web/app.js"),
  nodePaths: [dirname(dirname(sdk.resolve("react/package.json")))],
  define: { "process.env.NODE_ENV": '"production"' },
});
copyFileSync(join(here, "approval.html"), join(work, "web/index.html"));
