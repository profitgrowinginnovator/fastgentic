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
