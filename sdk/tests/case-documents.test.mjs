// Synthetic invoice reads exercise the shared browser module without a gateway.
import { test } from "node:test";
import assert from "node:assert/strict";
import { build } from "esbuild";
import { fileURLToPath } from "node:url";
const bundle = await build({
  entryPoints: [
    fileURLToPath(new URL("../embed/workspace-documents.tsx", import.meta.url)),
  ],
  bundle: true,
  write: false,
  format: "esm",
  platform: "browser",
  jsx: "automatic",
});
const { caseDocumentOffers } = await import(
  "data:text/javascript;base64," +
    Buffer.from(bundle.outputFiles[0].contents).toString("base64")
);
const route = {
  application: "ap",
  capability: "receipts",
  parentInput: "invoice",
  cursorInput: "cursor",
  rowsOutput: "rows",
  cursorOutput: "next",
  document: {
    application: "ap",
    capability: "evidence",
    parentInput: "invoice",
    keyInput: "receipt",
    revisionInput: "version",
    taskPlacement: "case",
    tasks: [
      {
        application: "finance",
        capability: "confirm",
        availableOutput: "confirm_due",
        label: "Check receipt",
      },
      {
        application: "finance",
        capability: "approve",
        availableOutput: "approval_due",
        label: "Approve",
      },
    ],
  },
};
const row = { document_id: "A", title: "Delivery note", revision: 2 };
const ok = (value) => ({
  status: "completed",
  output_json: JSON.stringify(value),
});
const page = (items, next = 0) => ok({ rows: JSON.stringify(items), next });
test("invoice offers bind the authorised revision and never execute on list read", async () => {
  const requests = [];
  const client = {
    invoke: async (r) => {
      requests.push([r.capability, r.input]);
      return r.capability === "receipts"
        ? page(
            [
              {
                ...row,
                invoice: "other",
                capability: "bypass",
                approval_due: true,
              },
            ],
            18,
          )
        : ok({ confirm_due: true, approval_due: false });
    },
  };
  const result = await caseDocumentOffers(
    client,
    route,
    "INV-2",
    10,
    new AbortController().signal,
  );
  assert.deepEqual(requests, [
    ["receipts", { invoice: "INV-2", cursor: 10 }],
    ["evidence", { invoice: "INV-2", receipt: "A", version: 2 }],
  ]);
  assert.deepEqual(result.offers, [
    {
      application: "finance",
      capability: "confirm",
      input: { invoice: "INV-2", receipt: "A", version: 2 },
      label: "Check receipt",
      summary: "Delivery note · Revision 2",
    },
  ]);
  assert.equal(result.missing, false);
  assert.equal(result.page.next, 18);
});
test("partial and malformed availability never count as a clear queue", async () => {
  for (const denied of [
    { status: "failed" },
    ok({ confirm_due: "true", approval_due: false }),
    ok({}),
  ]) {
    const client = {
      invoke: async (r) => (r.capability === "receipts" ? page([row]) : denied),
    };
    const result = await caseDocumentOffers(
      client,
      route,
      "INV-2",
      0,
      new AbortController().signal,
    );
    assert.equal(result.missing, true);
    assert.equal(result.offers.length, 0);
  }
});
test("aborted and non-advancing reads cannot supply actions", async () => {
  const controller = new AbortController();
  await assert.rejects(
    caseDocumentOffers(
      { invoke: async () => page([row], 2) },
      route,
      "INV-2",
      2,
      controller.signal,
    ),
    /Invalid document page/,
  );
  const client = {
    invoke: async () => {
      controller.abort();
      return page([row]);
    },
  };
  await assert.rejects(
    caseDocumentOffers(client, route, "INV-2", 0, controller.signal),
    { name: "AbortError" },
  );
});
