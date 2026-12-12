// The PR-09 signed workforce provider owns assignment, eligibility and claim history.
import { mkdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { root, assets } from "../../travel/runtime.mjs";
export const claimRoutes = {
  gift_inbox: ["workforce:list"],
  gift_claim: ["workforce:claim", "workforce:human"],
  gift_offer: ["workforce:offer:FG-CONV-001"],
};
export function fundingInfrastructure(dir, tenant) {
  const data = join(dir, "workforce");
  mkdirSync(data, { mode: 0o700 });
  const db = new DatabaseSync(join(data, "workforce.db"));
  try {
    db.exec(
      readFileSync(
        join(root, "components/providers/sqlite/workforce/schema.sql"),
        "utf8",
      ),
    );
    db.prepare("INSERT INTO worker VALUES(?,?,?,1,1)").run(
      tenant,
      "buyer-conveyancer",
      tenant,
    );
    db.prepare("INSERT INTO qualification VALUES(?,?,?,?)").run(
      tenant,
      "buyer-conveyancer",
      "EW",
      "gift-review",
    );
    db.prepare("INSERT INTO clearance VALUES(?,?,?)").run(
      tenant,
      "buyer-conveyancer",
      "FG-CONV-001",
    );
    db.exec(
      "CREATE UNIQUE INDEX one_gift_assignment ON offer(tenant,case_id) WHERE skill='gift-review'",
    );
  } finally {
    db.close();
  }
  return {
    source: join(assets, "pr-09/audited-profile"),
    routes: {
      workforce: {
        capability: "workforce",
        contract: "workforce.claim@1",
        max_grants: [
          "fs:workforce",
          ...Object.values(claimRoutes).flat(),
        ].sort(),
        files: [
          {
            scope: "fs:workforce",
            path: data,
            guest_path: "/data",
            read_only: false,
          },
        ],
      },
    },
  };
}
export function giftFlow(store, link, fixtureHex) {
  const keys = ["case_id", "revision", "data_hex"];
  const same = (names) => Object.fromEntries(names.map((k) => [k, k]));
  const constants = {
    op: "offer",
    firm: "willow-buyer-firm",
    jurisdiction: "EW",
    skill: "gift-review",
  };
  return {
    kind: "fastgentic.flow@1",
    permissions: [
      ...new Set([
        ...store.permissions,
        ...link.permissions,
        "invoke:link_gift_task",
        "invoke:store_gift",
        "invoke:workforce",
        "fs:workforce",
        ...claimRoutes.gift_offer,
      ]),
    ].sort(),
    config: {
      fields: {
        case_id: "text",
        revision: "integer",
        data_hex: "text",
        digest: "text",
        task: "text",
        deadline: "integer",
        ...Object.fromEntries(
          Object.entries(constants).map(([k, v]) => [
            k,
            typeof v === "number" ? "integer" : "text",
          ]),
        ),
      },
      inputs: keys,
      steps: [
        {
          op: "branch",
          field: "data_hex",
          equals: fixtureHex,
          yes: [],
          no: [{ op: "reject" }],
        },
        {
          op: "call",
          target: "store_gift",
          contract: "buyerfunding.store_gift@1",
          input: same(keys),
          output: { digest: "digest", task: "task", deadline: "deadline" },
        },
        {
          op: "branch",
          field: "task",
          equals: "",
          yes: [
            ...Object.entries(constants).map(([into, value]) => ({
              op: "set",
              into,
              value,
            })),
            {
              op: "call",
              target: "workforce",
              contract: "workforce.claim@1",
              input: {
                ...same(["case_id", "deadline", ...Object.keys(constants)]),
                original: "digest",
              },
              output: { task: "task" },
            },
            {
              op: "call",
              target: "link_gift_task",
              contract: "buyerfunding.link_gift_task@1",
              input: same(["case_id", "revision", "task"]),
              output: {},
            },
          ],
          no: [],
        },
      ],
      outputs: same(["case_id", "revision", "digest", "task"]),
    },
  };
}
