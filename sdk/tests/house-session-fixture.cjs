// Synthetic inputs for the native workspace factory. The optional portfolio
// compiles sample documents in the new fixture directory before startup.
const fs = require("node:fs"),
  path = require("node:path"),
  crypto = require("node:crypto"),
  { DatabaseSync } = require("node:sqlite");
const publish = process.argv[2] === "--public-templates";
if (publish) process.argv.splice(2, 1);
const [
  target,
  portfolio,
  signing,
  sqlite,
  attestation,
  validatorPath,
  web,
  runtime,
  port,
  delivery,
  receiverKey,
  endpoint,
  clearance,
  variant,
  workerWasm,
  adapterWasm,
  automation,
  accessPath,
  workersPath,
  workforce,
  reviewPath,
] = process.argv.slice(2);
if (!Number.isInteger(+port) || +port < 1024 || +port > 65534)
  throw Error("Expected a local browser test port");
const root = path.resolve(target),
  assets = root + "/assets",
  session = root + "/session",
  src = path.resolve(__dirname, "../../examples/house-buying") + "/";
fs.mkdirSync(root, { mode: 0o700 });
const mkdir = (d) => fs.mkdirSync(d, { mode: 0o700, recursive: true }),
  save = (f, x) => {
    mkdir(path.dirname(f));
    fs.writeFileSync(
      f,
      typeof x === "string" || Buffer.isBuffer(x)
        ? x
        : JSON.stringify(x, null, 2),
      { mode: 0o600 },
    );
  };
const hash = (b) => crypto.createHash("sha256").update(b).digest("hex"),
  read = (file) => fs.readFileSync(file);
mkdir(session);
mkdir(assets);
const recipe = {
  schema_version: 1,
  validity_seconds: 3500,
  keys: [
    { id: "publisher", outputs: [] },
    ...["author", "peer"].map((id) => ({
      id,
      outputs: [{ path: "project/" + id + "/seed", format: "pkcs8-der" }],
    })),
  ],
  files: [],
  directories: ["project/state", "project/incoming", "project/publications"],
  secrets: [],
  signatures: [],
};
const put = (p, x, format = "json") => {
  if (!p.startsWith("web/") && !p.startsWith("invitations/"))
    p = "project/" + p;
  save(assets + "/templates/" + p, x);
  recipe.files.push({ path: p, source: "templates/" + p, format });
};

const {
  deployment: conf,
  browser,
  providers,
} = require("./fixtures/house-review/bindings.json");
const assisted = variant === "--firm-review";
if (assisted && (!workerWasm || !adapterWasm))
  throw Error("Missing worker or adapter");
if (
  !assisted &&
  (workerWasm || adapterWasm || (variant && variant !== "--portfolio"))
)
  throw Error("Unknown synthetic fixture");
const sample = variant
  ? require("./fixtures/house-review/portfolio.json")
  : undefined;
if (sample) {
  Object.assign(conf.routes, sample.routes);
  providers.sql.max_grants.push(...sample.sql);
  for (const [actor, scopes] of Object.entries(sample.grants))
    conf.identities[actor].scopes.push(...scopes);
}
const expiry = "{{expires_unix_ms}}",
  base = "{{session}}/project/";
if (endpoint) {
  if (
    !/^127\.0\.0\.1:\d{4,5}$/.test(endpoint) ||
    +endpoint.split(":")[1] > 65535
  )
    throw Error("Loopback receiver required");
  recipe.keys.push({
    id: "transport",
    outputs: [{ path: "project/dispatch/seed", format: "pkcs8-der" }],
  });
  recipe.secrets.push("wire");
  put("dispatch/token", "{{secret:wire}}", "text");
  put("dispatch/endpoint", endpoint, "text");
  put("transport-public.json", {
    endpoint,
    signer: "{{key:transport:public-hex}}",
    tokenHash: "{{sha256:wire}}",
  });
  const scopes = ["fs:dispatch", "send:revision"];
  conf.routes.send_pair = {
    files: [
      {
        guest_path: "/dispatch",
        path: base + "dispatch",
        read_only: true,
        scope: "fs:dispatch",
      },
    ],
    infrastructure: true,
  };
  providers.send_pair = {
    capability: "send_pair",
    contract: "local.send_pair@1",
    max_grants: [...scopes, "tcp:connect:" + endpoint],
  };
}
const installed = new Set(),
  apps = [
    ["portfolio", portfolio],
    ["signing", signing],
    ["signing/delivery", delivery],
    ["clearance", clearance],
  ].map(([name, wasm]) => ({
    app: require(src + name + "/application.json"),
    wasm,
  }));
// Only the synthetic factory uses these review bindings. No worker invitations
// or public worker endpoints. Both adapters need separate, fresh local secrets.
const adapterRoutes = new Set();
if (assisted) {
  const dir = path.resolve(__dirname, "../../docs/prototypes/pc17/firm-review");
  const { actors, models, routes, bindings } = require(
    accessPath ?? path.join(dir, "access.json"),
  );
  const overlay = require(reviewPath ?? path.join(dir, "overlay.json"));
  Object.assign(apps[0].app.capabilities, overlay.capabilities);
  Object.assign(apps[0].app.exports, overlay.exports);
  apps.push({
    app: require(workersPath ?? path.join(dir, "workers.json")),
    wasm: workerWasm,
  });
  Object.assign(conf.routes, routes);
  Object.assign(providers, models);
  for (const [actor, scopes] of Object.entries(actors))
    conf.identities[actor].scopes.push(...scopes);
  if (
    hash(read(adapterWasm)) !==
    (publish
      ? process.env.FASTGENTIC_BUILT_MODEL_SHA256
      : "99ebf7e04b56666195a3f36e746ec55d629a2c7c1f40750f6d059b31701fe336")
  )
    throw Error("Adapter pin mismatch");
  for (const [name, binding] of Object.entries(bindings)) {
    adapterRoutes.add(name);
    recipe.secrets.push(name);
    put(name + "/token", "{{secret:" + name + "}}", "text");
    put(name + "/config.json", binding);
  }
}
const profile = require("./house-workspace-bindings.cjs")(
  conf,
  apps.map(({ app }) => app),
  browser,
  sample,
  automation ? require(accessPath) : undefined,
);
const proposal = require("./fixtures/house-review/proposal.json");
const roles = proposal.participants;
const activeSale = sample?.sales.filter((s) => s.id === proposal.offer.case_id);
if (
  publish &&
  (!sample ||
    (assisted && (!automation || !accessPath || !workersPath || !reviewPath)))
)
  throw Error("Public installs require explicit application inputs");
if (
  !roles.length ||
  new Set(roles).size !== roles.length ||
  proposal.author === proposal.peer ||
  ![proposal.author, proposal.peer].every((id) => roles.includes(id)) ||
  roles.some(
    (id) =>
      !/^[a-z][a-z_0-9]{0,62}$/.test(id) ||
      conf.identities[id]?.tenant !== proposal.tenant ||
      [profile.actor, "store", "delegate"].includes(id),
  ) ||
  (sample &&
    (activeSale.length !== 1 ||
      activeSale[0].assigned.length !== roles.length ||
      roles.some((id) => !activeSale[0].assigned.includes(id)) ||
      activeSale[0].events.length))
)
  throw Error("Invalid participant or initial sale assignment");
const validator = read(validatorPath);
const validatorDigest = hash(validator);
if (validatorDigest !== profile.artifact_upload.validator_sha256) {
  const platform = process.platform + "-" + process.arch;
  if (
    sample?.validatorPins?.[platform] !== validatorDigest &&
    !(publish && process.env.FASTGENTIC_BUILT_PMD_SHA256 === validatorDigest)
  )
    throw Error("Validator pin mismatch");
  profile.artifact_upload.validator_sha256 = validatorDigest;
}
if (publish) {
  profile.artifact_upload.validator = "{{installed-validator}}";
  profile.artifact_upload.validator_sha256 = "{{installed-validator-sha256}}";
} else {
  save(assets + "/bin/pmd", validator);
  fs.chmodSync(assets + "/bin/pmd", 0o700);
}
// Synthetic fixture rows only. Preserve the order of dependent tables
// and per-table row IDs. Public packages carry an empty schema.
const batches = new Map();
function insert(table, row) {
  if (!batches.has(table)) batches.set(table, []);
  batches.get(table).push(row);
}
const seed = require("./house-portfolio-fixture.cjs");
function compileDocuments() {
  return seed({
    sample,
    sale: activeSale[0],
    tenant: proposal.tenant,
    insert,
    root,
    put,
    hash,
    validator: publish ? path.resolve(validatorPath) : assets + "/bin/pmd",
  });
}
let resolvedPlan;
if (automation) {
  if (!publish || !assisted) throw Error("Expected signed synthetic factory");
  const enroll = require("./house-activation-fixture.cjs");
  for (const [actor, name] of Object.entries(
    require(accessPath).observers ?? {},
  )) {
    const cap = apps[0].app.capabilities[name];
    if (
      !roles.includes(actor) ||
      cap?.kind !== "fastgentic.flow@1" ||
      !cap.permissions.every(
        (scope) =>
          scope === "fs:workforce" ||
          scope === "invoke:workforce" ||
          /^workforce:read:[0-9a-f]{64}$/.test(scope),
      ) ||
      !cap.config.steps.some((step) => step.op === "call") ||
      !cap.config.steps.every(
        (step) =>
          (step.op === "branch" &&
            step.yes.length === 0 &&
            step.no.length === 1 &&
            step.no[0].op === "reject") ||
          (step.op === "rules" &&
            Object.values(step.bindings).every((b) => b.kind === "cel")) ||
          (step.op === "call" &&
            step.target === "workforce" &&
            step.request.work === "read_finding"),
      )
    )
      throw Error("Invalid finding observer");
    conf.identities[actor].scopes.push("invoke:" + name);
  }
  for (const [requestId, markdown] of Object.entries(
    require(automation).samples ?? {},
  )) {
    const requests = sample.requests.filter(
      (request) => request.id === requestId,
    );
    if (
      requests.length !== 1 ||
      typeof markdown !== "string" ||
      !markdown.trim()
    )
      throw Error("Unknown synthetic document request");
    requests[0].markdown = markdown;
  }
  resolvedPlan = enroll.resolveRequests(require(automation), sample);
  const documents = compileDocuments();
  const submissions = new Map();
  for (const { actor, submission } of resolvedPlan.services) {
    if (!submission) continue;
    const request = sample.requests.find(
      (r) => r.id === submission.request && r.actor === submission.submitter,
    );
    if (
      hash(read(path.join(root, "samples", request.file + ".pmd"))) !==
      submission.publication
    )
      throw Error("Submission pin mismatch");
    submissions.set(
      submission.publication,
      path.join(root, "samples", request.file + ".pmd"),
    );
    const authority = {
      tenant: proposal.tenant,
      actor: actor + "_receipt",
      case_id: submission.case_id,
    };
    insert("matter_assignment", authority);
    insert("matter_publication_authority", authority);
  }
  require("./house-activation-fixture.cjs").checkSources(
    resolvedPlan,
    sample.sales,
    documents,
  );
  enroll({
    publicationBytes(publication) {
      if (!/^[0-9a-f]{64}$/.test(publication))
        throw Error("Invalid publication pin");
      return read(
        submissions.get(publication) ??
          path.join(assets, "templates/project/publications", publication),
      );
    },
    deployment: conf,
    profile,
    recipe,
    providers,
    access: require(accessPath),
    workers: require(workersPath),
    plan: resolvedPlan,
    steps: apps[0].app.capabilities.review.config.steps,
    release: hash(read(workforce)),
    component: hash(read(workerWasm)),
    receiptComponent: hash(read(portfolio)),
    readerApplication: apps[0].app,
    participants: roles,
  });
}
for (const [name, r] of Object.entries(conf.routes)) {
  const provider = providers[name];
  const binding = apps.find(({ app }) => Object.hasOwn(app.capabilities, name));
  const authorization = provider ?? {
    capability: name,
    contract: binding.app.application_id + "." + name + "@1",
    max_grants: binding.app.capabilities[name].permissions.toSorted(),
  };
  const component = read(
    name === "workforce"
      ? workforce
      : adapterRoutes.has(name)
        ? adapterWasm
        : provider
          ? name.endsWith("_attest") ||
            name === "check_receipt" ||
            name === "send_pair"
            ? attestation
            : sqlite
          : binding.wasm,
  );
  const digest = hash(component),
    file = "wasm/" + digest + ".wasm";
  if (name === "send_pair")
    r.provider_transport = {
      route: name,
      tenant: "local",
      capability: name,
      contract: authorization.contract,
      sha256: digest,
      endpoint,
      required_scopes: ["fs:dispatch", "send:revision"],
    };
  if (!installed.has(file)) put(file, component, "bytes");
  installed.add(file);
  const rel = "releases/" + name + ".json";
  put(rel, {
    key_id: "development",
    manifest: {
      abi: "fastgentic:runtime/application@0.1.0",
      ...authorization,
      schema: 1,
      tenant: "local",
      sha256: digest,
      valid_until_unix_ms: expiry,
    },
  });
  recipe.signatures.push({ path: "project/" + rel, key: "publisher" });
  r.component = base + file;
  r.release = base + rel;
}
put("profile.json", profile);
const digests = {};
for (const name of [...roles, "delegate"]) {
  recipe.secrets.push(name);
  put(
    name === "delegate" ? "delivery-client/delegate" : "invitations/" + name,
    "{{secret:" + name + "}}",
    "text",
  );
  digests[name] = "{{bearer-sha256:" + name + "}}";
}
if (publish) delete digests.delegate;
put("principal-digests.json", digests);
if (sample && !publish) {
  // Only the people in this synthetic sale can open a webchat tab. The
  // delivery principal belongs to the private transport client.
  put(
    "principals.json",
    Object.fromEntries(roles.map((role) => [role, digests[role]])),
  );
  for (const role of roles)
    recipe.files.push({
      path: "project/invitations/" + role,
      source: "templates/invitations/" + role,
      format: "text",
    });
}
put("deployment.json", conf);
for (const f of ["app.js", "index.html"])
  put("web/" + f, read(path.join(web, f)), "bytes");
const statements = require("./house-statements.cjs");
for (const [name, source] of statements(src, providers.sql.max_grants))
  put("statements/" + name, source, "bytes");
const db = new DatabaseSync(assets + "/seed.sqlite");
db.exec("PRAGMA foreign_keys=ON");
for (const name of require("./fixtures/house-review/schemas.json")) {
  if (!/^[a-z][a-z0-9_-]*(?:\/[a-z][a-z0-9_-]*)+$/.test(name))
    throw Error("Invalid fixture schema path");
  db.exec(require("./house-record-plan.cjs").lookup(src, name));
}
if (sample && !automation) {
  const documents = compileDocuments();
  if (assisted) {
    const dir = path.resolve(
      __dirname,
      "../../docs/prototypes/pc17/firm-review",
    );
    seed.checkPassages(
      documents,
      apps[0].app.capabilities.review.config.steps,
      require(accessPath ?? path.join(dir, "access.json")),
      require(workersPath ?? path.join(dir, "workers.json")).capabilities,
    );
  }
} else if (!sample)
  for (let n = 1; n <= 30; n++) {
    const key = "CASE-" + String(n).padStart(2, "0");
    insert("sale", {
      case_id: key,
      title: "Synthetic " + n,
      address: n === 1 ? "18 Willow Avenue" : n + " Sample Street",
      price_pence: n === 1 ? 63500000 : 62500000,
    });
    for (const actor of roles) {
      const client = require("./fixtures/house-review/enrolment.json")
        .find((b) => b.table === "participant")
        .rows.some((r) => r.actor === actor);
      if (n > 1 && client) continue;
      const owner = { tenant: "local", actor, case_id: key };
      insert("matter_assignment", owner);
      if (client)
        insert("matter_workspace_entry", { ...owner, perspective: actor });
    }
  }
// Test assets are short-lived. Use one deadline for the seed, both signers
// and receiver. Rebuild the fixture if it expires, never renew stored approvals.
const assignmentDeadline = publish
  ? expiry
  : Date.now() + recipe.validity_seconds * 1000;
const { offer } = proposal;
insert("offer", offer);
const subjects = [];
for (const { task, format, source } of proposal.documents) {
  if (!/^[a-z][a-z_0-9-]*$/.test(source))
    throw Error("Invalid evidence source");
  if (!["docx", "pmd"].includes(format)) throw Error("Unknown review format");
  const s = {
    task,
    format,
    resource: offer.case_id,
    revision: offer.revision,
    purpose: proposal.purpose,
  };
  for (const version of ["original", "reviewed"]) {
    const bytes = read(src + source + "/documents/" + version + "." + format);
    s[version] = hash(bytes);
    if (version === "original")
      for (const dir of ["subjects", "peer-subjects", "publications"])
        put(dir + "/" + s[version], bytes, "bytes");
  }
  const a = {
    subject: s,
    author: proposal.author,
    peer: proposal.peer,
    tenant: proposal.tenant,
    recipient: proposal.recipient,
    expires_ms: assignmentDeadline,
    author_key: "{{key:author:public-hex}}",
    peer_key: "{{key:peer:public-hex}}",
  };
  const row = {
    task: s.task,
    tenant: a.tenant,
    case_id: s.resource,
    revision: s.revision,
    author: a.author,
    peer: a.peer,
    purpose: s.purpose,
    format: s.format,
    original: s.original,
    reviewed: s.reviewed,
    expires_ms: a.expires_ms,
    revoked: 0,
  };
  insert("signature_assignment", row);
  if (endpoint) insert("signature_dispatch", { task: s.task });
  subjects.push(a);
}
// Both installers consume the same reviewed fixture. The original plan is
// used only by independent migration checks.
for (const { table, rows } of require("./fixtures/house-review/enrolment.json"))
  for (const row of rows) insert(table, row);
if (publish) {
  const database = "project/sql/business.sqlite";
  recipe.initial_rows = Array.from(batches, ([table, rows]) => ({
    database,
    table,
    rows,
  }));
  db.exec("VACUUM");
} else {
  // Populate only the isolated historical test fixture. No existing session
  // or user-provided database can be passed to this installer.
  for (const [table, rows] of batches) {
    const columns = Object.keys(rows[0]);
    if (![table, ...columns].every((k) => /^[a-z][a-z0-9_]*$/.test(k)))
      throw Error("Invalid fixture identifier");
    const stmt = db.prepare(
      "INSERT INTO " +
        table +
        " (" +
        columns.join(",") +
        ") VALUES (" +
        columns.map(() => "?").join(",") +
        ")",
    );
    for (const row of rows) stmt.run(...columns.map((k) => row[k]));
  }
}
db.close();
recipe.files.push({
  source: "seed.sqlite",
  path: "project/sql/business.sqlite",
  format: "bytes",
});
for (const p of [
  "author/assignments.json",
  "peer/assignments.json",
  "public-signers.json",
  "enrolment/assignments.json",
])
  put(p, subjects);
const receiver = publish ? "{{key:recipient:public-hex}}" : read(receiverKey);
if (!publish && !/^[a-f0-9]{64}$/.test(receiver.toString()))
  throw Error("Expected enrolled receiver public key");
put("enrolment/receiver-key", receiver, publish ? "text" : "bytes");
if (endpoint) {
  put("dispatch/receiver-key", receiver, publish ? "text" : "bytes");
  put("dispatch/assignments.json", subjects);
}
save(assets + "/recipe.json", recipe);
for (const [service, config] of Object.entries({
  factory: { kind: "workspace-factory", recipe: "recipe.json" },
  browser: {
    kind: "workspace-http",
    profile: "project",
    web: "web",
    libexec: "libexec",
    principals: "project/principal-digests.json",
    credentials: "invitations",
  },
})) {
  const file = assets + "/" + service + ".json";
  save(file, config);
  save(root + "/" + service + ".json", {
    schema_version: 1,
    session,
    assets,
    runtime: path.resolve(runtime),
    ports: { factory: +port + 1, browser: +port },
    service,
    ready_file: root + "/" + service + ".ready",
    config: file,
  });
}

save(root + "/url", "http://127.0.0.1:" + port);
