// Create a separate signed read-only inspection profile; never edit the business deployment.
import {
  mkdirSync,
  copyFileSync,
  readFileSync,
  writeFileSync,
  existsSync,
} from "node:fs";
import { join, resolve } from "node:path";
import { native, read, write, sha } from "../travel/runtime.mjs";
export function inspectionDeployment(source) {
  const profile = join(source, "profile.json");
  const name = existsSync(profile)
    ? read(profile).workspace_deployment
    : undefined;
  if (
    name !== undefined &&
    (typeof name !== "string" || !/^[a-zA-Z0-9_-]+\.json$/.test(name))
  )
    throw Error("Invalid workspace deployment reference");
  return read(join(source, name ?? "deployment.json"));
}
export async function prepareObserver(workspace, destination, component) {
  const source = resolve(workspace),
    out = resolve(destination);
  const deployment = inspectionDeployment(source);
  const store = deployment.routes[deployment.execution_store.route];
  const state = store.files.find(
    (f) => f.guest_path === "/data" && f.scope === "fs:state",
  );
  if (!state || state.read_only)
    throw Error("A durable business execution store is required");
  const tenant =
    deployment.identities[deployment.execution_store.identity].tenant;
  mkdirSync(out, { mode: 0o700 });
  copyFileSync(component, join(out, "observer.wasm"));
  write(join(out, "lock.json"), { composed: sha(readFileSync(component)) });
  const scopes = [
    "fs:history",
    "execution:observe-own",
    "execution:inspect-own",
    "execution:inspect-tenant",
    "audit:read",
    "audit:export",
  ];
  // Scalar receipt metadata only. No prompt, generated text, citation text or reasoning.
  for (const [target, route] of Object.entries(deployment.routes)) {
    const contract = JSON.parse(
      read(resolve(source, route.release)).manifest,
    ).contract;
    const pointers =
      contract === "local.model-compose@1"
        ? ["/model", "/status", "/tokens/input", "/tokens/output"]
        : contract === "local.policy-index@1"
          ? ["/citation/id", "/citation/version", "/citation/embedding"]
          : [];
    for (const pointer of pointers)
      scopes.push(`observe-field:${target}:${pointer}`);
  }
  const identity = (actor, grants) => ({
    tenant,
    actor,
    scopes: ["invoke:history", ...grants],
  });
  const owner = Object.values(deployment.identities).find(
    (i) => i.actor !== "store" && i.scopes.some((s) => s.startsWith("invoke:")),
  )?.actor;
  if (!owner) throw Error("No business actor available");
  write(join(out, "bindings.json"), {
    identities: {
      operator: identity("showcase-inspector", scopes),
      owner: identity(
        owner,
        scopes.filter(
          (s) => s !== "execution:inspect-tenant" && !s.startsWith("audit:"),
        ),
      ),
      stranger: identity(
        "unassigned-visitor",
        scopes.filter(
          (s) => s !== "execution:inspect-tenant" && !s.startsWith("audit:"),
        ),
      ),
      bare: identity(owner, ["fs:history", "execution:observe-own"]),
      foreign: {
        ...identity("showcase-inspector", scopes),
        tenant: tenant + "-foreign",
      },
    },
    routes: {
      history: {
        capability: "execution-store",
        contract: "local.execution-history@1",
        max_grants: scopes,
        files: [
          {
            scope: "fs:history",
            path: resolve(source, state.path),
            guest_path: "/data",
            read_only: true,
          },
        ],
      },
    },
  });
  await native("fastgentic", [
    "package-profile",
    "--component",
    join(out, "observer.wasm"),
    "--lock",
    join(out, "lock.json"),
    "--bindings",
    join(out, "bindings.json"),
    "--signing-key",
    join(source, ".fastgentic/development.pem"),
    "--key-id",
    "inspection",
    "--tenant",
    tenant,
    "--expiry-ms",
    "4102444800000",
    "--output",
    join(out, "profile"),
  ]);
  const config = read(join(out, "profile/deployment.json"));
  config.execution_limits = {
    deadline_ms: 60000,
    fuel: 200000000,
    dispatch_depth: 2,
  };
  for (const route of Object.values(config.routes)) {
    route.component = resolve(out, "profile", route.component);
    route.release = resolve(out, "profile", route.release);
  }
  write(join(out, "deployment.json"), config);
  writeFileSync(join(out, ".gitignore"), "*\n", { mode: 0o600 });
  const appRoute = Object.values(deployment.routes).find(
    (route) => route.component !== store.component,
  );
  let artifact;
  if (appRoute) {
    const trust = join(out, "application-trust.json");
    write(trust, deployment.trust_roots);
    const verified = await native("fastgentic", [
      "inspect",
      appRoute.component,
      "--release",
      appRoute.release,
      "--trust",
      trust,
    ]);
    const canonical = join(out, "canonical.json");
    await native("fastgentic", [
      "export",
      appRoute.component,
      "--release",
      appRoute.release,
      "--trust",
      trust,
      "-o",
      canonical,
    ]);
    if (
      verified.verified !== true ||
      sha(readFileSync(canonical)) !== verified.definition_sha256
    )
      throw Error("Signed canonical definition mismatch");
    artifact = join(out, "artifact.json");
    write(artifact, {
      application_digest: sha(readFileSync(appRoute.component)),
      definition_sha256: verified.definition_sha256,
      verified: true,
      profile: JSON.parse(readFileSync(store.release, "utf8")).manifest
        ? JSON.parse(JSON.parse(readFileSync(store.release, "utf8")).manifest)
            .contract
        : "Unavailable",
      capabilities: Object.keys(verified.exports),
    });
  }
  return {
    deployment: join(out, "deployment.json"),
    identity: "operator",
    route: "history",
    ...(artifact ? { artifact, definition: join(out, "canonical.json") } : {}),
  };
}
