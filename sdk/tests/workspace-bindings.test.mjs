import test from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync, rmSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { assignmentWait, recordProgress } from "../embed/workspace-wait.ts";
test("An unknown effect replaces the earlier handoff and ignores delayed snapshots", () => {
  const review = { title: "Pending review", complete: false };
  const pending = recordProgress({}, "case", 4, review);
  const uncertain = recordProgress(pending, "case", 5);
  assert.equal(uncertain.case.title, "Check record status");
  assert.equal(uncertain.case.revision, 5);
  assert.equal(recordProgress(uncertain, "case", 4, review), uncertain);
  assert.equal(recordProgress(uncertain, "case", 6, { title: "Booked", complete: true }).case.complete, true);
});
test("A delegated wait cannot conceal an uncertain effect, retry or failure", () => {
  const binding = { waitingSubscription: "review", waitingLabel: "Pending review" };
  const wait = { status: "waiting", subscription: "review", failure: null };
  assert.equal(assignmentWait(binding, wait), "Pending review");
  for (const change of [
    { subscription: "effects", failure: "unknown-effect" },
    { subscription: "retry" }, { subscription: null }, { failure: "denied" },
    { status: "runnable" }, { status: "cancelled" },
  ]) assert.equal(assignmentWait(binding, { ...wait, ...change }), undefined);
});
const build = fileURLToPath(
  new URL("../embed/build-workspace.mjs", import.meta.url),
);
const house = fileURLToPath(
  new URL(
    "../../examples/house-buying/portfolio/workspace.json",
    import.meta.url,
  ),
);
test("Follow-up bindings keep the record key fixed and the webchat reusable", () => {
  const tmp = mkdtempSync(join(tmpdir(), "workspace-test-"));
  try {
    const file = join(tmp, "invoice.json"),
      out = join(tmp, "compiled");
    const task = {
      application: "inventory",
      capability: "explain",
      inputOutput: "review",
      messageInput: "query",
      replyOutput: "answer",
      label: "Review invoice",
    };
    const invoice = {
      name: "Invoice review",
      list: {
        application: "inventory",
        capability: "invoices",
        key: "id",
        label: "supplier",
        status: "status",
      },
      detail: {
        application: "inventory",
        capability: "detail",
        input: "id",
        tasks: [task],
      },
    };
    const bundle = (p) => {
      execFileSync(process.execPath, [build, p, out], { stdio: "pipe" });
      return readFileSync(join(out, "app.js"));
    };
    writeFileSync(file, JSON.stringify(invoice));
    assert.ok(bundle(file).equals(bundle(house)));
    // A different application can expose the same bounded directory with
    // its own JSON catalogue, records and controls. It cannot set permissions.
    const directory = {
      actor: "budget_owner", title: "Budget review", prefix: "$",
      table: "invoices", count: "total", sum: "amount",
      items: [{ id: "purchase", execution: "gateway-" + "a".repeat(64), amount: 175 }],
      list: {
        catalogue: "fastgentic.presentation@1", root: "root",
        elements: {
          root: { type: "Card", props: { title: "Purchases" }, children: ["total", "amount", "invoices"] },
          total: { type: "KPI", props: { label: "Pending", value: "0" } },
          amount: { type: "KPI", props: { label: "To pay", value: "0" } },
          invoices: { type: "RecordTable", props: { title: "Invoices", headers: ["Supplier", "Terms"],
            rows: [{ id: "purchase", cells: ["Townsend", "Net 30"] }] } },
        },
      },
      detail: {
        catalogue: "fastgentic.presentation@1", root: "root",
        elements: {
          root: { type: "Card", props: { title: "Purchase" }, children: ["pay"] },
          pay: { type: "ActionButton", props: { actionId: "pay", emphasis: "primary",
            confirmation: "I checked the amount" }, on: { press: { action: "pay" } } },
        },
      },
    };
    writeFileSync(file, JSON.stringify({ ...invoice, assignedInbox: directory }));
    assert.ok(bundle(file).equals(bundle(house)));
    for (const invalid of [
      { items: [] }, { actor: "wrong/user" }, { count: "invoices" }, { table: "missing" },
      ...[{ amount: -1 }, { id: "wrong" }, { execution: "bad" }].map(change => ({
        items: [{ ...directory.items[0], ...change }],
      })),
    ]) {
      writeFileSync(file, JSON.stringify({ ...invoice, assignedInbox: { ...directory, ...invalid } }));
      assert.throws(() => bundle(file), /Invalid assignment directory/);
    }
    const row = { ...task, inputOutput: "part", capability: "part", rowId: "part", inlineActions: true, messageInput: undefined };
    invoice.detail.tasks = [row];
    for (const invalid of [0, 1, 2.5, 101, "4"]) {
      invoice.detail.recordPageSize = invalid;
      writeFileSync(file, JSON.stringify(invoice));
      assert.throws(() => bundle(file), /Invalid case task bindings/);
    }
    invoice.detail.recordPageSize = 2;
    writeFileSync(file, JSON.stringify(invoice));
    assert.ok(bundle(file).equals(bundle(house)));
    for (const mismatch of [{inputOutput: "other"}, {capability: "other"}]) {
      invoice.detail.tasks = [{ ...row, ...mismatch }];
      writeFileSync(file, JSON.stringify(invoice));
      assert.throws(() => bundle(file), /Invalid case task bindings/);
    }
    invoice.detail.tasks = [row, { ...row, inputOutput: "other" }];
    writeFileSync(file, JSON.stringify(invoice));
    assert.throws(() => bundle(file), /Invalid case task bindings/);
    for (const invalid of [
      { rowId: "bad.name" },
      { rowId: "part", badge: { column: 1, value: "ready", tone: "invalid" } },
      { rowId: "part", badge: { column: 99, value: "ready", tone: "success" } },
      { rowId: "part", inlineActions: true },
      { rowId: "part", messageInput: undefined, inlineActions: 1 },
      { messageInput: undefined, inlineActions: true },
      { messageInput: "id" },
      { messageInput: "a.b" },
      { messageInput: undefined },
      { replyOutput: "__proto__" },
      { replyOutput: 4 },
    ]) {
      invoice.detail.tasks = [{ ...task, ...invalid }];
      writeFileSync(file, JSON.stringify(invoice));
      assert.throws(() => bundle(file), /Invalid case task bindings/);
    }
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
});

test("deployment OIDC settings are public, HTTPS only and separate from the app", () => {
  const tmp = mkdtempSync(join(tmpdir(), "client-settings-"));
  try {
    const config = join(tmp, "auth.json");
    const bundle = (settings) => {
      writeFileSync(config, JSON.stringify(settings));
      execFileSync(process.execPath, [build, house, tmp, "--oidc", config], {stdio:"pipe"});
    };
    const client = { issuer: "https://identity.example", clientId: "workspace" };
    bundle(client);
    const js = readFileSync(join(tmp,"app.js"));
    const html = readFileSync(join(tmp,"index.html"), "utf8");
    assert.ok(html.includes('"mode":"oidc"'));
    for (const invalid of [
      { issuer: "http://identity.example" },
      { issuer: "https://name@identity.example" },
      { issuer: "https://identity.example/?test" },
      { clientSecret: "forbidden" },
      { callback: "https://other.example" },
      { clientId: "" },
      { scopes: ["a b"] },
    ]) assert.throws(() => bundle({...client, ...invalid}), /Invalid public OIDC settings/);
    execFileSync(process.execPath, [build, house, tmp], {stdio:"pipe"});
    assert.ok(js.equals(readFileSync(join(tmp,"app.js"))));
    assert.ok(!readFileSync(join(tmp,"index.html"),"utf8").includes(client.issuer));
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
});

test("Shared inbox uses the same webchat bundle across queues and excludes static offers", () => {
  const tmp = mkdtempSync(join(tmpdir(), "shared-inbox-"));
  try {
    const workspace = JSON.parse(readFileSync(
      new URL("../../examples/shared-inbox/workspace.json", import.meta.url), "utf8",
    ));
    const compile = (config) => {
      const input = join(tmp, "workspace.json");
      writeFileSync(input, JSON.stringify(config));
      execFileSync(process.execPath, [build, input, tmp], { stdio: "pipe" });
      return readFileSync(join(tmp, "app.js"));
    };
    const shared = compile(workspace);
    const desk = JSON.parse(readFileSync(
      new URL("../../examples/review-desk/webchat.json", import.meta.url), "utf8",
    ));
    const practice = JSON.parse(readFileSync(
      new URL("../../" + desk.workspace, import.meta.url), "utf8",
    ));
    assert.equal(practice.detail.tasks.length, 8);
    assert.equal(practice.workQueues, undefined);
    assert.ok(shared.equals(compile(practice)));
    assert.deepEqual(workspace.workQueues, ["invoice", "onboarding"]);
    assert.equal(workspace.inboxOnly, true);
    assert.ok(shared.equals(compile({ ...workspace, workQueues: ["@authorized"] })));
    assert.ok(shared.equals(compile({
      ...workspace, name: "Stock reviews", workQueues: ["stock"],
      entry: { ...workspace.entry, application: "inventory" },
    })));
    execFileSync(process.execPath, [build, house, tmp], { stdio: "pipe" });
    assert.ok(shared.equals(readFileSync(join(tmp, "app.js"))));
    for (const invalid of [
      { entry: undefined }, { workQueues: undefined }, { workQueues: [] },
      { workQueues: ["@authorized", "stock"] }, { workQueues: ["stock", "stock"] }, { workQueues: ["../other"] },
      { schedules: true },
      { detail: { ...workspace.detail, tasks: [{
        application: "inventory", capability: "review", inputOutput: "item", label: "Review",
      }] } },
    ]) assert.throws(() => compile({ ...workspace, ...invalid }), /Invalid work queues|Inbox-only workspaces/);
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
});
