import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { declaredModels } from "../../examples/models.mjs";
import { checkWorkspace } from "../demos/check-workspace.mjs";

const demos = JSON.parse(readFileSync("scripts/demos/catalog.json")).demos;

test("travel preflight rejects missing decisions, extra privileges and missing migrations", () => {
  const check = (mutations) => checkWorkspace("travel", path => {
    const value = JSON.parse(readFileSync(path));
    mutations[path]?.(value);
    return value;
  });
  assert.equal(check({}).actors, 5);
  assert.throws(() => check({
    "examples/travel/launch.json": launch => launch.description += " changed",
  }), assert.AssertionError);
  assert.throws(() => check({
    "examples/travel/webchat.json": site => site.deployment.scope.tenant = "another",
  }), assert.AssertionError);
  assert.throws(() => check({
    "examples/travel/bindings.json": ({ profile }) => profile.record_migrations = [],
  }), /Duplicate migration declaration/);
  assert.throws(() => check({
    "examples/travel/decisions.json": ({ actions }) => {
      delete actions.approve_exception;
      delete actions.decline_exception;
    },
  }), /Unexpected reviewer decisions/);
  assert.throws(() => check({
    "examples/travel/bindings.json": ({ deployment }) => {
      deployment.identities.jordan_blake.scopes.push("invoke:sql", "fs:sql");
    },
  }), /Unexpected reviewer scopes/);
  assert.throws(() => check({
    "examples/travel/webchat.json": ({ deployment }) => delete deployment.record_migrations,
  }), /Missing startup migrations/);
  assert.throws(() => check({
    "examples/travel/webchat.json": ({ deployment }) => {
      deployment.record_migrations[0].history[0].version++;
    },
  }), /Record schema differs from startup migration/);
  assert.throws(() => check({
    "examples/travel/webchat.json": ({ deployment }) => {
      deployment.record_migrations[0].namespace = "unrelated";
    },
  }), /Missing observed namespace/);
  assert.throws(() => check({
    "examples/travel/decisions.json": ({ capabilities }) => {
      capabilities.open_record.config.namespace = "unrelated";
    },
  }), /Record write has no startup migration/);
});

test("each delivery downloads exactly its declared pinned models", () => {
  const selected = id => declaredModels([demos.find(row => row.id === id).manifest]);
  assert.deepEqual(demos.map(({id}) => id).sort(), ["house-buying", "house-buying-assisted", "network", "review-desk", "shared-inbox", "travel"]);
  assert.ok(demos.every(row => row.builder.script === "scripts/demos/webchat.mjs"));
  assert.deepEqual(selected("house-buying-assisted"), ["gemma3/latest"]);
  assert.deepEqual(selected("house-buying"), []);
  assert.deepEqual(selected("review-desk"), []);
  assert.deepEqual(selected("shared-inbox"), []);
  assert.deepEqual(selected("network"), []);
  assert.deepEqual(selected("travel"), []);
  assert.deepEqual(declaredModels(demos.map(row => row.manifest)).sort(),
    ["gemma3/latest"]);
});

test("missing declarations and unexpected model digests fail before network access", t => {
  const dir = mkdtempSync(join(tmpdir(), "fg-model-inputs-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const path = join(dir, "demo.json");
  writeFileSync(path, "{}");
  assert.throws(() => declaredModels([path]), /Missing model declarations/);
  writeFileSync(path, JSON.stringify({ models: [{ name: "gemma3:latest", sha256: "0".repeat(64) }] }));
  assert.throws(() => declaredModels([path]), /Unknown model name or digest/);
});

test("demo signing credentials belong only to the release environment", () => {
  const workflow = name => readFileSync(`.github/workflows/${name}.yml`, "utf8");
  const caller = workflow("example");
  const [unprivileged, seal, publish] = caller.split(/^  demo-(?:receipts|publications):$/m);
  assert.doesNotMatch(unprivileged, /secrets:\s*inherit|MINISIGN_SECRET_KEY|FASTGENTIC_QUALIFICATION_APP_KEY|environment: release/);
  assert.match(seal, /needs\.demo-qualification\.result == 'success'/);
  assert.match(seal, /needs\.demo-build\.outputs\.cache_key/);
  assert.doesNotMatch(seal, /FASTGENTIC_RIG_API_KEY/);
  assert.match(publish, /needs\.demo-receipts\.result == 'success'/);
  assert.match(publish, /needs\.select\.outputs\.rig == 'true' && secrets\.FASTGENTIC_RIG_API_KEY/);
  for (const [job, permission] of [[seal, "read"], [publish, "write"]]) {
    assert.match(job, /github\.ref == 'refs\/heads\/main'/);
    assert.doesNotMatch(job, /^    uses:|secrets:\s*inherit/m);
    assert.match(job, /^    environment: release$/m);
    assert.ok(job.indexOf("HAS_SIGNER:") < job.indexOf("actions/checkout@"));
    assert.match(job, /HAS_SIGNER: \$\{\{ secrets\.MINISIGN_SECRET_KEY != ''/);
    assert.match(job, /HAS_DESTINATION: \$\{\{ inputs\.independent_commit == '' \|\|/);
    assert.match(job, /MINISIGN_SECRET_KEY: \$\{\{ secrets\.MINISIGN_SECRET_KEY \}\}/);
    assert.match(job, /private-key: \$\{\{ secrets\.FASTGENTIC_QUALIFICATION_APP_KEY \}\}/);
    assert.match(job, /repositories: fastgentic-demo-qualification\n/);
    assert.match(job, new RegExp(`permission-contents: ${permission}$`, "m"));
  }
});

test("assisted sale ties each analyst passage to a reviewed document and assigned role", async () => {
  const { default: fixture } = await import("../../sdk/tests/house-portfolio-fixture.cjs");
  const access = {
    actors: { analyst: ["invoke:reader", "invoke:model"] },
    bindings: { model: { actor: "analyst" } },
    routes: { reader: { infrastructure: false }, model: { infrastructure: true } },
  };
  const workers = { reader: { kind: "fastgentic.worker@1", config: { model_route: "model" } } };
  const document = { review: true, roles: ["analyst"], title: "Offer", rev: 2, body: "Evidence" };
  const documents = new Map([["pin", document]]);
  const prompt = { op: "set", into: "prompt", value: "Question?\nPassage from Offer, revision 2:\nEvidence" };
  const call = { op: "call", target: "reader", input: { prompt: "prompt" } };
  const branch = (field, equals, yes) => ({ op: "branch", field, equals, yes, no: [] });
  const verify = () => fixture.checkPassages(documents, [
    branch("actor", "analyst", [branch("pmd_sha256", "pin", [prompt, call])]),
  ], access, workers);
  verify();
  for (const [object, key, value] of [
    [document, "roles", ["another"]],
    [document, "body", "Replaced"],
    [document, "rev", 1],
    [document, "review", false],
    [call, "target", "another"],
    [call, "target", "model"],
    [access.bindings.model, "actor", "another"],
    [prompt, "value", "Question?\nEvidence"],
  ]) {
    const previous = object[key];
    object[key] = value;
    assert.throws(verify, /Unverified synthetic analyst/);
    object[key] = previous;
  }
  documents.clear();
  assert.throws(verify, /Unverified synthetic analyst/);
});

test("automatic findings require the assigned property, principal and exact revision", async () => {
  const { default: fixture } = await import("../../sdk/tests/house-activation-fixture.cjs");
  const document = { case_id: "case1", review: true, roles: ["reader"], title: "Offer", rev: 2, body: "Evidence" };
  const sale = { id: "case1", address: "Subject", assigned: ["reader", "controller"] };
  const input = { publication: "pin", prompt: "Question?\nPassage from Offer, revision 2:\nEvidence" };
  const plan = { controller: "controller", subject: "Subject", services: [{ principal: "reader", documents: [input] }] };
  const verify = () => fixture.checkSources(plan, [sale], new Map([["pin", document]]));
  verify();
  for (const [object, key, value] of [
    [sale, "assigned", ["reader"]],
    [sale, "address", "Other"],
    [document, "case_id", "case2"],
    [document, "roles", ["another"]],
    [document, "body", "Changed"],
    [document, "rev", 3],
    [document, "review", false],
    [input, "publication", "other"],
  ]) {
    const saved = object[key];
    object[key] = value;
    assert.throws(verify);
    object[key] = saved;
  }
});

test("analyst questions resolve only against unique current assigned revisions", async () => {
  const { default: fixture } = await import("../../sdk/tests/house-activation-fixture.cjs");
  const load = path => JSON.parse(readFileSync(new URL(path, import.meta.url)));
  const policy = load("../../examples/house-buying-assisted/automation.json");
  const sample = load("../../sdk/tests/fixtures/house-review/portfolio.json");
  const resolve = () => fixture.resolveRequests(policy, sample);
  const doc = sample.documents.find(d => d.case_id === "CASE-01" && d.id === "lender");
  const request = policy.services[0].documents[0];
  assert.equal(resolve().services[0].documents[0].prompt,
    request.question + "\nPassage from " + doc.title + ", revision 1:\n" + doc.body);
  assert.equal(request.prompt, undefined);
  for (const rev of [doc.rev, doc.rev + 1]) {
    sample.documents.push({ ...doc, rev });
    assert.throws(resolve, /Invalid analyst request/);
    sample.documents.pop();
  }
  for (const patch of [{ document: "fixtures" }, { revision: 2 }, { prompt: "substituted" }, { question: "first\nsecond" }]) {
    const changed = structuredClone(policy);
    Object.assign(changed.services[0].documents[0], patch);
    assert.throws(() => fixture.resolveRequests(changed, sample), /Invalid analyst request/);
  }
});

test("upload analysis is bound to the submitting party and assigned reader", async () => {
  const { default: fixture } = await import("../../sdk/tests/house-activation-fixture.cjs");
  const load = path => JSON.parse(readFileSync(new URL(path, import.meta.url)));
  const policy = load("../../examples/house-buying-assisted/automation.json");
  const sample = load("../../sdk/tests/fixtures/house-review/portfolio.json");
  const resolved = fixture.resolveRequests(policy, sample);
  for (const [i, service] of resolved.services.entries()) {
    const request = sample.requests[i];
    assert.equal(service.submission.prompt, service.submission.question + "\n" + request.markdown);
    for (const patch of [
      { submitter: "estate_agent" }, { request: "other" },
      { prompt: "untrusted" }, { document: "different" },
      { ...policy.services[1-i].submission, document: service.submission.document },
    ]) {
      const changed = structuredClone(policy);
      Object.assign(changed.services[i].submission, patch);
      assert.throws(() => fixture.resolveRequests(changed, sample), /Invalid assigned submission/);
    }
  }
});

test("entry observations preserve order and use nearest rank with sample variance", async () => {
  const { summarizeReads } = await import("../../sdk/tests/house-warmup.mjs");
  const samples = Array.from({ length: 30 }, (_, i) => 30 - i);
  const report = summarizeReads(samples);
  assert.equal(report.samples_ms[0], 30);
  assert.equal(report.p50_ms, 15);
  assert.equal(report.p95_ms, 29);
  assert.equal(report.p99_ms, 30);
  assert.equal(report.variance_ms2, 77.5);
  assert.equal(report.reads_per_second, 1000 / 15.5);
  assert.throws(() => summarizeReads(samples.slice(1)));
  for (const invalid of [0, -1, NaN, Infinity])
    assert.throws(() => summarizeReads([...samples, invalid]));
});

test("Network peer requires a separate unprivileged tool and a scoped client", () => {
  const check = (mutate) => checkWorkspace("network", path => {
    const value = JSON.parse(readFileSync(path));
    mutate[path]?.(value);
    return value;
  });
  assert.equal(check({}).actors, 3);
  for (const mutation of [
    { "examples/network/bindings.json": b => delete b.deployment.routes.confirm_observation },
    { "examples/network/bindings.json": b => b.deployment.routes.confirm_observation = b.deployment.routes.open_record },
    { "examples/network/calendar.json": app => app.capabilities.maintenance_window.permissions.push("fs:sql") },
    { "examples/network/calendar-mcp.json": peer => peer.bindings.mcp.tools[0].contract = "other.lookup@1" },
    { "examples/network/decisions.json": app => app.capabilities.optical.permissions.push("mcp:tool:other") },
    { "examples/network/webchat.json": site => site.mcpPeer.route = "sql" },
    { "examples/network/bindings.json": b => b.deployment.routes.maintenance_window = {} },
  ]) assert.throws(() => check(mutation), assert.AssertionError);
});

test("signed launch cannot depend on its own listener", async () => {
  const { createHash } = await import("node:crypto");
  const launch = JSON.parse(readFileSync("examples/network/launch.json"));
  launch.services.find(s => s.id === "peer").depends_on.push("peer");
  assert.throws(() => checkWorkspace("network", path => {
    if (path === "examples/network/launch.json") return launch;
    const value = JSON.parse(readFileSync(path));
    if (path === "examples/network/demo.json")
      value.launch_sha256 = createHash("sha256").update(JSON.stringify(launch)).digest("hex");
    return value;
  }), /Invalid service dependency order/);
});

test("sale packages resolve each granted query exactly once", async () => {
  const { default: statements } = await import("../../sdk/tests/house-statements.cjs");
  const { mkdirSync, symlinkSync } = await import("node:fs");
  const root = mkdtempSync(join(tmpdir(), "sale-statements-"));
  try {
    const { default: plans } = await import("../../sdk/tests/house-record-plan.cjs");
    const plan = {version:1, migrations:{}, operations:{
      lookup:{select:[{value:1}]}, unused:{select:[{value:2}]}
    }};
    const {id,sql} = plans.compile(plan).operations.get("lookup");
    const grant="sql:"+id;
    const directory = join(root,"portfolio");
    mkdirSync(join(directory,"statements"),{recursive:true});
    const file = join(directory,"record-plan.json");
    writeFileSync(file,JSON.stringify(plan));
    writeFileSync(join(directory,"statements",id+".sql"),"SELECT 3");
    assert.deepEqual([...statements(root, ["fs:sql",grant])], [[id+".sql",Buffer.from(sql)]]);
    for (const invalid of ["sql:missing","sql:alias","sql:../lookup","invoke:lookup",grant])
      assert.throws(() => statements(root,[grant,invalid]), /Invalid statement|Expected one source/);
    mkdirSync(join(root,"signing"));
    const duplicate=join(root,"signing","record-plan.json");
    writeFileSync(duplicate,JSON.stringify(plan));
    assert.throws(()=>statements(root,[grant]),/Duplicate record plan/);
    rmSync(duplicate);
    symlinkSync(file,duplicate);
    assert.throws(()=>statements(root,[grant]),/Invalid record plan/);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("macOS browser checks preserve failure status with inherited stderr", {
  skip: process.platform !== "darwin",
}, async () => {
  const { spawnSync } = await import("node:child_process");
  const script = `
    import { spawn } from "node:child_process";
    import { finishBrowserCheck } from "./scripts/demos/webchat-exit.mjs";
    const child = spawn("/bin/sh", ["-c", "sleep 5 &"], { stdio: ["ignore", "ignore", "pipe"] });
    child.on("exit", () => {
      process.exitCode = 6;
      setTimeout(() => { process.exitCode = 7; }, 1400);
      setTimeout(() => { process.exitCode = 8; }, 3500).unref();
      finishBrowserCheck();
    });
  `;
  const result = spawnSync(process.execPath, ["--input-type=module", "-e", script], { timeout: 8000 });
  assert.equal(result.status, 7, result.stderr?.toString());
});
