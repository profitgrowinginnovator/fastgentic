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

test("network incident form exposes only configured inputs and actions", async () => {
  const { FastgenticDynamicForm } = await import("@fastgentic/react");
  const spec = {
    component: "DynamicForm@1",
    title: "Incident handover",
    action: "save",
    submitLabel: "Save",
    fields: [
      { id: "resolution", label: "Resolution", type: "text", maxLength: 128 },
    ],
  };
  const draw = (spec, commands) =>
    renderToStaticMarkup(
      React.createElement(FastgenticDynamicForm, {
        spec,
        initial: { resolution: "<script>", credential: "private-field" },
        commands,
      }),
    );
  const html = draw(spec, { save: () => {} });
  assert.match(html, /&lt;script&gt;/);
  assert.doesNotMatch(html, /private-field/);
  assert.match(draw({ ...spec, action: "uninstalled" }, {}), /role="alert"/);
  assert.match(
    draw(
      { ...spec, fields: [...spec.fields, ...spec.fields] },
      { save: () => {} },
    ),
    /role="alert"/,
  );
});

test("incident milestones count only known reached stages", async () => {
  const { FastgenticMilestoneSummary } = await import("@fastgentic/react");
  const spec = {
    component: "MilestoneSummary@1",
    title: "Incident milestones",
    field: "stage",
    milestones: [
      { id: "triage", label: "Triage" },
      { id: "closed", label: "Closed" },
    ],
    exceptions: [{ id: "deferred", label: "Incident deferred" }],
  };
  const draw = (stage) =>
    renderToStaticMarkup(
      React.createElement(FastgenticMilestoneSummary, {
        spec,
        record: { stage },
      }),
    );
  assert.match(draw("triage"), /1 of 2 stages reached/);
  assert.match(draw("triage"), /Next stage · Closed/);
  assert.match(draw("closed"), /Final stage · Closed/);
  assert.match(draw("deferred"), /Incident deferred/);
  assert.doesNotMatch(draw("deferred"), /stages reached/);
  assert.match(draw("injected"), /role="alert"/);
});

test("generic invoice and incident inboxes bind only installed actions and bounded task references", async () => {
  const { FastgenticHumanTaskInbox } = await import("@fastgentic/react");
  const rows = [{ task: "case-2", revision: 1, action: "inspect" }];
  const draw = (title, tasks) =>
    renderToStaticMarkup(
      React.createElement(FastgenticHumanTaskInbox, {
        spec: {
          component: "HumanTaskInbox@1",
          title,
          taskLabel: title,
          empty: "No tasks",
          actions: [
            { id: "inspect", label: "Inspect case", status: "Assigned" },
          ],
        },
        tasks,
        commands: { inspect: () => {} },
      }),
    );
  for (const title of ["Invoice approvals", "Network incident queue"]) {
    assert.match(draw(title, rows), /Assigned · revision 1/);
    assert.match(draw(title, []), /No tasks/);
  }
  for (const tasks of [
    [...rows, ...rows],
    [{ ...rows[0], action: "grant" }],
    [{ ...rows[0], task: "../case" }],
  ])
    assert.match(draw("Inbox", tasks), /role="alert"/);
});

test("incident evidence accepts versioned identifiers, rejects resource URLs and renders findings as text", async () => {
  const { FastgenticEvidencePanel, FastgenticRiskAssessment } =
    await import("@fastgentic/react");
  const draw = (items) =>
    renderToStaticMarkup(
      React.createElement(FastgenticEvidencePanel, {
        spec: {
          component: "EvidencePanel@1",
          title: "Incident sources",
          empty: "No sources",
        },
        items,
        open: () => {},
      }),
    );
  assert.match(
    draw([{ id: "edge-guide", version: 2 }]),
    /edge-guide · version 2/,
  );
  for (const id of [
    "../guide",
    "https://example.invalid/guide",
    "javascript:alert(1)",
  ])
    assert.match(draw([{ id, version: 2 }]), /role="alert"/);
  const spec = {
    component: "RiskAssessment@1",
    title: "Incident assessment",
    findingLabel: "Observation",
    decisionLabel: "Recommendation",
    documentLabel: "Digest",
    executionLabel: "Run",
  };
  const row = {
    finding: "<script>alert(1)</script>",
    decision: "Hold",
    document: "0".repeat(64),
    execution: "incident-1",
  };
  const render = (record) =>
    renderToStaticMarkup(
      React.createElement(FastgenticRiskAssessment, { spec, record }),
    );
  assert.match(render(row), /&lt;script&gt;/);
  assert.match(
    render({ ...row, document: "http://example.invalid" }),
    /role="alert"/,
  );
});

test("quote comparisons bind only declared fields across increasing revisions", async () => {
  const { FastgenticOfferComparison } = await import("@fastgentic/react");
  const spec = {
    component: "OfferComparison@1",
    title: "Supplier quotes",
    acceptedLabel: "Approved",
    proposedLabel: "Pending",
    fields: [{ field: "charge", label: "Charge", format: "gbp-pence" }],
  };
  const render = (revision) =>
    renderToStaticMarkup(
      React.createElement(FastgenticOfferComparison, {
        spec,
        accepted: {
          revision: 2,
          values: { charge: 200, internal: "private-quote" },
        },
        proposed: { revision, values: { charge: 300 } },
      }),
    );
  assert.match(render(3), /£2.00/);
  assert.match(render(3), /£3.00/);
  assert.doesNotMatch(render(3), /private-quote/);
  assert.match(render(2), /Comparable revisions unavailable/);
});
test("incident notifications reject duplicate cursors and safely render untrusted text", async () => {
  const { FastgenticNotificationList } = await import("@fastgentic/react");
  const spec = {
    component: "NotificationList@1",
    title: "Incident notifications",
    empty: "No changes",
  };
  const render = (items) =>
    renderToStaticMarkup(
      React.createElement(FastgenticNotificationList, { spec, items }),
    );
  assert.match(render([]), /No changes/);
  const row = { sequence: 2, text: "Node <offline>" };
  assert.match(render([row]), /Node &lt;offline&gt;/);
  assert.match(render([row, row]), /Invalid notification list/);
  assert.match(
    render([{ ...row, url: "file:///etc/passwd" }]),
    /Invalid notification list/,
  );
});
test("invoice approval requires a reason and a locally installed decision", async () => {
  const { FastgenticApprovalPanel } = await import("@fastgentic/react");
  const spec = {
    component: "ApprovalPanel@1",
    label: "Invoice approval",
    noteLabel: "Reason",
    maxLength: 120,
    items: [{ action: "reject", label: "Return invoice" }],
  };
  const render = (commands) =>
    renderToStaticMarkup(
      React.createElement(FastgenticApprovalPanel, { spec, commands }),
    );
  assert.match(render({ reject() {} }), /Return invoice/);
  assert.match(render({ reject() {} }), /button[^>]*disabled/);
  assert.match(render({}), /Unsupported review actions/);
});
test("incident chat escapes model text, scopes actions and restricts execution states", async () => {
  const { FastgenticAgentChat, FastgenticExecutionStatus } =
    await import("@fastgentic/react");
  const spec = {
    component: "AgentChat@1",
    title: "Incident assistant",
    prompt: "Question",
    sendLabel: "Investigate",
    userLabel: "Operator",
    agentLabel: "Agent",
    maxLength: 90,
    action: "ask",
  };
  const messages = [
    { execution: "incident-7", question: "What failed?", answer: "<script>" },
  ];
  const show = (commands) =>
    renderToStaticMarkup(
      React.createElement(FastgenticAgentChat, { spec, messages, commands }),
    );
  assert.match(show({ ask() {} }), /&lt;script&gt;/);
  assert.match(show({}), /Unsupported conversation/);
  const render = (status) =>
    renderToStaticMarkup(
      React.createElement(FastgenticExecutionStatus, {
        spec: { component: "ExecutionStatus@1", title: "Execution" },
        record: { execution: "incident-7", revision: 4, status },
      }),
    );
  assert.match(render("waiting"), /waiting/);
  assert.match(render("trusted"), /unavailable/);
});
test("the external editor bridge rejects path and URL filenames and invalid digests", async () => {
  const { FastgenticDocumentEditor } = await import("@fastgentic/react");
  const spec = {
    component: "DocumentEditor@1",
    title: "Invoice editor",
    retrieveLabel: "Retrieve invoice",
    uploadLabel: "Reviewed invoice",
    submitLabel: "Attach",
    downloadLabel: "Open verified invoice",
    filename: "invoice.docx",
    maxBytes: 8192,
  };
  const render = (filename, original) =>
    renderToStaticMarkup(
      React.createElement(FastgenticDocumentEditor, {
        spec: { ...spec, filename },
        original,
        retrieve() {},
        select() {},
        submit() {},
        selected: false,
      }),
    );
  assert.match(render("invoice.docx", "a".repeat(64)), /Retrieve invoice/);
  for (const file of [
    "..\/invoice.docx",
    "https://example.com/a.docx",
    "invoice.cmd",
  ])
    assert.match(render(file, "a".repeat(64)), /Invalid editor reference/);
  assert.match(render("invoice.docx", "unknown"), /Invalid editor reference/);
});
test("network incident audit enforces ordered revisions and status codes", async () => {
  const { FastgenticAuditTimeline, FastgenticStatusSummary } =
    await import("@fastgentic/react");
  const row = { revision: 1, event: "Reviewed", note: "<private>" };
  const spec = {
    component: "AuditTimeline@1",
    title: "Incident history",
    empty: "No changes",
    revisionLabel: "Revision",
  };
  const render = (items) =>
    renderToStaticMarkup(
      React.createElement(FastgenticAuditTimeline, { spec, items }),
    );
  assert.match(render([row]), /&lt;private&gt;/);
  assert.match(render([row, row]), /Invalid audit history/);
  const status = (value) =>
    renderToStaticMarkup(
      React.createElement(FastgenticStatusSummary, {
        spec: {
          component: "StatusSummary@1",
          title: "Incident",
          states: [{ id: "active", label: "Under investigation" }],
        },
        value,
      }),
    );
  assert.match(status("active"), /Under investigation/);
  assert.match(status("unknown"), /Unknown status/);
});

test("only a unique signed row with an offered task can open a record", async () => {
  const { FastgenticSignedPresentation } = await import("@fastgentic/react");
  const table = (id) => ({
    type: "RecordTable",
    props: {
      title: "Parts",
      headers: ["Code"],
      rows: [{ id, cells: ["F-18"] }],
    },
  });
  const spec = {
    catalogue: "fastgentic.presentation@1",
    root: "root",
    elements: {
      root: { type: "Stack", props: {}, children: ["a","b"] },
      a: table("available"),
      b: table("restricted"),
    },
  };
  const render = (rowNavigation) =>
    renderToStaticMarkup(React.createElement(FastgenticSignedPresentation, { spec, rowNavigation }));
  const offers = new Map([["available", { label: "Bracket", open: assert.fail }]]);
  assert.doesNotMatch(render(), /fg-open-record/);
  assert.equal(render(offers).match(/fg-open-record/g)?.length, 1);
  spec.elements.b = table("available");
  assert.doesNotMatch(render(offers), /fg-open-record/);
});

test("inline controls require a matching signed record label", async () => {
  const { FastgenticSignedPresentation } = await import("@fastgentic/react");
  const spec = {
    catalogue: "fastgentic.presentation@1", root: "table",
    elements: { table: {
      type: "RecordTable",
      props: { title: "Parts", headers: ["Code", "Part"],
        rows: [{id: "part", cells: ["F-18", "Bracket"]}] },
    }},
  };
  const render = (label) => renderToStaticMarkup(React.createElement(
    FastgenticSignedPresentation,
    {spec, rowNavigation: new Map([["part", {label, open: assert.fail, actions: "Inspect"}]])},
  ));
  assert.doesNotMatch(render("Flange"), /fg-open-record|Actions for/);
  assert.match(render("Bracket"), /Actions for Bracket/);
});
