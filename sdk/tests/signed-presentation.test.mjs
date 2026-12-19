import assert from "node:assert/strict";
import { test } from "node:test";
import { updateSignedPresentation } from "@fastgentic/react";

const original = {
  root: "invoice",
  elements: {
    invoice: {
      type: "RecordDetail",
      props: {
        title: "Invoice review",
        rows: [{ label: "Status", value: "Waiting" }],
      },
      children: ["summary"],
    },
    summary: { type: "Answer", props: { text: "Approval required" } },
  },
};

test("a bounded patch changes signed presentation values without mutating the base", () => {
  const updated = updateSignedPresentation(original, [
    {
      op: "replace",
      path: "/elements/invoice/props/rows/0/value",
      value: "Approved",
    },
    {
      op: "replace",
      path: "/elements/summary/props/text",
      value: "Decision recorded",
    },
  ]);
  assert.equal(updated.elements.invoice.props.rows[0].value, "Approved");
  assert.equal(updated.elements.summary.props.text, "Decision recorded");
  assert.equal(original.elements.invoice.props.rows[0].value, "Waiting");
});

test("malformed patches and unsupported signed presentation structures fail closed", () => {
  for (const [path, value] of [
    ["/elements/__proto__/props/text", "x"],
    ["/elements/invoice/props/rows/9/value", "x"],
    ["/elements/invoice/children", "summary"],
    ["/elements/invoice/on", "approve"],
    ["/elements/summary/props/text", { html: "<script>" }],
    ["/elements/summary/props/text", "x".repeat(2001)],
  ]) {
    assert.equal(
      updateSignedPresentation(original, [{ op: "replace", path, value }]),
      null,
    );
  }
  const cycle = structuredClone(original);
  cycle.elements.summary.children = ["invoice"];
  assert.equal(updateSignedPresentation(cycle), null);
  const unknown = structuredClone(original);
  unknown.elements.summary.type = "Answer@999";
  assert.equal(updateSignedPresentation(unknown), null);
});

test("malformed presentation inputs and action paths cannot cross the catalogue boundary", () => {
  let seed = 0x5f3759df;
  const values = [null, false, {}, [], 17, "replace", "__proto__", "constructor"];
  const tokens = ["..", "~1", "~0", "on", "children", "0", "value", "props", "action"];
  for (let index = 0; index < 128; index++) {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    const path = `/elements/invoice/${tokens[seed % tokens.length]}/${seed >>> 16}`;
    const value = values[(seed >>> 8) % values.length];
    assert.equal(updateSignedPresentation(original, [{ op: "replace", path, value }]), null);
  }
  const tooLarge = structuredClone(original);
  tooLarge.elements.invoice.props.rows = Array.from({ length: 32 }, () => ({
    label: "Row", value: "世".repeat(1000),
  }));
  assert.equal(updateSignedPresentation(tooLarge), null);
});

test("mixed catalogue nodes share the signed validator and render as one tree", async () => {
  const { createElement } = await import("react");
  const { renderToStaticMarkup } = await import("react-dom/server");
  const { FastgenticSignedPresentation } = await import("@fastgentic/react");
  const { updateSignedPresentation: shared } = await import("@fastgentic/react/presentation-contract");
  const spec = {
    root: "layout",
    elements: {
      layout: { type: "Grid", props: { columns: 2 }, children: ["card", "table"] },
      card: { type: "Card", props: { title: "Delivery" }, children: ["status"] },
      status: { type: "StatusBadge", props: { label: "Awaiting review", tone: "warning" } },
      table: { type: "RecordTable", props: {
        title: "Checklist", headers: ["Item", "Status"],
        rows: [{ id: "contract", cells: ["Contract", "Available"] }],
      } },
    },
  };
  assert.equal(shared, updateSignedPresentation);
  const markup = renderToStaticMarkup(createElement(FastgenticSignedPresentation, { spec, theme: "dark" }));
  assert.match(markup, /data-theme="dark"/);
  assert.match(markup, /<h2>Delivery<\/h2>/);
  assert.match(markup, /<caption>Checklist<\/caption>/);
  const updated = shared(spec, [{
    op: "replace", path: "/elements/table/props/rows/0/cells/1", value: "Verified",
  }]);
  assert.equal(updated.elements.table.props.rows[0].cells[1], "Verified");
  assert.deepEqual(updated.elements.card, spec.elements.card);
  assert.equal(spec.elements.table.props.rows[0].cells[1], "Available");
  assert.equal(shared({ ...spec, catalogue: "fastgentic.presentation@2" }), null);
  assert.equal(shared({ ...spec, theme: { accent: "url(https://example.invalid)" } }), null);
  const invalid = structuredClone(spec);
  invalid.elements.table.props.rows[0].cells.pop();
  assert.equal(shared(invalid), null);
  invalid.elements.table.props.rows[0].cells.push("Available");
  invalid.elements.status.children = ["table"];
  assert.equal(shared(invalid), null);
});

test("signed analytics render their source values with a text alternative", async () => {
  const { createElement } = await import("react");
  const { renderToStaticMarkup } = await import("react-dom/server");
  const { FastgenticSignedPresentation } = await import("@fastgentic/react");
  const spec = {
    root: "cards",
    elements: {
      cards: { type: "Stack", props: {}, children: ["metric", "chart", "feedback"] },
      metric: { type: "KPI", props: { label: "Open items", value: "2" } },
      chart: { type: "BarChart", props: { title: "Cases", unit: "items", series: [{ label: "Open", value: 0.0004 }] } },
      feedback: { type: "PresentationState", props: { kind: "reconnecting", title: "Reconnecting" } },
    },
  };
  const html = renderToStaticMarkup(createElement(FastgenticSignedPresentation, { spec }));
  assert.match(html, /<figcaption>Cases<\/figcaption>/);
  assert.match(html, />Open<\/span>/);
  assert.match(html, />0\.0004 items<\/span>/);
  assert.match(html, /aria-hidden="true"/);
  assert.match(html, /role="status"><strong>Reconnecting/);
  for (const value of [-1, Infinity, 1_000_000_001]) {
    const invalid = structuredClone(spec);
    invalid.elements.chart.props.series[0].value = value;
    assert.equal(updateSignedPresentation(invalid), null);
  }
});

test("action placement uses only gateway offers and rejects mismatched bindings", async () => {
  const { createElement } = await import("react");
  const { renderToStaticMarkup } = await import("react-dom/server");
  const { FastgenticSignedPresentation } = await import("@fastgentic/react");
  const spec = {
    root: "card",
    elements: {
      card: { type: "Card", props: { title: "Review" }, children: ["approve"] },
      approve: { type: "ActionButton", props: { actionId: "approve", confirmation: "I reviewed the evidence" }, on: { press: { action: "approve" } } },
    },
  };
  const onAction = async () => {};
  const render = (actions) => renderToStaticMarkup(createElement(FastgenticSignedPresentation, { spec, actions, onAction }));
  const offer = { id: "approve", label: "Approve", reference: "a".repeat(64) };
  assert.doesNotMatch(render([]), /<button/);
  assert.match(render([offer]), /<section[^>]*>.*<button[^>]*>Approve<\/button><\/form><\/section>/);
  assert.doesNotMatch(render([offer]), new RegExp(offer.reference));
  assert.doesNotMatch(render([offer, { ...offer, reference: "b".repeat(64) }]), /<button/);
  assert.doesNotMatch(render([{ ...offer, id: "unplaced" }]), /<button/);
  assert.doesNotMatch(render([offer, { ...offer, id: "different" }]), /<button/);
  Object.assign(spec.elements.approve.props, { emphasis: "secondary", disclosure: "Review decision" });
  assert.doesNotMatch(render([]), /<summary/);
  assert.match(render([offer]), /<details[^>]*><summary>Review decision<\/summary>/);
  assert.match(render([offer]), /data-emphasis="secondary"/);
  assert.doesNotMatch(render([offer]), /<details[^>]*\sopen[\s=>]/);
  const invalidEmphasis = structuredClone(spec);
  invalidEmphasis.elements.approve.props.emphasis = "custom";
  assert.equal(updateSignedPresentation(invalidEmphasis), null);
  const mismatched = structuredClone(spec);
  mismatched.elements.approve.on.press.action = "reject";
  assert.equal(updateSignedPresentation(mismatched), null);
});

test("sourced catalogue nodes accept only bounded slots with no actions or children", () => {
  for (const type of [
    "DocumentViewer", "DocumentComparison", "DocumentVersionHistory", "ProcessTimeline",
    "RiskAssessment", "ExecutionGraph", "TraceTimeline", "ArtifactInspector",
    "ProtocolInspector", "MetricsSummary",
  ]) {
    const node = { type, props: { title: "Authorized data", source: "workspace_slot" } };
    const spec = current => ({ root: "entry", elements: { entry: current } });
    assert.ok(updateSignedPresentation(spec(node)), type);
    assert.equal(updateSignedPresentation(spec({ ...node, on: { press: { action: "approve" } } })), null);
    assert.equal(updateSignedPresentation(spec({ ...node, children: ["entry"] })), null);
    for (const source of ["constructor", "/tmp/document", "https://example.invalid/file"]) {
      assert.equal(updateSignedPresentation(spec({ ...node, props: { ...node.props, source } })), null);
    }
  }
});

test("a sourced view renders only its authorized, matching slot as text", async () => {
  const { createElement } = await import("react");
  const { renderToStaticMarkup } = await import("react-dom/server");
  const { FastgenticSignedPresentation } = await import("@fastgentic/react");
  const spec = {
    root: "review",
    elements: { review: { type: "DocumentViewer", props: { title: "Review document", source: "notes" } } },
  };
  const render = sources => renderToStaticMarkup(createElement(FastgenticSignedPresentation, { spec, sources }));
  const mismatched = new Map([["notes", { kind: "RiskAssessment", data: { record: "private-risk" } }]]);
  const anotherView = new Map([["other", { kind: "DocumentViewer", data: { text: "private-document" } }]]);
  for (const sources of [undefined, mismatched, anotherView]) {
    const html = render(sources);
    assert.match(html, /Review document unavailable/);
    assert.doesNotMatch(html, /private-risk|private-document/);
  }
  for (const tag of ["script", "ScRiPt type=module"]) {
    const text = "<" + tag + ">example</script>";
    const valid = new Map([["notes", { kind: "DocumentViewer", data: { text } }]]);
    const html = render(valid);
    assert.ok(html.includes("&lt;" + tag + "&gt;example&lt;/script&gt;"));
    assert.doesNotMatch(html, /<script\b/i);
  }
});
