import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { FastgenticRecordDetail, recordDetailSchema } from "@fastgentic/react";
const show = (spec, record) =>
  renderToStaticMarkup(
    React.createElement(FastgenticRecordDetail, { spec, record }),
  );
const invoice = {
  component: "RecordDetail@1",
  title: "Invoice",
  fields: [{ field: "total", label: "Invoice total", format: "gbp-pence" }],
};
const network = {
  component: "RecordDetail@1",
  title: "Incident",
  fields: [{ field: "node", label: "Affected node", format: "text" }],
};
test("the same catalogue renders invoice and network fields without disclosing other record values", () => {
  assert.match(show(invoice, { total: 640013 }), /£6,400.13/);
  const html = show(network, { node: "<test>", secret: "private-fixture" });
  assert.match(html, /&lt;test&gt;/);
  assert.doesNotMatch(html, /private-fixture/);
});
test("unsupported types, remote references, duplicate fields and malformed amounts fail closed", () => {
  for (const spec of [
    { ...invoice, component: "RecordDetail@2" },
    { ...invoice, src: "https://example.invalid" },
    { ...invoice, fields: [...invoice.fields, ...invoice.fields] },
  ])
    assert.equal(recordDetailSchema.safeParse(spec).success, false);
  assert.match(show(invoice, { total: 42.5 }), /Invalid record field/);
  assert.match(show(network, {}), /Record field unavailable/);
});

test("invoice and incident tasks share a versioned allowlisted action presentation", async () => {
  const { FastgenticTaskActions } = await import("@fastgentic/react");
  const render = (spec, commands, busy = false) =>
    renderToStaticMarkup(
      React.createElement(FastgenticTaskActions, { spec, commands, busy }),
    );
  const actions = (action, label) => ({
    component: "TaskActions@1",
    label: "Available actions",
    items: [{ action, label }],
  });
  const invoice = actions("approve", "Approve invoice");
  const network = actions("acknowledge", "Acknowledge <incident>");
  assert.match(render(invoice, { approve() {} }), /Approve invoice/);
  assert.match(render(network, { acknowledge() {} }, true), /disabled/);
  assert.match(
    render(network, { acknowledge() {} }),
    /Acknowledge &lt;incident&gt;/,
  );
  for (const spec of [
    actions("constructor", "Inherited"),
    { ...invoice, component: "TaskActions@2" },
    { ...invoice, href: "https://untrusted.invalid" },
    { ...invoice, items: [...invoice.items, ...invoice.items] },
    actions("wire_money", "Unbound"),
  ])
    assert.match(render(spec, { approve() {} }), /Unsupported task action/);
});

test("maintenance scheduling binds only authorised fields and locks an agreed date", async () => {
  const { FastgenticDateNegotiator } = await import("@fastgentic/react");
  const spec = {
    component: "DateNegotiator@1",
    title: "Maintenance dates",
    proposals: [
      { field: "operator", label: "Operator" },
      { field: "customer", label: "Customer" },
    ],
    agreedField: "scheduled",
    awaiting: "Awaiting consent",
    agreed: "Scheduled for day",
    missing: "Pending",
    dayLabel: "Day",
    inputLabel: "Suggested day",
    submitLabel: "Suggest date",
  };
  const record = {
    operator: 2,
    customer: 0,
    scheduled: 0,
    private: "internal evidence",
  };
  const render = (s, r, onSuggest) =>
    renderToStaticMarkup(
      React.createElement(FastgenticDateNegotiator, {
        spec: s,
        record: r,
        onSuggest,
      }),
    );
  assert.match(
    render(spec, record, () => {}),
    /Suggest date/,
  );
  assert.doesNotMatch(render(spec, record), /Suggest date|internal evidence/);
  assert.doesNotMatch(
    render(spec, { ...record, scheduled: 2 }, () => {}),
    /<form/,
  );
  assert.match(
    render(spec, { ...record, scheduled: -1 }),
    /Invalid date record/,
  );
  assert.match(
    render({ ...spec, component: "DateNegotiator@2" }, record),
    /Unsupported date presentation/,
  );
});

test("published presentation schemas identify their version and reject unknown properties", async () => {
  const { presentationSchemas } = await import("@fastgentic/react/schemas");
  for (const [id, schema] of Object.entries(presentationSchemas)) {
    assert.equal(schema.properties.component.const, id);
    assert.equal(schema.additionalProperties, false);
    assert.ok(schema.required.includes("component"));
  }
});

test("invoice progress uses the same process timeline and falls back for a stopped process", async () => {
  const { FastgenticProcessTimeline } = await import("@fastgentic/react");
  const spec = {
    component: "ProcessTimeline@1",
    title: "Invoice progress",
    field: "phase",
    milestones: [
      { id: "received", label: "Received" },
      { id: "approved", label: "Approved" },
    ],
    exceptions: [{ id: "void", label: "Invoice voided" }],
  };
  const render = (phase) =>
    renderToStaticMarkup(
      React.createElement(FastgenticProcessTimeline, {
        spec,
        record: { phase },
      }),
    );
  assert.match(render("approved"), /aria-current="step"><span>Approved/);
  assert.match(render("approved"), /Reached/);
  assert.match(render("void"), /Invoice voided/);
  assert.match(render("invented"), /Unknown process stage/);
});

test("the generic table renders only bound incident fields and rejects duplicate row identities", async () => {
  const { FastgenticRecordTable } = await import("@fastgentic/react");
  const spec = {
    component: "RecordTable@1",
    title: "Incidents",
    key: "id",
    columns: [{ field: "node", label: "Node", format: "text" }],
  };
  const row = { id: "evt-1", node: "<router>", private: "hidden-token" };
  const render = (records) =>
    renderToStaticMarkup(
      React.createElement(FastgenticRecordTable, { spec, records }),
    );
  assert.match(render([row]), /&lt;router&gt;/);
  assert.doesNotMatch(render([row]), /hidden-token/);
  assert.match(render([row, row]), /Invalid table row/);
  assert.match(render([]), /No matching records/);
});

test("document viewers escape supplied text and reject unauthenticated archive references", async () => {
  const {
    FastgenticDocumentComparison,
    FastgenticDocumentViewer,
    readTrackedChanges,
  } = await import("@fastgentic/react");
  const s = (component) => ({ component, title: "Incident attachment" });
  const render = (c, props) =>
    renderToStaticMarkup(React.createElement(c, props));
  assert.match(
    render(FastgenticDocumentComparison, {
      spec: s("DocumentComparison@1"),
      edits: [{ kind: "inserted", text: "<new>" }],
    }),
    /<ins>&lt;new&gt;<\/ins>/,
  );
  assert.match(
    render(FastgenticDocumentViewer, {
      spec: s("DocumentViewer@1"),
      text: "<script>",
    }),
    /&lt;script&gt;/,
  );
  await assert.rejects(
    readTrackedChanges(new Uint8Array(9000), "0".repeat(64)),
    /Invalid document reference/,
  );
  await assert.rejects(
    readTrackedChanges(new Uint8Array([5]), "0".repeat(64)),
    /digest mismatch/,
  );
});

test("invoice breakdown binds only declared minor units and preserves signed amounts", async () => {
  const { FastgenticFinancialBreakdown } = await import("@fastgentic/react");
  const draw = (amount, currency = "GBP") =>
    renderToStaticMarkup(
      React.createElement(FastgenticFinancialBreakdown, {
        spec: {
          component: "FinancialBreakdown@1",
          title: "Invoice adjustments",
          currency,
          lines: [{ field: "credit", label: "Credit" }],
        },
        record: { credit: amount, secret: "private-ledger-entry" },
      }),
    );
  assert.match(draw(-1), /-£0.01/);
  assert.match(draw(Number.MAX_SAFE_INTEGER), /90,071,992,547,409.91/);
  assert.match(draw(91, "JPY"), /91<\/dd>/);
  assert.doesNotMatch(draw(42), /private-ledger-entry/);
  assert.match(draw(0.5), /role="alert"/);
});

test("invoice upload controls declare bounded types, an accessible label and a disabled state", async () => {
  const { FastgenticFileUpload } = await import("@fastgentic/react");
  const spec = {
    component: "FileUpload@1",
    label: "Invoice receipt",
    extensions: [".pdf"],
    maxBytes: 4096,
  };
  const draw = (spec) =>
    renderToStaticMarkup(
      React.createElement(FastgenticFileUpload, {
        spec,
        disabled: true,
        onSelect: () => {},
      }),
    );
  assert.match(
    draw(spec),
    /<label>Invoice receipt<input[^>]+type="file"[^>]+accept="\.pdf"[^>]+disabled/,
  );
  for (const bad of [
    { extensions: ["*"] },
    { maxBytes: 0 },
    { component: "FileUpload@2" },
    { url: "https://example.invalid" },
  ])
    assert.match(draw({ ...spec, ...bad }), /role="alert"/);
});
