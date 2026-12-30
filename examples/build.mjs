import { readinessBinding } from "./federation/readiness.mjs";
import {
  catalogueTool,
  datePresentation,
} from "./federation/client-catalogue.mjs";
import { sellerDateTools } from "./federation/seller-dates.mjs";
import { giftCatalogue } from "./federation/gift-assistant.mjs";
import { clientRoles, circulationBinding } from "./federation/client-terms.mjs";
import { sellerTaskAddress, taskGrants } from "./federation/seller-task.mjs";
// Reproduce source examples with the qualified native compiler, P3 sysroot and WAC.
import { homedir } from "node:os";
import { execFileSync } from "node:child_process";
import {
  cpSync,
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  rmSync,
} from "node:fs";
import { join, resolve, dirname } from "node:path";
import { root, assets, release, read, write, sha } from "./travel/runtime.mjs";
const variant = process.argv[2];
const allowed = [
  "webchat-providers",
  "demo-runtime",
  "explorer",
  "embedded",
  "advisory",
  "federation",
  "parallel",
  "audited-workforce",
  "travel",
  "network",
  "invoice-ai",
  "mcp-server",
  "conveyancing",
  "toy",
  "infrastructure",
];
if (!allowed.includes(variant))
  throw new Error("Usage: node examples/build.mjs " + allowed.join("|"));
const lib = release(),
  compiler = join(lib, "fastgentic-compiler");
const dev = resolve(
  process.env.P3_DEV_ROOT ?? join(homedir(), ".cache", "fastgentic", "p3-dev"),
);
const sdk = resolve(
  process.env.WASI_SDK_PATH ?? join(dev, process.platform === "linux" ? "wasi-sdk-34.0-x86_64-linux" : "wasi-sdk-34.0-arm64-macos"),
);
const tool = join(lib, "tools/wasm-tools-1.264.0-aarch64-macos/wasm-tools"),
  wac = join(lib, "tools/wac/bin/wac");
const clang = join(sdk, "bin/wasm32-wasip3-clang"),
  cargoDir = resolve(process.env.CARGO_TARGET_DIR ?? join(root, "target"));
if (!existsSync(clang))
  throw new Error(
    "Set WASI_SDK_PATH to an extracted WASI SDK 34+ with wasm32-wasip3-clang",
  );
const env = {
  ...process.env,
  P3_DEV_ROOT: join(lib, "tools"),
  CARGO_TARGET_DIR: cargoDir,
  WASI_SDK_PATH: sdk,
  CARGO_TARGET_WASM32_WASIP3_LINKER: clang,
  CC_wasm32_wasip3: clang,
  AR_wasm32_wasip3: join(sdk, "bin/llvm-ar"),
  RUSTFLAGS: "-Clink-self-contained=n",
};
if (existsSync(join(dev, "rustup/toolchains")))
  env.RUSTUP_HOME = join(dev, "rustup");
const run = (program, ...args) =>
  execFileSync(program, args, {
    cwd: root,
    env,
    timeout: 600000,
    stdio: "inherit",
  });
const cargo = (...args) =>
  run(
    "cargo",
    "+nightly-2026-12-05",
    "build",
    "--locked",
    "--target",
    "wasm32-wasip3",
    ...args,
  );
const guest = join(cargoDir, "wasm32-wasip3/debug");
const example = (...parts) => join(root, "examples", ...parts);
const world = "fastgentic:runtime/application@0.1.0";
function registry(dir, base = join(lib, "registry")) {
  mkdirSync(dir, { recursive: true });
  cpSync(base, dir, { recursive: true, dereference: true });
  return dir;
}
function extension(reg, manifest, name, source = name) {
  // The catalogue names declarations by kind, even when the binary has a
  // -runtime suffix. Replace the local declaration only for the same kind.
  const declaration = join(reg, name.replace(/-runtime$/, "") + ".extension.json");
  if (existsSync(declaration) && read(declaration).id !== manifest.id)
    throw new Error("Extension kind mismatch for " + name);
  const file = join(reg, name + ".wasm");
  run(tool, "strip", join(guest, source + ".wasm"), "-o", file);
  write(declaration, {
    ...manifest,
    runtime: { world, path: name + ".wasm", sha256: sha(readFileSync(file)) },
  });
}
function product(src, reg, out) {
  mkdirSync(dirname(out), { recursive: true });
  run(compiler, "build", src, reg, out);
}
const infraDir = example("infrastructure");
function compose(source, out, extra = {}) {
  mkdirSync(dirname(out), { recursive: true });
  const def = out + ".wat",
    data = out + ".data.wasm";
  run(compiler, "embed-definition", source, def);
  run(tool, "parse", def, "-o", data);
  const parts = {
    data,
    local: join(guest, "local-infrastructure.wasm"),
    sqlite: join(guest, "sqlite-provider.wasm"),
  };
  run(
    wac,
    "compose",
    join(infraDir, "local.wac"),
    ...Object.entries(parts).flatMap(([n, p]) => [
      "--dep",
      "fastgentic:" + n + "=" + p,
    ]),
    "-o",
    out + ".unstripped",
  );
  run(tool, "strip", out + ".unstripped", "-o", out);
  rmSync(out + ".unstripped");
  run(tool, "validate", "--features", "all", out);
  return {
    composed: sha(readFileSync(out)),
    ...Object.fromEntries(
      Object.entries(parts).map(([k, v]) => [k, sha(readFileSync(v))]),
    ),
    ...extra,
  };
}
const path7 = join(assets, "pr-07"),
  reg7 = join(path7, "registry");
const buildInfra = (local, sqlite) =>
  cargo(
    "-p",
    "fastgentic-local-infrastructure",
    "-p",
    "fastgentic-sqlite-provider",
    ...(local.length || sqlite.length
      ? [
          "--features",
          [
            ...local.map((f) => "fastgentic-local-infrastructure/" + f),
            ...sqlite.map((f) => "fastgentic-sqlite-provider/" + f),
          ].join(","),
        ]
      : []),
  );
function recordReader(dir) {
  cargo("--release", "-p", "fastgentic-records", "--bin", "sor-runtime", "--features", "receipt-reads");
  const sor = join(dir, "sor-runtime.wasm");
  run(tool, "strip", join(cargoDir, "wasm32-wasip3/release/sor-runtime.wasm"), "-o", sor);
  run(tool, "validate", "--features", "all", sor);
  return sha(readFileSync(sor));
}
function registerRecordReader(reg, capability) {
  const runtime = recordReader(reg);
  cargo("--release", "-p", "fastgentic-records", "--bin", "validate-records");
  const validator = join(reg, "validate-keyed-records.wasm");
  run(tool, "strip", join(cargoDir, "wasm32-wasip3/release/validate-records.wasm"), "-o", validator);
  run(tool, "validate", "--features", "all", validator);
  const file = join(reg, "sor.extension.json");
  const manifest = read(file);
  manifest.permissions = capability.permissions;
  manifest.runtime.sha256 = runtime;
  manifest.lowering.path = "validate-keyed-records.wasm";
  manifest.lowering.sha256 = sha(readFileSync(validator));
  write(file, manifest);
}
function invoiceRegistry() {
  registry(reg7);
  cargo(
    "-p",
    "fastgentic-ai-capabilities",
    "--bin",
    "worker-runtime",
    "--bin",
    "knowledge-runtime",
  );
  for (const name of ["worker", "knowledge"]) {
    const spec = read(example("invoice/extensions", name + ".json"));
    extension(reg7, spec, name + "-runtime");
  }
}
if (variant === "webchat-providers") {
  // Build the private session providers from locked sources. Use the same P3
  // toolchain and stripping/validation rules as the other prepared packages.
  const dir = join(assets, "webchat-providers");
  mkdirSync(dir, { recursive: true });
  // Keep the compiler's existing validation fuel budget. Use optimized
  // catalogue guests for the larger signing and review flows.
  cargo("--release", "-p", "fastgentic-records", "-p", "fastgentic-router", "-p", "fastgentic-ai-capabilities");
  cargo("--release", "-p", "fastgentic-model-adapter-provider");
  cargo("--release", "--manifest-path", "components/providers/attestation/Cargo.toml");
  cargo("--release", "-p", "fastgentic-local-infrastructure", "-p",
    "fastgentic-sqlite-provider", "--features",
    "fastgentic-local-infrastructure/protocol-adapters,fastgentic-sqlite-provider/execution-history");
  for (const [name, file] of [
    ...["capability-router", "validate-records", "flow-runtime", "sor-runtime", "worker-runtime"].map(name => [name, name]),
    ["local", "local-infrastructure"],
    ["sqlite", "sqlite-provider"],
    ["attestation", "fastgentic-attestation-provider"],
    ["model", "fastgentic-model-adapter-provider"],
  ]) {
    const output = join(dir, name + ".wasm");
    run(tool, "strip", join(cargoDir, "wasm32-wasip3/release", file + ".wasm"), "-o", output);
    run(tool, "validate", "--features", "all", output);
  }
  if (!process.env.FASTGENTIC_ONLY_DEMO ||
      read("scripts/demos/catalog.json").demos.some(entry =>
        entry.id === process.env.FASTGENTIC_ONLY_DEMO && entry.providers?.includes("workforce"))) {
    cargo("--release", "-p", "fastgentic-sqlite-provider", "--features", "audited-workforce,execution-history");
    const file = join(dir, "workforce.wasm");
    run(tool, "strip", join(cargoDir, "wasm32-wasip3/release/sqlite-provider.wasm"), "-o", file);
    run(tool, "validate", "--features", "all", file);
  }
} else if (variant === "demo-runtime") {
  const dir=join(assets,"demo-providers");mkdirSync(dir,{recursive:true});
  buildInfra(["invoice-ai","protocol-adapters","workforce"],["audited-workforce","execution-history"]);
  // The session factory composes these inputs again with a private definition.
  // Package stripped components just as we do for precomposed infrastructure.
  const parts = {};
  for (const [name, file] of [
    ["local.wasm", "local-infrastructure.wasm"],
    ["sqlite.wasm", "sqlite-provider.wasm"],
  ]) {
    const output = join(dir, name);
    run(tool, "strip", join(guest, file), "-o", output);
    run(tool, "validate", "--features", "all", output);
    parts[name] = sha(readFileSync(output));
  }
  write(join(dir, "parts.json"), parts);
} else if (variant === "embedded") {
  const { provisionRecordFixture } = await import("./record-fixture.mjs");
  const dir = join(assets, "embedded-records");
  // A previous build may contain state. Never merge it into a new SDK seed.
  mkdirSync(dir, { mode: 0o700 });
  const reg = registry(join(dir, "registry"));
  const topology = read(example("network/topology.json"));
  const dispatch = example("embedded-react/release/dispatch.json");
  const lookup = read(dispatch).capabilities.lookup;
  registerRecordReader(reg, topology);
  const flowFile = join(reg, "flow.extension.json");
  write(flowFile, { ...read(flowFile), permissions: lookup.permissions });
  const source = join(dir, "network.json");
  write(source, {
    application_id: "network",
    schema_version: "1.0",
    version: "1.2.0",
    capabilities: { topology },
    exports: { topology: { protocols: ["ag-ui"] } },
  });
  product(source, reg, join(dir, "application"));
  product(dispatch, reg, join(dir, "dispatch"));
  buildInfra(
    ["invoice-ai", "protocol-adapters", "workforce"],
    ["audited-workforce", "execution-history"],
  );
  const profile = read(example("network/profile.json"));
  profile.bindings.a2a.task_grants = topology.permissions;
  const infra = join(dir, "infrastructure.wasm");
  write(join(dir, "profile.json"), profile);
  compose(join(dir, "profile.json"), infra);
  const project = join(dir, "provision");
  try {
    run("fastgentic", "init", project);
    const { identities } = read(example("embedded-react/release/profile.json"))
      .profiles.workspace;
    await provisionRecordFixture({
      project,
      data: join(dir, "sql"),
      infrastructure: infra,
      owner: identities.noc,
      additionalOwners: [identities.api],
      capability: topology,
      plan: read(example("record-templates.json")).devices.example.local_plan,
    });
  } finally {
    rmSync(project, { recursive: true, force: true });
  }
} else if (variant === "explorer") {
  const dir = join(assets, "pr-20/observer");
  mkdirSync(dir, { recursive: true });
  buildInfra([], ["execution-history"]);
  recordReader(dir);
  write(
    join(dir, "lock.json"),
    compose(join(infraDir, "local.json"), join(dir, "infrastructure.wasm")),
  );
} else if (variant === "federation") {
  const dir = join(assets, "pr-19"),
    reg = registry(join(dir, "registry"));
  const source = example("federation/application.json"),
    app = read(source);
  const { compileCatalogue } =
    await import("./federation/catalogue-bundle.mjs");
  const bundle = await compileCatalogue(dir);
  env.FASTGENTIC_CATALOGUE_SCRIPT = bundle.file;
  cargo("-p", "fastgentic-records", "--bin", "mcp-tool-runtime");
  const configs = Object.values(app.capabilities);
  const identifier = { type: "string", pattern: "^[A-Za-z0-9_]{1,80}$" };
  const fields = {
    type: "object",
    maxProperties: 64,
    additionalProperties: { enum: ["text", "integer", "boolean", "integers"] },
  };
  extension(
    reg,
    {
      id: "fastgentic.mcp-tool@1",
      definition_schema: {
        type: "object",
        properties: {
          kind: { const: "fastgentic.mcp-tool@1" },
          config: {
            type: "object",
            additionalProperties: false,
            properties: {
              target: identifier,
              tool: identifier,
              inputs: fields,
              outputs: fields,
              correlate: { type: "array", maxItems: 16, items: identifier },
            },
            required: ["target", "tool", "inputs", "outputs", "correlate"],
          },
        },
        required: ["kind", "config"],
      },
      input_schema: { type: "object" },
      output_schema: { type: "object" },
      permissions: [...new Set(configs.flatMap((c) => c.permissions))].sort(),
      effects: "calls",
      execution: "checkpointed",
      requires: [],
      bindings: {},
      lowering: null,
      conformance: ["property-services"],
    },
    "mcp-tool",
    "mcp-tool-runtime",
  );
  product(source, reg, join(dir, "propertyservices"));
  buildInfra(["protocol-adapters"], ["execution-history"]);
  write(
    join(dir, "infrastructure.lock.json"),
    compose(
      example("federation/profile.json"),
      join(dir, "infrastructure.wasm"),
    ),
  );
  for (const name of ["seller", "estate"]) {
    const directory = join(dir, name + "-infrastructure");
    mkdirSync(directory, { recursive: true });
    const definition = join(directory, "definition.json");
    const profile = read(example("federation/" + name + "-profile.json"));
    if (name === "seller") {
      profile.bindings.mcp.tools.push(
        ...sellerDateTools.map((tool) =>
          tool.name === "current_date_instruction"
            ? { ...tool, catalogue_view: datePresentation(bundle.integrity) }
            : tool,
        ),
      );
      profile.bindings.a2a.listeners["127.0.0.1:49556"] = readinessBinding(
        "seller",
        "sellerfirm",
      );
      profile.bindings.a2a.listeners[clientRoles.seller.address] =
        circulationBinding("seller");
      profile.bindings.a2a.listeners[sellerTaskAddress] = {
        target: "track_enquiry",
        contract: "sellerfirm.track_enquiry@1",
        task_grants: taskGrants,
        structured: {
          schema: "fastgentic.enquiry@1",
          peer: "buyer-firm",
          resource_field: "case_id",
          resource: "FG-CONV-001",
        },
        discovery: {
          name: "Seller enquiry tasks",
          description:
            "Track an approved enquiry until the seller authorises a response.",
          version: "1",
        },
        task_lookup: {
          parent_route: "enquiry_task",
          input_subscriptions: ["authorised_response"],
        },
      };
    }
    write(definition, profile);
    write(
      join(directory, "lock.json"),
      compose(definition, join(directory, "infrastructure.wasm")),
    );
  }
  const buyerDir = join(dir, "buyer-infrastructure");
  mkdirSync(buyerDir, { recursive: true });
  const buyerDefinition = join(buyerDir, "definition.json");
  const buyerProfile = read(example("infrastructure/local-ai.json"));
  buyerProfile.providers.workforce = "audited-sqlite@1";
  buyerProfile.adapters = [
    ...new Set([...buyerProfile.adapters, "a2a@1", "mcp@1"]),
  ];
  buyerProfile.bindings = {
    ...buyerProfile.bindings,
    a2a: {
      target: "receive_evidence",
      contract: "buyerlegal.receive_evidence@1",
      message_id_field: "response_id",
      structured: {
        schema: "fastgentic.authorised-evidence@1",
        peer: "willow-seller-firm",
        resource_field: "case_id",
        resource: "FG-CONV-001",
      },
      discovery: {
        name: "Buyer evidence inbox",
        description: "Receive a response for a previously approved enquiry.",
        version: "1",
      },
    },
  };
  buyerProfile.bindings.a2a = {
    listeners: {
      "127.0.0.1:49542": buyerProfile.bindings.a2a,
      [clientRoles.buyer.address]: circulationBinding("buyer"),
      "127.0.0.1:49555": readinessBinding("buyer", "buyerfunding"),
    },
  };
  buyerProfile.bindings.mcp = giftCatalogue();
  buyerProfile.bindings.mcp.tools.push(
    catalogueTool("compare_estate_offer", bundle.integrity),
  );
  const { giftStatusView } = await import("./federation/gift-status-view.mjs");
  buyerProfile.bindings.mcp.tools.find(
    (t) => t.name === "gift_request",
  ).status_view = giftStatusView();
  write(buyerDefinition, buyerProfile);
  buildInfra(
    ["workforce", "invoice-ai", "protocol-adapters"],
    ["audited-workforce", "execution-history"],
  );
  write(
    join(buyerDir, "lock.json"),
    compose(buyerDefinition, join(buyerDir, "infrastructure.wasm")),
  );
} else if (variant === "advisory") {
  const dir = join(assets, "pr-17/advisory");
  cargo("-p", "fastgentic-ai-capabilities", "--bin", "advisory-runtime");
  const reg = registry(join(dir, "registry"));
  extension(
    reg,
    read(example("house-buying/knowledge/advisory.json")),
    "advisory",
    "advisory-runtime",
  );
  buildInfra(["invoice-ai"], []);
  write(
    join(dir, "lock.json"),
    compose(
      example("house-buying/knowledge/profile.json"),
      join(dir, "infrastructure.wasm"),
    ),
  );
} else if (variant === "parallel") {
  cargo("-p", "fastgentic-human", "--bin", "parallel-runtime");
  const reg = registry(join(assets, "pr-17/parallel-registry"));
  extension(
    reg,
    read(example("parallel/extension.json")),
    "parallel",
    "parallel-runtime",
  );
} else if (variant === "audited-workforce") {
  const dir = join(assets, "pr-09/audited-profile");
  mkdirSync(dir, { recursive: true });
  const definition = read(example("infrastructure/local-ai.json"));
  definition.providers.workforce = "audited-sqlite@1";
  const config = join(dir, "definition.json");
  write(config, definition);
  buildInfra(["workforce", "invoice-ai"], ["audited-workforce"]);
  write(
    join(dir, "lock.json"),
    compose(config, join(dir, "infrastructure.wasm")),
  );
} else if (variant === "toy") {
  cargo("-p", "fastgentic-toy-runtime");
  const reg = join(assets, "pr-03/extension/registry");
  mkdirSync(reg, { recursive: true });
  extension(reg, read(example("toy/extension.json")), "text", "toy-runtime");
} else if (variant === "infrastructure") {
  buildInfra([], []);
  const dir = join(assets, "pr-05");
  write(
    join(dir, "local.lock.json"),
    compose(join(infraDir, "local.json"), join(dir, "local.wasm")),
  );
} else if (
  ["invoice-ai", "mcp-server", "conveyancing", "network"].includes(variant)
) {
  invoiceRegistry();
  if (variant === "invoice-ai") {
    const out = join(path7, "profile");
    buildInfra(["invoice-ai"], []);
    write(
      join(out, "local-ai.lock.json"),
      compose(join(infraDir, "local-ai.json"), join(out, "local-ai.wasm")),
    );
    product(
      example("invoice/application-ai.json"),
      reg7,
      join(path7, "invoice-ai"),
    );
  } else if (variant === "mcp-server") {
    const out = join(assets, "pr-08"),
      app = join(out, "application"),
      dir = join(out, "profile");
    mkdirSync(dir, { recursive: true });
    product(example("invoice/application-mcp.json"), reg7, app);
    const definition = read(join(infraDir, "local-mcp.json")),
      binding = definition.bindings.mcp;
    const built = read(join(app, "definition.json"));
    binding.application_sha256 = sha(
      readFileSync(join(app, "application.wasm")),
    );
    binding.tools = binding.tools.map((name) => {
      const cap = built.capabilities[name],
        form = built.ui[name];
      if (
        built.application_id !== binding.application ||
        !built.exports[name].protocols.includes("mcp") ||
        cap.permissions.length ||
        form.catalogue !== "fastgentic.form@1" ||
        form.field.type !== "checkbox" ||
        form.action.type !== "submit"
      )
        throw new Error("Unsupported MCP tool binding");
      return {
        name,
        contract: built.application_id + "." + name + "@1",
        form,
        schema: cap.input_schema,
        output: cap.output_schema,
      };
    });
    write(join(dir, "definition.json"), definition);
    buildInfra(["invoice-ai", "protocol-adapters"], []);
    write(
      join(dir, "local-mcp.lock.json"),
      compose(join(dir, "definition.json"), join(dir, "local-mcp.wasm")),
    );
  } else if (variant === "conveyancing") {
    const out = join(assets, "pr-09"),
      reg = registry(join(out, "human-registry"), reg7),
      dir = join(out, "human-profile");
    mkdirSync(dir, { recursive: true });
    cargo("-p", "fastgentic-human");
    extension(
      reg,
      read(example("house-buying/human.json")),
      "human",
      "fastgentic-human",
    );
    product(
      example("house-buying/application.json"),
      reg,
      join(out, "application"),
    );
    const def = read(join(infraDir, "local-ai.json"));
    def.providers.workforce = "sqlite@1";
    write(join(dir, "definition.json"), def);
    buildInfra(["workforce", "invoice-ai"], ["workforce"]);
    write(
      join(dir, "lock.json"),
      compose(join(dir, "definition.json"), join(dir, "infrastructure.wasm"), {
        application: sha(
          readFileSync(join(out, "application/application.wasm")),
        ),
      }),
    );
  } else {
    const out = join(assets, "network-records"),
      reg = registry(join(out, "registry"), reg7);
    // Preserve the original PR-12 inputs used by pinned protocol fixtures.
    const app = read(example("network/application.json"));
    const caps = app.capabilities;
    app.version = "1.2.0";
    caps.topology = read(example("network/topology.json"));
    caps.incident.permissions = [...new Set([
      ...caps.incident.permissions.filter(scope => !scope.startsWith("sql:")),
      ...caps.topology.permissions,
    ])].sort();
    registerRecordReader(reg, caps.topology);
    const knowledgeFile = join(reg, "knowledge.extension.json");
    write(knowledgeFile, { ...read(knowledgeFile), permissions: caps.playbooks.permissions });
    cargo("-p", "fastgentic-ai-capabilities", "--bin", "network-incident");
    const id = "network.incident@1";
    extension(
      reg,
      {
        id,
        definition_schema: {
          type: "object",
          properties: {
            kind: { const: id },
            config: {
              const: caps.incident.config,
            },
            permissions: { type: "array" },
          },
          required: ["kind", "config"],
        },
        input_schema: {
          type: "object",
          properties: { node: { type: "string", minLength: 1, maxLength: 48 } },
          required: ["node"],
          additionalProperties: false,
        },
        output_schema: { type: "object" },
        effects: "calls",
        execution: "checkpointed",
        permissions: caps.incident.permissions,
        requires: [],
        bindings: {},
        lowering: null,
        conformance: ["network-incident"],
      },
      "network-incident",
    );
    const source = join(out, "application.json");
    write(source, app);
    product(source, reg, join(out, "application"));
    buildInfra(["invoice-ai", "protocol-adapters"], ["workforce", "execution-history"]);
    const profile = read(example("network/profile.json"));
    profile.bindings.a2a.task_grants = caps.topology.permissions;
    write(join(out, "profile.json"), profile);
    compose(join(out, "profile.json"), join(out, "infrastructure.wasm"));
  }
} else {
  const out = join(assets, "pr-15"),
    reg = registry(join(out, "registry"));
  const caps = ["approval/journey.json", "centre/application.json"]
    .flatMap((source) => Object.values(read(example("travel", source)).capabilities));
  cargo("-p", "fastgentic-records");
  cargo("--release", "-p", "fastgentic-records", "--bin", "validate-records");
  for (const name of ["flow", "sor"]) {
    const file = join(reg, name + ".extension.json"),
      spec = read(file);
    for (const k of ["runtime", "lowering"]) {
      const n = spec[k].path;
      run(
        tool,
        "strip",
        join(
          n === "validate-records.wasm"
            ? join(cargoDir, "wasm32-wasip3/release")
            : guest,
          n,
        ),
        "-o",
        join(reg, n),
      );
      spec[k].sha256 = sha(readFileSync(join(reg, n)));
    }
    spec.permissions = [
      ...new Set([
        ...spec.permissions,
        ...caps.filter((c) => c.kind === spec.id).flatMap((c) => c.permissions),
      ]),
    ].sort();
    write(file, spec);
  }
  cargo(
    "-p",
    "fastgentic-ai-capabilities",
    "--bin",
    "travel-supplier",
    "--bin",
    "knowledge-runtime",
  );
  for (const [id, name] of [
    ["fastgentic.knowledge@1", "knowledge-runtime"],
    ["travel.supplier@1", "travel-supplier"],
  ]) {
    const selected = caps.filter((c) => c.kind === id);
    extension(
      reg,
      {
        id,
        definition_schema: {
          type: "object",
          properties: {
            kind: { const: id },
            config: { const: selected[0].config },
          },
          required: ["kind", "config"],
        },
        input_schema: { type: "object" },
        output_schema: { type: "object" },
        permissions: [
          ...new Set(selected.flatMap((c) => c.permissions)),
        ].sort(),
        effects: "calls",
        execution: "checkpointed",
        requires: [],
        bindings: {},
        lowering: null,
        conformance: ["travel"],
      },
      name,
    );
  }
  buildInfra(
    ["protocol-adapters", "invoice-ai"],
    ["audited-workforce", "execution-history"],
  );
  for (const [variant, path] of [
    ["approval", out],
    ["centre", join(assets, "pr-16")],
  ]) {
    product(
      example("travel", variant, variant === "approval" ? "journey.json" : "application.json"),
      reg,
      join(path, "travel"),
    );
    compose(
      example("travel", variant, variant === "approval" ? "journey-profile.json" : "profile.json"),
      join(path, "travel-infrastructure.wasm"),
    );
  }
}
