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
