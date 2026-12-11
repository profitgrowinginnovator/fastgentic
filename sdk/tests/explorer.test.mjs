import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import {
  FastgenticExecutionGraph,
  FastgenticMetricsSummary,
  FastgenticProtocolInspector,
} from "@fastgentic/react";
const show = (component, type, value) =>
  renderToStaticMarkup(
    React.createElement(component, {
      spec: { component: type, title: "Inspector" },
      value,
    }),
  );
const node = (id) => ({
  id,
  parent: null,
  trace: "trace",
  application_digest: "a".repeat(64),
  route: "review",
  contract: "review@1",
  capability: "review",
  status: "waiting",
  revision: 2,
  attempt: 1,
  checkpoint_present: true,
  deadline: null,
  subscription: "human",
  event_cursor: 3,
});
test("invoice and network share authorised graph presentation without fabricated metrics", () => {
  for (const id of ["invoice", "network"])
    assert.match(
      show(FastgenticExecutionGraph, "ExecutionGraph@1", [node(id)]),
      /Persisted execution relationships/,
    );
  assert.match(
    show(FastgenticMetricsSummary, "MetricsSummary@1", [
      {
        name: "Model cost",
        unit: "GBP",
        value: null,
        samples: 0,
        source: "persisted",
      },
    ]),
    /Unavailable/,
  );
  assert.match(
    show(FastgenticProtocolInspector, "ProtocolInspector@1", []),
    /No authorised protocol traffic/,
  );
});
test("duplicate executions, privileged fields and unsupported protocol types fail closed", () => {
  for (const value of [
    [node("a"), node("a")],
    [{ ...node("a"), input_json: "private" }],
  ])
    assert.match(
      show(FastgenticExecutionGraph, "ExecutionGraph@1", value),
      /Invalid execution graph/,
    );
  assert.match(
    show(FastgenticProtocolInspector, "ProtocolInspector@1", [
      { protocol: "shell" },
    ]),
    /Invalid protocol/,
  );
  assert.match(
    show(FastgenticExecutionGraph, "ExecutionGraph@1", [node("<script>")]),
    /&lt;script&gt;/,
  );
});
