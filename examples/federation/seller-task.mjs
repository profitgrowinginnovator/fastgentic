import { randomBytes } from "node:crypto";
import { join } from "node:path";
import { read, write, sha } from "../travel/runtime.mjs";
import { recordInstaller } from "../house-buying/portal/record-installer.mjs";
import { provisionConnection } from "./seller-inbox.mjs";

export const authorisedTaskResponse = `SELECT o.case_id,o.subject,o.review_task,o.revision,o.evidence,o.response_id,o.reason
       FROM seller_response_outbox o JOIN question q USING(case_id,subject,review_task,revision,evidence,reason)
       WHERE o.case_id=?1 AND o.subject=?2 AND o.review_task=?3 AND q.status='authorised'`;

export const sellerTaskAddress = "127.0.0.1:49544";
const target = "track_enquiry";
const submission = "enquiry_task";
const keys = ["case_id", "subject", "review_task"];
const input = [...keys, "question_text", "deadline"];
const result = [...keys, "revision", "evidence", "response_id", "reason"];
const map = (names) => Object.fromEntries(names.map((name) => [name, name]));
const types = Object.fromEntries(
  [...new Set([...input, ...result, "signal"])].map((k) => [
    k,
    ["revision", "deadline"].includes(k) ? "integer" : "text",
  ]),
);
const call = (route, inputs, outputs) => ({
  op: "call",
  target: route,
  contract: "sellerfirm." + route + "@1",
  input: map(inputs),
  output: map(outputs),
});
export const taskGrants = [
  "fs:sql",
  "invoke:sql",
  "invoke:raise_enquiry",
  "sql:plan_48b048dffe063672eef98af427b6b4b4ac4ddeb50bb657ed",
  "sql:view_48c10daba591c475542d61c98164c3fdc28fb3f841adf345",
  "invoke:task_response",
  "sql:task_response_read",
].sort();

export function installSellerTask(stage, app, records) {
  recordInstaller(
    stage,
    records,
    "seller_response_outbox",
    "response_id",
    types,
  )("task_response", keys, result, [["read", authorisedTaskResponse]]);
  app.capabilities[target] = {
    kind: "fastgentic.flow@1",
    permissions: taskGrants,
    config: {
      fields: types,
      inputs: input,
      steps: [
        call("raise_enquiry", input, []),
        {
          op: "human_choice",
          assignee: "seller_notifier",
          subscription: "authorised_response",
          choices: ["ready"],
          into: "signal",
          timeout_ms: 3600000,
        },
        call(
          "task_response",
          keys,
          result.filter((k) => !keys.includes(k)),
        ),
      ],
      outputs: map(result),
    },
  };
  app.exports[target] = { protocols: [] };
}

export function configureTaskListener(work, firm, inbox, identities) {
  const tenant = inbox.identity.tenant;
  const peer = "buyer-firm";
  const roles = [
    [submission, ["invoke:" + target, ...taskGrants], null],
    [
      "enquiry_status_peer",
      ["execution:observe-own", "fs:history"],
      "fs:history",
    ],
    [
      "enquiry_cancel_peer",
      ["control-children:" + submission, "cancel:" + target, "fs:task-control"],
      "fs:task-control",
    ],
  ];
  for (const [route, operations, scope] of roles) {
    const token = randomBytes(32).toString("hex");
    const grants = [
      "tcp:listen:" + sellerTaskAddress,
      "http:token-sha256:" + sha(token),
      "delegate:" + target,
      ...operations,
    ];
    identities[route] = {
      tenant,
      actor: peer,
      scopes: ["invoke:" + route, ...grants],
    };
    inbox.infrastructure.routes[route] = {
      capability: "a2a",
      contract: "adapter.a2a@1",
      max_grants: grants,
      files: scope
        ? [
            {
              scope,
              path: join(firm, "state"),
              guest_path: "/data",
              read_only: scope === "fs:history",
            },
          ]
        : [],
    };
    provisionConnection(join(work, route + ".json"), {
      origin: "http://" + sellerTaskAddress,
      recipient: tenant,
      token,
    });
  }
  identities.seller_notifier = {
    tenant,
    actor: "seller_notifier",
    scopes: ["deliver:authorised_response"],
  };
}

// The observer/control listener must not open the same state mount as a second
// execution-store owner. Its signed route grants access to the child projection.
export function configureTaskViews(firm) {
  const deployment = read(join(firm, "deployment.json"));
  for (const route of ["enquiry_status_peer", "enquiry_cancel_peer"]) {
    write(join(firm, route + ".deployment.json"), {
      identities: { [route]: deployment.identities[route] },
      routes: { [route]: deployment.routes[route] },
      execution_limits: deployment.execution_limits,
      resource_policy: deployment.resource_policy,
      trust_roots: deployment.trust_roots,
    });
    delete deployment.routes[route];
    delete deployment.identities[route];
  }
  write(join(firm, "deployment.json"), deployment);
}
