import { installResponseWorkflow } from "./federation/buyer-response-workflow.mjs";
import { firmInbox, provisionConnection } from "./federation/seller-inbox.mjs";
// Materialize the AI and human-work demos from compiled WASI components.
import { execFileSync } from "node:child_process";
import { mkdirSync, cpSync, readFileSync } from "node:fs";
import { resolve, join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import {
  assets,
  root,
  read,
  write,
  sha,
  native,
  release,
} from "./travel/runtime.mjs";

const [example, dest, mode] = process.argv.slice(2);
const federated = example === "buyerlegal" && mode === "--federated-review";
const legalPortal =
  federated || (example === "buyerlegal" && mode === "--review-workspace");
let responseRoutes = [];
if (mode && !legalPortal) throw Error("Unsupported workspace mode");
if (!["invoice-ai", "conveyancing", "buyerlegal"].includes(example) || !dest)
  throw new Error(
    "Usage: node examples/prepare.mjs invoice-ai|conveyancing|buyerlegal NEW_DIRECTORY",
  );
const ai = example === "invoice-ai",
  project = resolve(dest);
const appDir = join(assets, ai ? "pr-07/invoice-ai" : "pr-09/application");
const infraDir = join(
  assets,
  ai
    ? "pr-07/profile"
    : federated
      ? "pr-19/buyer-infrastructure"
      : legalPortal
        ? "pr-09/audited-profile"
        : "pr-09/human-profile",
);
let app = join(appDir, "application.wasm");
const infra = join(infraDir, ai ? "local-ai.wasm" : "infrastructure.wasm");
let caps = read(join(appDir, "definition.json")).capabilities;
let appHash = sha(readFileSync(app));
const infraHash = sha(readFileSync(infra));
const lock = read(join(infraDir, ai ? "local-ai.lock.json" : "lock.json"));
if (
  lock.composed !== infraHash ||
  (!ai &&
    read(join(assets, "pr-09/human-profile/lock.json")).application !== appHash)
)
  throw new Error(
    "Example WASM and profile lock differ. Rebuild the matching examples.",
  );
execFileSync("fastgentic", ["init", project], { timeout: 30000 });
const work = join(project, ".fastgentic", "fixture");
mkdirSync(work, { mode: 0o700 });
const willow = example === "buyerlegal";
const caseId = willow ? "FG-CONV-001" : "case";
const evidence = willow
  ? join(root, "examples/house-buying/buyerlegal/documents")
  : join(root, "docs/evidence/pr-09/editor");
const firm = willow ? "willow-buyer-firm" : "firm";
if (willow) {
  const authored = read(join(root, "examples/house-buying/application.json"));
  authored.application_id = "buyerlegal";
  authored.version = "0.3.0";
  const original = sha(readFileSync(join(evidence, "original.docx")));
  if (original !== read(join(evidence, "editor.json")).original)
    throw Error("Original DOCX digest mismatch");
  const title = readFileSync(
    join(root, "examples/house-buying/knowledge/documents/title-register.md"),
  );
  const source = read(
    join(root, "examples/house-buying/knowledge/documents/index.json"),
  ).find((doc) => doc.id === "title-register");
  if (!source || sha(title) !== source.sha256)
    throw Error("Title register differs from its approved version");
  for (const cap of Object.values(authored.capabilities)) {
    if (legalPortal && cap.config.operation.startsWith("research")) {
      cap.config.reference.topics = [
        {
          name: "covenant",
          digest: source.sha256,
          passage: title.toString("utf8"),
          reference:
            "Title register version " +
            source.version +
            ", section 3 · " +
            source.sha256,
          finding: "covenant_consent",
          instruction:
            "Check whether the supplied fictional title requires written consent for alterations and whether that evidence is missing. If evidence is missing, flag covenant_consent for human review.",
        },
      ];
    }
    Object.assign(cap.config.reference, { case_id: caseId, original });
    cap.config.firm = firm;
    cap.permissions = cap.permissions
      .map((s) => s.replace(/:case$/, ":" + caseId))
      .sort();
  }
  const registry = join(work, "registry");
  cpSync(join(assets, "pr-09/human-registry"), registry, { recursive: true });
  const manifest = join(registry, "human.extension.json");
  const human = read(manifest);
  human.permissions = human.permissions
    .map((s) => s.replace(/:case$/, ":" + caseId))
    .sort();
  write(manifest, human);
  if (federated)
    responseRoutes = installResponseWorkflow(work, authored, registry);
  write(join(project, "application.json"), authored);
  write(join(project, "fastgentic.json"), {
    ...read(join(project, "fastgentic.json")),
    registry,
  });
  await native(
    "fastgentic",
    ["build", "application.json", "-o", "application.wasm"],
    { cwd: project },
  );
  app = join(project, "application.wasm");
  appHash = sha(readFileSync(app));
  caps = authored.capabilities;
}
const identities = {},
  routes = {};
const tenant = "acme";
function actor(identity, principal, scopes) {
  identities[identity] = {
    actor: principal,
    tenant,
    scopes: [...new Set(scopes)],
  };
}
const mount = (scope, path, guest_path, read_only = false) => ({
  scope,
  path: join(work, path),
  guest_path,
  read_only,
});
const binding = (capability, contract, max_grants, files = []) => ({
  capability,
  contract,
  max_grants,
  files,
});
const modelPort = ai ? 49271 : 49273;
const modelScopes = ["model:assess", "tcp:connect:127.0.0.1:" + modelPort];
const infraBindings = { model: binding("model", "local.model@1", modelScopes) };
const store = ai ? "execution-store" : "state",
  manage = ["execution-store.manage", "fs:" + store];
infraBindings[store] = binding(
  "execution-store",
  "local.execution-store@1",
  manage,
  [mount("fs:" + store, store, "/data")],
);
actor("store", ai ? "alice" : "store", ["invoke:" + store, ...manage]);
mkdirSync(join(work, store));
let input;
if (ai) {
  mkdirSync(join(work, "policy-index"));
  const grants = [
    "fs:policy-index",
    "index:read",
    "index:write",
    "document:finance",
    modelScopes[1],
  ];
  infraBindings["policy-index"] = binding(
    "policy-index",
    "local.policy-index@1",
    grants,
    [mount("fs:policy-index", "policy-index", "/data")],
  );
  actor("user", "alice", ["invoke:assess", ...caps.assess.permissions]);
  input = {
    amount: 6400,
    duplicate: false,
    note: "Supplier requests a bank account change that has not been independently verified.",
  };
} else {
  const original = read(join(evidence, "editor.json")).original;
  cpSync(evidence, join(work, "editor", caseId), { recursive: true });
  mkdirSync(join(work, "workforce"));
  const db = new DatabaseSync(join(work, "workforce/workforce.db"));
  try {
    db.exec(
      readFileSync(
        join(root, "components/providers/sqlite/workforce/schema.sql"),
        "utf8",
      ),
    );
    for (const name of [
      "reviewer",
      "peer",
      "supervisor",
      ...(legalPortal ? ["relief"] : []),
    ]) {
      db.prepare("INSERT INTO worker VALUES ('acme',?,?,1,1)").run(name, firm);
      db.prepare(
        "INSERT INTO qualification VALUES ('acme',?,'EW','review')",
      ).run(name);
      db.prepare("INSERT INTO clearance VALUES ('acme',?,?)").run(name, caseId);
    }
    if (!legalPortal) {
      db.prepare(
        "INSERT INTO offer VALUES ('acme','transfer',?,?,'EW','review',4102444800000,0,NULL)",
      ).run(caseId, firm);
      db.prepare(
        "INSERT INTO review(tenant,task,original) VALUES ('acme','transfer',?)",
      ).run(original);
    }
  } finally {
    db.close();
  }
  const human = [
      "fs:workforce",
      "workforce:claim",
      "workforce:human",
      ...(legalPortal ? ["workforce:list"] : []),
    ],
    collaboration = [
      "fs:workforce",
      "workforce:collaborate:" + caseId,
      "fs:editor:" + caseId,
    ];
  infraBindings.workforce = binding(
    "workforce",
    "workforce.claim@1",
    [
      ...new Set([
        ...human,
        ...collaboration,
        ...(legalPortal ? ["workforce:attach-version"] : []),
        "workforce:peer",
        "workforce:supervise",
        "workforce:research",
        "workforce:verify-claim",
        "workforce:offer:" + caseId,
        "workforce:collect:" + caseId,
      ]),
    ],
    [
      mount("fs:workforce", "workforce", "/data"),
      mount("fs:editor:" + caseId, "editor", "/editor", true),
    ],
  );
  actor("engine", "engine", ["invoke:review", ...caps.review.permissions]);
  for (const name of legalPortal ? ["reviewer", "relief"] : ["reviewer"])
    actor(name, name, [
      "invoke:research",
      "cancel:research",
      ...caps.research.permissions,
      ...(legalPortal
        ? ["fs:editor:" + caseId, "workforce:attach-version"]
        : []),
      ...human,
    ]);
  actor("peer", "peer", [
    "invoke:workforce",
    ...(legalPortal
      ? [
          "fs:workforce",
          "workforce:human",
          "workforce:list",
          "fs:editor:" + caseId,
        ]
      : human),
    "workforce:peer",
  ]);
  actor("editor", "editor", ["invoke:workforce", ...collaboration]);
  actor("supervisor", "supervisor", [
    "invoke:workforce",
    ...human,
    "workforce:supervise",
  ]);
  actor("notify", "notify", ["deliver:review-" + caseId]);
  input = { case_id: caseId, original, deadline: Date.now() + 86400000 };
}
if (federated) {
  const inbox = firmInbox({
    tenant,
    permissions: caps.receive_evidence.permissions,
    address: "127.0.0.1:49542",
    peer: "willow-seller-firm",
    target: "receive_evidence",
    folder: "buyer-infrastructure",
  });
  identities.a2a_peer = inbox.identity;
  Object.assign(infraBindings, inbox.infrastructure.routes);
  provisionConnection(join(project, "seller-peer.json"), inbox.connection);
  infraBindings.sql = binding(
    "sql",
    "local.sql@1",
    [
      ...new Set(
        responseRoutes
          .flatMap((r) => caps[r].permissions)
          .filter((g) => g === "fs:sql" || g.startsWith("sql:")),
      ),
    ],
    [
      mount("fs:sql", "sql", "/data"),
      mount("fs:sql", "statements", "/statements", true),
    ],
  );
  actor("evidence_engine", "buyer-enquiries", [
    "invoke:review_evidence",
    "cancel:review_evidence",
    ...caps.review_evidence.permissions,
  ]);
  actor("response_notifier", "response_notifier", [
    "deliver:evidence_arrived",
    "invoke:publish_evidence_review",
    ...caps.publish_evidence_review.permissions,
    ...[
      "bind_evidence_review",
      "cancel_evidence_review",
      "ack_evidence_decision",
    ].flatMap((name) => ["invoke:" + name, ...caps[name].permissions]),
  ]);
  identities.reviewer.scopes.push(
    "deliver:evidence_decision",
    "invoke:pending_evidence",
    ...caps.pending_evidence.permissions,
    "invoke:read_evidence",
    ...caps.read_evidence.permissions,
  );
}
const application = ai ? "invoice" : example,
  route = ai ? "assess" : "review",
  alias = application + "." + route;
let trust;
for (const [name, component, bindings] of [
  [
    "app",
    app,
    Object.fromEntries(
      (ai
        ? ["assess", "policy"]
        : ["review", "research", "research-agent", ...responseRoutes]
      ).map((k) => [
        k,
        binding(
          k,
          (willow && k === "research-agent" ? "conveyancing" : application) +
            "." +
            k +
            "@1",
          caps[k].permissions,
        ),
      ]),
    ),
  ],
  ["infra", infra, infraBindings],
]) {
  const folder = join(work, name);
  write(join(work, "bindings.json"), { routes: bindings, identities });
  write(join(work, "lock.json"), {
    composed: name === "app" ? appHash : infraHash,
  });
  await native("fastgentic", [
    "package-profile",
    "--component",
    component,
    "--lock",
    join(work, "lock.json"),
    "--bindings",
    join(work, "bindings.json"),
    "--signing-key",
    join(project, ".fastgentic/development.pem"),
    "--key-id",
    "development",
    "--tenant",
    tenant,
    "--expiry-ms",
    String(federated ? Date.now() + 3600000 : 4102444800000),
    "--output",
    folder,
  ]);
  const cfg = read(join(folder, "deployment.json"));
  trust = cfg.trust_roots;
  for (const [k, r] of Object.entries(cfg.routes))
    routes[k] = {
      ...r,
      component: join(folder, r.component),
      release: join(folder, r.release),
      infrastructure: name === "infra",
    };
}
const limits = {
  fuel: 200000000,
  // Cold signed human/workforce composition can exceed one minute on hosted
  // machines. Keep this below the native gateway's 180-second operation bound.
  deadline_ms: ai ? 40000 : 120000,
  dispatch_depth: 8,
};
if (ai) {
  const index = "policy-index";
  write(join(work, "index.json"), {
    trust_roots: trust,
    routes: { [index]: routes[index] },
    identities: {
      indexer: {
        tenant,
        actor: "indexer",
        scopes: ["invoke:" + index, ...infraBindings[index].max_grants],
      },
    },
    execution_limits: limits,
  });
  for (const [id, text] of Object.entries(
    read(join(root, "examples/invoice/knowledge/policy-cards.json")),
  )) {
    write(join(work, "seed.json"), {
      op: "upsert",
      id,
      text,
      expected: 0,
      access: "finance",
    });
    await native(join(release(), "fastgentic-host"), [
      "run",
      join(work, "index.json"),
      "indexer",
      index,
      "local.policy-index@1",
      join(work, "seed.json"),
    ]);
  }
}
write(join(project, "deployment.json"), {
  trust_roots: trust,
  identities,
  routes,
  execution_limits: limits,
  execution_store: {
    identity: "store",
    route: store,
    contract: "local.execution-store@1",
    policy_ref: ai ? "local-ai" : "local",
  },
});
write(join(project, "input.json"), input);
write(join(project, "fastgentic.json"), {
  ...read(join(project, "fastgentic.json")),
  public: { [alias]: route },
  scopes: ["invoke:" + route],
});
console.log("Inside " + project + ", run:");
console.log(
  "fastgentic run .fastgentic/fixture/app/infrastructure.wasm --deployment deployment.json --identity " +
    (ai ? "user" : "engine"),
);
console.log(
  "In a second terminal in that directory, run: fastgentic invoke " +
    alias +
    " --input input.json",
);
