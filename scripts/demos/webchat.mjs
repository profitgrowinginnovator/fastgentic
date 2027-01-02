// Publisher-only tooling. Emit public assets and an unsigned recipe. The native
// factory owns enrollment, secrets, session-specific bindings and release signing.
import {
  copyFileSync,
  cpSync,
  readFileSync,
  readdirSync,
  mkdirSync,
  writeFileSync,
  existsSync,
  unlinkSync,
} from "node:fs";
import { execFileSync } from "node:child_process";
import { dirname, join, resolve, basename } from "node:path";
import { createHash } from "node:crypto";
import { modelMetadata } from "./model-metadata.mjs";
import { npmNotices } from "./notices.mjs";
const [scratch, dest, exe, manifestPath] = process.argv.slice(2);
const lib = resolve(process.env.FASTGENTIC_RELEASE_LIB);
const source = resolve(scratch),
  out = resolve(dest),
  cli = resolve(exe);
const json = (file) => JSON.parse(readFileSync(file, "utf8"));
const descriptor = json(manifestPath),
  launchPath =
    descriptor.schema_version === 2
      ? join(dirname(manifestPath), "launch.json")
      : manifestPath,
  spec = json(launchPath),
  config = json(join(dirname(manifestPath), "webchat.json"));
if (
  descriptor.schema_version === 2 &&
  (descriptor.id !== spec.id ||
    descriptor.version !== spec.version ||
    descriptor.application.source !== "./application.wasm" ||
    !Object.hasOwn(config.applications, config.root) ||
    createHash("sha256").update(JSON.stringify(spec)).digest("hex") !==
      descriptor.launch_sha256)
)
  throw Error("Descriptor and launch definition disagree");
const digest = (file) =>
  createHash("sha256").update(readFileSync(file)).digest("hex");
const mkdir = (p) => mkdirSync(p, { recursive: true, mode: 0o700 });
const save = (path, data) => {
  mkdir(dirname(path));
  writeFileSync(path, JSON.stringify(data) + "\n");
};
const copy = (a, b) => {
  mkdir(dirname(b));
  copyFileSync(a, b);
};
const run = (program, ...args) =>
  execFileSync(program, args, { timeout: 300000, stdio: "inherit" });
const node = (script, ...args) => run(process.execPath, script, ...args);
const compiler = join(lib, "fastgentic-compiler");
const tools = join(lib, "tools");
process.env.P3_DEV_ROOT = tools;
const resources = resolve("target/webchat-providers");
const provider = (f) => join(resources, f);
if (existsSync(source) || existsSync(out))
  throw Error("Choose fresh package directories");
mkdir(source);
const web = join(source, "web");
if (config.workQueues) {
  const workspace = join(source, "workspace.json");
  save(workspace, { ...json(config.workspace), workQueues: config.workQueues });
  node("sdk/embed/build-workspace.mjs", workspace, web);
} else node("sdk/embed/build-workspace.mjs", config.workspace, web);
// Match the reviewed JSON overlays, including action references and UI bindings.
function merge(base, patch) {
  const object = (value) =>
    value !== null && typeof value === "object" && !Array.isArray(value);
  if (!object(base) || !object(patch)) return patch;
  return Object.fromEntries(
    Object.entries({ ...base, ...patch }).map(([key, value]) => [
      key,
      Object.hasOwn(base, key) && Object.hasOwn(patch, key)
        ? merge(base[key], patch[key])
        : value,
    ]),
  );
}
const apps = {};
for (const [id, file] of Object.entries(config.applications)) {
  const base = json(file);
  const definition = config.overlays?.[id]
    ? merge(base, json(config.overlays[id]))
    : base;
  for (const [from, to] of Object.entries(config.rename?.[id] ?? {})) {
    if (
      !Object.hasOwn(definition.capabilities, from) ||
      Object.hasOwn(definition.capabilities, to) ||
      !/^[a-z][a-z0-9_]*$/.test(to)
    )
      throw Error("Invalid capability rename");
    definition.capabilities[to] = definition.capabilities[from];
    delete definition.capabilities[from];
    if (Object.hasOwn(definition.exports ?? {}, from)) {
      if (Object.hasOwn(definition.exports, to))
        throw Error("Duplicate export");
      definition.exports[to] = definition.exports[from];
      delete definition.exports[from];
    }
  }
  const reg = join(source, id + "-registry"),
    input = join(source, id + ".json"),
    build = join(source, id + "-build");
  const catalogue = join(lib, "registry");
  const install = (ref) => {
    if (!ref) return;
    if (!/^[a-z-]+\.wasm$/.test(ref.path))
      throw Error("Unexpected catalogue guest");
    const guest = provider(ref.path);
    copy(guest, join(reg, ref.path));
    ref.sha256 = digest(guest);
  };
  const router = json(join(catalogue, "router.json"));
  install(router);
  save(join(reg, "router.json"), router);
  for (const name of readdirSync(catalogue).filter((n) =>
    n.endsWith(".extension.json"),
  )) {
    const path = join(reg, name),
      extension = json(join(catalogue, name));
    const matching = Object.values(definition.capabilities).filter(
      (c) => c.kind === extension.id,
    );
    if (matching.length) {
      install(extension.runtime);
      install(extension.lowering);
      extension.permissions = [
        ...new Set(matching.flatMap((c) => c.permissions)),
      ].sort();
      save(path, extension);
    }
  }
  if (descriptor.schema_version === 2 && config.root === id) {
    if (definition.deployment || config.deployment?.schema_version !== 2)
      throw Error("Expected one versioned deployment declaration");
    definition.deployment = { ...config.deployment, launch: spec };
  }
  save(input, definition);
  run(compiler, "build", input, reg, build);
  apps[id] = {
    definition,
    input,
    reg,
    component: join(build, "application.wasm"),
  };
}
function compose(definition, prefix = "") {
  const input = join(source, prefix + "infra.json"),
    wat = join(source, prefix + "definition.wat"),
    data = join(source, prefix + "data.wasm"),
    component = join(source, prefix + "infra.wasm");
  save(input, definition);
  run(compiler, "embed-definition", input, wat);
  run(
    join(tools, "wasm-tools-1.264.0-aarch64-macos/wasm-tools"),
    "parse",
    wat,
    "-o",
    data,
  );
  run(
    join(tools, "wac/bin/wac"),
    "compose",
    join(lib, "local.wac"),
    "--dep",
    "fastgentic:data=" + data,
    "--dep",
    "fastgentic:local=" + provider("local.wasm"),
    "--dep",
    "fastgentic:sqlite=" + provider("sqlite.wasm"),
    "-o",
    component,
  );
  return component;
}
const service = (id, config) =>
  save(join(out, "services", id + ".json"), config);
let recipe = {
  schema_version: 1,
  validity_seconds: 14400,
  keys: [{ id: "publisher", outputs: [] }],
  files: [],
  directories: [],
  secrets: [],
  signatures: [],
};
function template(path, data, format = "json") {
  const src = "templates/" + path,
    file = join(out, src);
  mkdir(dirname(file));
  if (format === "bytes") copy(data, file);
  else if (format === "text") writeFileSync(file, data);
  else save(file, data);
  recipe.files.push({ source: src, path, format });
}
const expiry = "{{expires_unix_ms}}";
function release(path, key, key_id, fields, component) {
  const manifest = {
    schema: 1,
    abi: "fastgentic:runtime/application@0.1.0",
    ...fields,
    valid_until_unix_ms: expiry,
    sha256: digest(component),
  };
  template(path, { key_id, manifest });
  recipe.signatures.push({ path, key });
}
if (config.fixture === "portfolio") {
  const privateRoot = join(source, "synthetic");
  const args = [
    privateRoot,
    apps.portfolio.component,
    apps.signing.component,
    provider("sqlite.wasm"),
    provider("attestation.wasm"),
    provider("pmd"),
    web,
    cli,
    "51000",
    apps.delivery.component,
    "unused",
    "127.0.0.1:51002",
    apps.clearance.component,
  ];
  if (apps.workers)
    args.push("--firm-review", apps.workers.component, provider("model.wasm"));
  else args.push("--portfolio");
  if (config.automation)
    args.push(
      resolve(config.automation),
      resolve(config.access),
      resolve(config.applications.workers),
      provider("workforce.wasm"),
      resolve(config.overlays.portfolio),
    );
  node("sdk/tests/house-session-fixture.cjs", "--public-templates", ...args);
  cpSync(join(privateRoot, "assets"), out, { recursive: true });
  recipe = json(join(out, "recipe.json"));
  copy("scripts/demos/licenses/pmd-MIT.txt", join(out, "notices/pmd-MIT.txt"));
  for (const file of ["factory.json", "browser.json", "recipe.json"])
    unlinkSync(join(out, file));
  cpSync(join(privateRoot, "samples"), join(out, "samples"), {
    recursive: true,
  });
  for (const file of config.samples)
    copy(file, join(out, "samples", basename(file)));
  if (config.simulation) {
    if (!config.automation) throw Error("Missing simulation enrollment");
    recipe.requires_rehearsal = true;
    const simulation = json(config.simulation);
    simulation.files = {};
    for (const step of simulation.steps) {
      const file = step.upload?.file ?? step.file;
      if (!file) continue;
      if (!/^[A-Za-z0-9_-]+\.(pmd|docx)$/.test(file))
        throw Error("Invalid public sample");
      const path = join(out, "samples", file);
      if (digest(path) !== (step.upload?.digest ?? step.subject.reviewed))
        throw Error("Changed simulation sample");
      simulation.files[file] = readFileSync(path).toString("base64");
    }
    const settings = join(source, "workspace.json");
    // Only the authenticated installation receives the executable instructions.
    const profile = join(out, "templates/project/profile.json");
    const workspace = json(settings);
    save(profile, {
      ...json(profile),
      rehearsal: { ...simulation, detail: workspace.detail },
    });
    const display = ({ actor, title, stage, updates, decision }) => ({
      actor,
      title,
      stage,
      updates,
      decision: decision && {
        ...decision,
        choices: decision.choices.map(({ label }) => ({ label })),
      },
    });
    const { interactive, steps, files, ...presentation } = simulation;
    const { prompts, order, ...ui } = interactive;
    const directory = new Map(
      [...steps, ...prompts].map((step) => [step.id, step]),
    );
    save(settings, {
      ...workspace,
      simulation: {
        ...presentation,
        steps: steps.map(display),
        interactive: {
          ...ui,
          steps: order.map((id) => display(directory.get(id))),
        },
      },
    });
    node("sdk/embed/build-workspace.mjs", settings, web);
    for (const file of ["app.js", "index.html"])
      copyFileSync(join(web, file), join(out, "templates/web", file));
  }
  const { deployment, releases, protocol } = json(config.receiver);
  const components = {
    a2a: compose(protocol),
    state: provider("sqlite.wasm"),
    receive: provider("attestation.wasm"),
  };
  recipe.keys.push(
    {
      id: "recipient",
      outputs: [{ path: "receiver/identity/seed", format: "pkcs8-der" }],
    },
    { id: "coordinator", outputs: [] },
  );
  recipe.directories.push(
    "receiver/state",
    "receiver/inbox",
    "receiver/listener",
  );
  template(
    "receiver/identity/assignments.json",
    json(join(out, "templates/project/public-signers.json")),
  );
  template("receiver/deployment.json", deployment);
  for (const [route, fields] of Object.entries(releases)) {
    const component = components[route];
    template("receiver/" + route + ".wasm", component, "bytes");
    release(
      "receiver/" + route + ".json",
      "coordinator",
      "receiver",
      fields,
      component,
    );
  }
  service("receiver", {
    kind: "protocol-receiver",
    profile: "receiver",
    identity: "sender",
    route: "a2a",
    contract: "adapter.a2a@1",
  });
  const ports = new Map([["127.0.0.1:51002", "127.0.0.1:{{port:receiver}}"]]);
  if (apps.workers) {
    for (const [role, binding] of Object.entries(
      json(config.access).bindings,
    )) {
      const name = role.replace("_model", "-advisor"),
        listen = "127.0.0.1:{{port:" + name + "}}";
      ports.set(binding.endpoint, listen);
      const adapter = json(config.adapter);
      adapter.actor = binding.actor;
      adapter.profile.scope = binding.scope;
      adapter.listen = listen;
      adapter.token_file = "{{session}}/project/" + role + "/token";
      adapter.continuation_directory = "{{session}}/continuations/" + name;
      recipe.directories.push("continuations/" + name);
      const settings = "adapters/" + name + ".json";
      template(settings, adapter);
      service(name, { kind: "model-adapter", settings, server: "models" });
    }
    service("models", {
      kind: "ollama",
      models: spec.models.map((m) => m.name),
    });
    modelMetadata(out, launchPath);
    recipe.applications = [];
    for (const id of Object.keys(config.overlays).concat("workers")) {
      const app = apps[id],
        sha = digest(app.component),
        path = "project/wasm/" + sha + ".wasm";
      const index = recipe.files.findIndex((f) => f.path === path);
      if (index < 0) throw Error("Missing application template");
      unlinkSync(join(out, recipe.files[index].source));
      recipe.files.splice(index, 1);
      const definition = "definitions/" + id + ".json";
      save(join(out, definition), app.definition);
      const registry = [];
      for (const file of readdirSync(app.reg).sort()) {
        const jsonFile = file.endsWith(".json"),
          src = "registries/" + id + "/" + file;
        copy(join(app.reg, file), join(out, src));
        registry.push({
          path: file,
          source: src,
          format: jsonFile ? "json" : "bytes",
        });
      }
      recipe.applications.push({
        id: sha,
        definition,
        outputs: [path],
        registry,
      });
      for (const item of recipe.files.filter((f) =>
        f.path.startsWith("project/releases/"),
      )) {
        const file = join(out, item.source),
          record = json(file);
        if (record.manifest.sha256 === sha) {
          record.manifest.sha256 = "{{component:" + sha + "}}";
          save(file, record);
        }
      }
    }
  }
  function bind(file) {
    let s = readFileSync(file, "utf8");
    for (const [from, to] of ports) s = s.replaceAll(from, to);
    writeFileSync(file, s);
  }
  for (const entry of recipe.files.filter((x) => x.format !== "bytes"))
    bind(join(out, entry.source));
  for (const app of recipe.applications ?? []) {
    bind(join(out, app.definition));
    for (const entry of app.registry.filter((x) => x.format === "json"))
      bind(join(out, entry.source));
  }
} else if (config.fixture === "workspace") {
  const { deployment, profile, permissions, infrastructure, providers } = json(
    config.bindings,
  );
  if (descriptor.schema_version === 2) {
    if (Object.hasOwn(profile, "record_migrations"))
      throw Error("Declare migrations only in the root WASM deployment");
    const plans = config.deployment.record_migrations;
    if (
      Boolean(spec.requires?.includes("record-migrations")) !==
      Boolean(plans?.length)
    )
      throw Error("Migration plans and launch requirements disagree");
    if (plans?.length) profile.record_migrations = plans;
  }
  if (providers) {
    const guests = new Set();
    for (const [name, { guest, contract, permissions }] of Object.entries(
      providers,
    )) {
      if (
        !/^[a-z][a-z-]*$/.test(name) ||
        !/^[a-z-]+\.wasm$/.test(guest) ||
        !deployment.routes[name]?.infrastructure
      )
        throw Error("Invalid provider declaration");
      const component = provider(guest);
      if (!guests.has(guest)) template("project/" + guest, component, "bytes");
      guests.add(guest);
      recipe.directories.push("project/" + name);
      release(
        "project/" + name + ".signed.json",
        "publisher",
        "development",
        {
          tenant: deployment.identities[profile.actor].tenant,
          capability: name,
          contract,
          max_grants: permissions.toSorted(),
        },
        component,
      );
    }
  } else {
    const history = compose(infrastructure);
    template("project/history.wasm", history, "bytes");
    release(
      "project/history.release.json",
      "publisher",
      "development",
      {
        tenant: "local",
        capability: "execution-store",
        contract: "local.execution-store@1",
        max_grants: permissions,
      },
      history,
    );
    recipe.directories.push("project/historystate");
    if (profile.record_migrations) {
      const migrationGrants = deployment.identities[profile.actor].scopes;
      const grants = new Set(
        migrationGrants.filter((s) => s.startsWith("sql:plan:")),
      );
      if (!grants.size) throw Error("Missing operator migration plan grant");
      for (const app of Object.values(apps)) {
        for (const cap of Object.values(app.definition.capabilities)) {
          if (cap.kind !== "fastgentic.sor@1") continue;
          for (const grant of cap.permissions) {
            if (grant.startsWith("sql:plan:")) grants.add(grant);
          }
        }
      }
      if (config.participants.includes(profile.actor))
        throw Error(
          "Record migration requires a separate operator with pinned plans",
        );
      recipe.directories.push("project/records");
      release(
        "project/records.release.json",
        "publisher",
        "development",
        {
          tenant: deployment.identities[profile.actor].tenant,
          capability: "sql",
          contract: "local.sql@1",
          max_grants: ["fs:sql", ...grants].sort(),
        },
        history,
      );
    }
  }
  const peer = config.mcpPeer;
  const address = "127.0.0.1:{{port:peer}}";
  const connect = "tcp:connect:" + address;
  if (peer) {
    const app = apps[peer.application];
    const protocol = json(peer.tools);
    const tools = protocol.bindings.mcp.tools;
    if (
      !app ||
      app === apps[config.root] ||
      !tools.length ||
      !/^[a-z][a-z_]*$/.test(peer.route) ||
      Object.hasOwn(deployment.routes, peer.route)
    )
      throw Error("Invalid peer binding");
    recipe.requires_supervised_mcp = true;
    const adapter = compose(protocol, "peer-");
    recipe.keys.push({ id: "peer", outputs: [] });
    recipe.secrets.push("connection");
    recipe.directories.push("peer/state", "peer/listener", "project/peer");
    const client = [
      "fs:mcp-client",
      connect,
      ...tools.map((t) => "mcp:tool:" + t.name),
    ];
    const server = [
      "protocol:supervise",
      "http:token-sha256:{{sha256:connection}}",
      "tcp:listen:" + address,
      ...tools.map((t) => "invoke:" + t.name),
    ];
    const routes = {};
    for (const { name, contract } of tools) {
      if (
        !/^[a-z][a-z0-9_]*$/.test(name) ||
        Object.hasOwn(routes, name) ||
        ["mcp", "state"].includes(name) ||
        !Object.hasOwn(app.definition.exports, name) ||
        contract !== app.definition.application_id + "." + name + "@1" ||
        app.definition.capabilities[name].permissions.length
      )
        throw Error("Expected a unique unprivileged exported peer tool");
      routes[name] = {
        component: "{{session}}/peer/tools.wasm",
        release: "{{session}}/peer/" + name + ".json",
      };
      release(
        "peer/" + name + ".json",
        "peer",
        "peer",
        { tenant: "local", capability: name, contract, max_grants: [] },
        app.component,
      );
    }
    template("peer/tools.wasm", app.component, "bytes");
    template("peer/adapter.wasm", adapter, "bytes");
    template("peer/store.wasm", provider("sqlite.wasm"), "bytes");
    const stateGrants = ["execution-store.manage", "fs:state"];
    release(
      "peer/state.json",
      "peer",
      "peer",
      {
        tenant: "local",
        capability: "execution-store",
        contract: "local.execution-store@1",
        max_grants: stateGrants,
      },
      provider("sqlite.wasm"),
    );
    release(
      "peer/mcp.json",
      "peer",
      "peer",
      {
        tenant: "local",
        capability: "mcp",
        contract: "adapter.mcp@1",
        max_grants: server,
      },
      adapter,
    );
    template("peer/deployment.json", {
      identities: {
        store: {
          tenant: "local",
          actor: "store",
          scopes: [...stateGrants, "invoke:state"],
        },
        transport: {
          tenant: "local",
          actor: "transport",
          scopes: [...server, "invoke:mcp"],
        },
      },
      routes: {
        ...routes,
        mcp: {
          component: "{{session}}/peer/adapter.wasm",
          release: "{{session}}/peer/mcp.json",
          infrastructure: true,
          files: [],
        },
        state: {
          component: "{{session}}/peer/store.wasm",
          release: "{{session}}/peer/state.json",
          infrastructure: true,
          files: [
            {
              scope: "fs:state",
              guest_path: "/data",
              path: "{{session}}/peer/state",
              read_only: false,
            },
          ],
        },
      },
      trust_roots: {
        peer: {
          public_key: "{{key:peer:public-hex}}",
          valid_until_unix_ms: expiry,
          revoked: false,
        },
      },
      execution_store: {
        identity: "store",
        route: "state",
        contract: "local.execution-store@1",
        policy_ref: "local",
      },
      execution_limits: {
        deadline_ms: 120000,
        fuel: 2000000000,
        dispatch_depth: 8,
      },
    });
    service("peer", {
      kind: "protocol-receiver",
      profile: "peer",
      identity: "transport",
      route: "mcp",
      contract: "adapter.mcp@1",
    });
    template("project/peer/connection.json", {
      address,
      bearer: "{{secret:connection}}",
    });
    template("project/client.wasm", adapter, "bytes");
    release(
      "project/client.json",
      "publisher",
      "development",
      {
        tenant: "local",
        capability: "mcp-client",
        contract: "local.mcp-client@1",
        max_grants: client,
      },
      adapter,
    );
    deployment.routes[peer.route] = {
      component: "{{session}}/project/client.wasm",
      release: "{{session}}/project/client.json",
      infrastructure: true,
      files: [
        {
          scope: "fs:mcp-client",
          guest_path: "/peer",
          path: "{{session}}/project/peer",
          read_only: true,
        },
      ],
    };
  }
  for (const [id, app] of Object.entries(apps)) {
    if (peer?.application === id) continue;
    template("project/" + id + ".wasm", app.component, "bytes");
    for (const [name, cap] of Object.entries(app.definition.capabilities)) {
      const grants = [...cap.permissions];
      if (peer && grants.includes("invoke:" + peer.route)) {
        grants.push(connect);
        for (const actor of config.participants) {
          const { scopes } = deployment.identities[actor];
          if (scopes.includes("invoke:" + name))
            deployment.identities[actor].scopes = [
              ...new Set([
                ...scopes,
                ...grants.filter(
                  (g) =>
                    g === connect ||
                    g === "fs:mcp-client" ||
                    g === "invoke:" + peer.route ||
                    g.startsWith("mcp:tool:"),
                ),
              ]),
            ].sort();
        }
      }
      release(
        "project/" + name + ".signed.json",
        "publisher",
        "development",
        {
          tenant: "local",
          capability: name,
          contract: app.definition.application_id + "." + name + "@1",
          max_grants: grants.toSorted(),
        },
        app.component,
      );
    }
  }
  const principals = {};
  for (const name of config.participants) {
    if (!deployment.identities[name] || name === profile.actor)
      throw Error("Invalid workspace participant");
    recipe.secrets.push(name);
    principals[name] = "{{bearer-sha256:" + name + "}}";
    template("invitations/" + name, "{{secret:" + name + "}}", "text");
  }
  template("project/principal-digests.json", principals);
  template("project/profile.json", profile);
  template("project/deployment.json", deployment);
  for (const file of ["index.html", "app.js"])
    template("web/" + file, join(web, file), "bytes");
} else throw Error("Unknown synthetic workspace fixture");
save(join(out, "factory.json"), recipe);
service("factory", { kind: "workspace-factory", recipe: "factory.json" });
service("website", {
  kind: "workspace-http",
  profile: "project",
  web: "web",
  libexec: "libexec/fastgentic",
  principals: "project/principal-digests.json",
  credentials: "invitations",
});
cpSync(resolve(lib, "../../notices"), join(out, "notices"), {
  recursive: true,
});
npmNotices(out);
if (descriptor.schema_version === 2)
  copy(apps[config.root].component, join(out, "application.wasm"));
copy("LICENSE", join(out, "LICENSE"));
