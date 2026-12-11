import { demoExpiry } from "../demo-budget.mjs";
import { createHash, randomBytes } from "node:crypto";
import { mkdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { assets, native, read, release, write } from "../travel/runtime.mjs";

const serviceNames = ["search", "identity", "bank", "calendar", "registry"];
export async function preparePropertyServices(work) {
  const built = join(assets, "pr-19"),
    app = read(new URL("./application.json", import.meta.url)),
    tenant = "fictional-buyer-firm";
  await native("fastgentic", ["init", join(work, "project")]);
  mkdirSync(join(work, "state"), { mode: 0o700 });
  const manage = ["execution-store.manage", "fs:state"];
  const infra = {
    state: {
      capability: "execution-store",
      contract: "local.execution-store@1",
      max_grants: manage,
      files: [
        {
          scope: "fs:state",
          path: join(work, "state"),
          guest_path: "/data",
          read_only: false,
        },
      ],
    },
  };
  const routes = {},
    appBindings = {},
    identities = {
      store: {
        actor: "service-store",
        tenant,
        scopes: ["invoke:state", ...manage],
      },
    };
  const capabilities = Object.entries(app.capabilities);
  for (const [i, service] of serviceNames.entries()) {
    const target = service + "_service",
      port = 49531 + i;
    const entries = capabilities.filter(
      ([, cap]) => cap.config.target === target,
    );
    const gr = Array.from(
      new Set(entries.flatMap(([, cap]) => cap.permissions)),
    ).sort();
    const dir = join(work, service);
    mkdirSync(dir, { mode: 0o700 });
    const peerDir = join(work, "peers", service);
    mkdirSync(peerDir, { mode: 0o700, recursive: true });
    const bearer = randomBytes(32).toString("hex");
    write(join(dir, "service.json"), {
      service,
      port,
      case_id: "FG-CONV-001",
      bearer,
    });
    write(join(peerDir, "connection.json"), {
      address: "127.0.0.1:" + port,
      bearer,
    });
    infra[target] = {
      capability: "mcp-client",
      contract: "local.mcp-client@1",
      max_grants: gr.filter((s) => s !== "invoke:" + target),
      files: [
        {
          scope: "fs:mcp-client",
          path: peerDir,
          guest_path: "/peer",
          read_only: true,
        },
      ],
    };
    identities[service] = {
      actor: service + "-worker",
      tenant,
      scopes: [...gr, ...entries.map(([route]) => "invoke:" + route)],
    };
    for (const [route, cap] of entries)
      appBindings[route] = {
        capability: route,
        contract: app.application_id + "." + route + "@1",
        max_grants: cap.permissions,
        files: [],
      };
  }
  const expiryMs = String(demoExpiry());
  let trust;
  for (const [name, component, bindings] of [
    ["app", join(built, "propertyservices/application.wasm"), appBindings],
    ["infrastructure", join(built, "infrastructure.wasm"), infra],
  ]) {
    const lock = join(work, "lock.json"),
      spec = join(work, "bindings.json"),
      out = join(work, name);
    write(lock, {
      composed: createHash("sha256")
        .update(readFileSync(component))
        .digest("hex"),
    });
    write(spec, { identities, routes: bindings });
    await native("fastgentic", [
      "package-profile",
      "--component",
      component,
      "--lock",
      lock,
      "--bindings",
      spec,
      "--signing-key",
      join(work, "project/.fastgentic/development.pem"),
      "--key-id",
      "development",
      "--tenant",
      tenant,
      "--expiry-ms",
      expiryMs,
      "--output",
      out,
    ]);
    const signed = read(join(out, "deployment.json"));
    trust = signed.trust_roots;
    for (const [route, r] of Object.entries(signed.routes))
      routes[route] = {
        ...r,
        component: join(out, r.component),
        release: join(out, r.release),
        infrastructure: name === "infrastructure",
      };
  }
  const policy = read(join(release(), "resource-policy.json"));
  policy.infrastructure_routes = Object.keys(infra);
  write(join(work, "deployment.json"), {
    identities,
    routes,
    trust_roots: trust,
    resource_policy: policy,
    execution_limits: {
      deadline_ms: 60000,
      fuel: 200000000,
      dispatch_depth: 8,
    },
    execution_store: {
      identity: "store",
      route: "state",
      contract: "local.execution-store@1",
      policy_ref: "local",
    },
  });
}
