import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync, rmSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { actionSectionSchema } from "@fastgentic/react";

const workspace = JSON.parse(
  readFileSync(
    new URL(
      "../../examples/house-buying/portfolio/workspace.json",
      import.meta.url,
    ),
  ),
);
const section = workspace.detail.afterSummary;

test("ActionSection accepts bounded presentation only, never routes or extra authority", () => {
  assert.ok(actionSectionSchema.safeParse(section).success);
  const { upload } = section;
  for (const change of [
    { component: "ActionSection@2" },
    { title: " " },
    { refreshOnReturn: "yes" },
    { actions: [{ capability: "override" }] },
    { upload: { ...upload, requests: Array(33).fill(upload.requests[0]) } },
    {
      upload: { ...upload, requests: [upload.requests[0], upload.requests[0]] },
    },
    {
      upload: {
        ...upload,
        control: { ...upload.control, extensions: [".html"] },
      },
    },
    { upload: { ...upload, control: { ...upload.control, maxBytes: 262145 } } },
  ])
    assert.equal(
      actionSectionSchema.safeParse({ ...section, ...change }).success,
      false,
    );
});

test("workspace action placement is JSON-only, optional and bound to a supplied upload request", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "action-section-"));
  t.after(() => rmSync(dir, { force: true, recursive: true }));
  const build = fileURLToPath(
    new URL("../embed/build-workspace.mjs", import.meta.url),
  );
  const config = join(dir, "workspace.json");
  function bundle(ws) {
    writeFileSync(config, JSON.stringify(ws));
    execFileSync(process.execPath, [build, config, dir], { stdio: "pipe" });
    return ["app.js", "app.css"].map((file) => readFileSync(join(dir, file)));
  }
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
      tasks: [
        {
          application: "inventory",
          capability: "explain",
          inputOutput: "review",
          messageInput: "query",
          replyOutput: "answer",
          label: "Review invoice",
        },
      ],
    },
  };
  const baseline = bundle(invoice);
  assert.deepEqual(bundle(workspace), baseline);
  invoice.detail.afterSummary = {
    component: "ActionSection@1",
    title: "Invoice actions",
    empty: "All invoices reviewed.",
    refresh: "Refresh invoices",
  };
  assert.deepEqual(bundle(invoice), baseline);
  invoice.detail.afterSummary = section;
  assert.throws(() => bundle(invoice), /Invalid after-summary/);
  invoice.detail.submissionRequestOutput = "request";
  assert.deepEqual(bundle(invoice), baseline);
  invoice.detail.afterSummary = { ...section, upload: undefined };
  assert.throws(() => bundle(invoice), /Invalid after-summary/);
});

test("document actions use only configured, distinct revision inputs and a case section", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "document-actions-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const build = fileURLToPath(
    new URL("../embed/build-workspace.mjs", import.meta.url),
  );
  const file = join(dir, "workspace.json");
  const bundle = (value) => {
    writeFileSync(file, JSON.stringify(value));
    execFileSync(process.execPath, [build, file, dir], { stdio: "pipe" });
    return readFileSync(join(dir, "app.js"));
  };
  const legacy = structuredClone(workspace);
  delete legacy.documents.document.taskPlacement;
  assert.deepEqual(bundle(legacy), bundle(workspace));
  const bad = structuredClone(workspace);
  delete bad.detail.afterSummary;
  assert.throws(() => bundle(bad), /Invalid case document/);
  for (const change of [
    { taskPlacement: "elsewhere" },
    { revisionInput: "case_id" },
    { tasks: [] },
    { keyInput: "bad path" },
  ]) {
    const invalid = structuredClone(workspace);
    Object.assign(invalid.documents.document, change);
    assert.throws(() => bundle(invalid), /Invalid case document/);
  }
});
