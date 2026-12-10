import { DatabaseSync } from "node:sqlite";
import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, rmSync, readFileSync, cpSync } from "node:fs";
import { join, resolve } from "node:path";
import { issueCredentials } from "../portal/credentials.mjs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";

import { services } from "../../services.mjs";
import {
  native,
  assets,
  release,
  read,
  write,
  sha,
} from "../../travel/runtime.mjs";
import { startAdviceModels, adviceAddress } from "./model.mjs";
process.umask(0o077);
const portal = process.argv[2] === "--prepare-portal";
if (
  portal &&
  (!process.argv[3] || !["buyer-firm", "seller-firm"].includes(process.argv[4]))
)
  throw Error(
    "Usage: node advice-check.mjs --prepare-portal NEW_DIRECTORY buyer-firm|seller-firm",
  );
const receipts = {};
let prepared = false;
const local = services(),
  work = portal
    ? resolve(process.argv[3])
    : mkdtempSync(join(tmpdir(), "fg-firm-advice-")),
  source = fileURLToPath(new URL("./", import.meta.url)),
  built = join(assets, "pr-17/advisory"),
  tcp = "tcp:connect:" + adviceAddress;
if (portal) mkdirSync(work, { mode: 0o700 });
try {
  await startAdviceModels(local);
  const firms = portal
    ? [process.argv[4]]
    : process.argv[3]
      ? [process.argv[3]]
      : ["buyer-firm", "seller-firm"];
  if (
    firms.some((f) => !["buyer-firm", "seller-firm", "warehouse"].includes(f))
  )
    throw Error("Unknown firm");
  for (const firm of firms) {
    const fixture =
      firm === "warehouse"
        ? fileURLToPath(new URL("../../parallel/advice/", import.meta.url))
        : source;
    const def = read(join(fixture, firm + ".json")),
      caseId = Object.values(def.capabilities)[0].config.case_id,
      project = join(work, firm),
      index = join(project, "index");
    await native("fastgentic", ["init", project]);
    mkdirSync(index);
    const registry = join(project, "registry");
    cpSync(join(built, "registry"), registry, { recursive: true });
    const all = [
        ...new Set(
          Object.values(def.capabilities).flatMap((c) => c.permissions),
        ),
      ].sort(),
      file = join(registry, "advisory.extension.json");
    write(file, { ...read(file), permissions: all });
    write(join(project, "application.json"), def);
    write(join(project, "fastgentic.json"), {
      ...read(join(project, "fastgentic.json")),
      registry,
    });
    await native(
      "fastgentic",
      ["build", "application.json", "-o", "application.wasm"],
      { cwd: project },
    );
    const make = (actor, scopes) => ({ actor, tenant: firm, scopes }),
      bindings = {},
      identities = {},
      routes = {};
    const documents = all.filter((s) => s.startsWith("document:"));
    const indexGrants = [
      ...documents,
      "fs:policy-index",
      "index:read",
      "index:write",
      tcp,
    ];
    identities.ingest = make("custodian", [
      "invoke:policy-index",
      ...indexGrants,
    ]);
    for (const [name, cap] of Object.entries(def.capabilities)) {
      identities[name] = make(name === "customer" ? "sarah" : name, [
        "invoke:" + name,
        ...cap.permissions,
      ]);
      bindings[name] = {
        capability: name,
        contract: def.application_id + "." + name + "@1",
        max_grants: cap.permissions,
        files: [],
      };
    }
    const firmRole = firm === "buyer-firm" ? "buyer_firm" : "seller_firm";
    if (portal) {
      identities.operator = make("operator", []);
      identities[firmRole] = make(firmRole, [
        ...new Set(
          Object.keys(def.capabilities)
            .filter((n) => n !== "customer")
            .flatMap((n) => identities[n].scopes),
        ),
      ]);
      if (identities.customer) identities.buyer = identities.customer;
    }
    const archive = join(project, "archive");
    mkdirSync(archive);
    identities.archivist = make("draft-archivist", [
      "invoke:artifacts",
      "fs:artifacts",
    ]);
    const state = join(project, "state");
    mkdirSync(state);
    identities.store = make("store", [
      "invoke:state",
      "execution-store.manage",
      "fs:state",
    ]);
    const infra = {
      artifacts: {
        capability: "artifacts",
        contract: "local.artifacts@1",
        max_grants: ["fs:artifacts"],
        files: [
          {
            scope: "fs:artifacts",
            path: archive,
            guest_path: "/data",
            read_only: false,
          },
        ],
      },
      state: {
        capability: "execution-store",
        contract: "local.execution-store@1",
        max_grants: ["execution-store.manage", "fs:state"],
        files: [
          {
            scope: "fs:state",
            path: state,
            guest_path: "/data",
            read_only: false,
          },
        ],
      },
      "model-compose": {
        capability: "model-compose",
        contract: "local.model-compose@1",
        max_grants: ["model:compose", tcp],
        files: [],
      },
      "policy-index": {
        capability: "policy-index",
        contract: "local.policy-index@1",
        max_grants: indexGrants,
        files: [
          {
            scope: "fs:policy-index",
            path: index,
            guest_path: "/data",
            read_only: false,
          },
        ],
      },
    };
    let trust;
    for (const [part, component, b] of [
      ["infra", join(built, "infrastructure.wasm"), infra],
      ["app", join(project, "application.wasm"), bindings],
    ]) {
      const lock = join(project, part + "-lock.json");
      const digest = sha(readFileSync(component));
      if (part === "infra")
        assert.equal(digest, read(join(built, "lock.json")).composed);
      write(lock, { composed: digest });
      const config = join(project, "bindings.json");
      write(config, { identities, routes: b });
      const profile = join(project, part);
      await native("fastgentic", [
        "package-profile",
        "--component",
        component,
        "--lock",
        lock,
        "--bindings",
        config,
        "--signing-key",
        join(project, ".fastgentic/development.pem"),
        "--key-id",
        "development",
        "--tenant",
        firm,
        "--expiry-ms",
        "4102444800000",
        "--output",
        profile,
      ]);
      const out = read(join(profile, "deployment.json"));
      trust = out.trust_roots;
      for (const [k, r] of Object.entries(out.routes))
        routes[k] = {
          ...r,
          component: join(profile, r.component),
          release: join(profile, r.release),
          infrastructure: part === "infra",
        };
    }
    const deployment = join(project, "deployment.json");
    write(deployment, {
      trust_roots: trust,
      identities,
      routes,
      resource_policy: read(join(release(), "resource-policy.json")),
      execution_limits: {
        deadline_ms: 120000,
        fuel: 600000000,
        dispatch_depth: 8,
      },
    });
    const durable = join(project, "durable.json");
    write(durable, {
      ...read(deployment),
      execution_store: {
        identity: "store",
        route: "state",
        contract: "local.execution-store@1",
        policy_ref: "local",
      },
    });
    async function call(actor, route, contract, input) {
      const p = join(project, "request.json");
      write(p, input);
      const exe = join(release(), "fastgentic-host");
      if (!Object.hasOwn(bindings, route))
        return native(exe, ["run", deployment, actor, route, contract, p]);
      let r = await native(exe, ["run", durable, actor, route, contract, p]);
      for (let i = 0; i < 12 && r.status === "runnable"; i++)
        r = await native(exe, ["resume", durable, actor, r.execution]);
      if (r.status !== "completed") {
        const db = new DatabaseSync(join(state, "executions.sqlite"), {
          readOnly: true,
        });
        try {
          const effects = db
            .prepare(
              "select effect_id,target,state from effects where execution=?",
            )
            .all(r.execution);
          throw Error(
            "Invocation failed: " + r.failure + " " + JSON.stringify(effects),
          );
        } finally {
          db.close();
        }
      }
      return { ...JSON.parse(r.output_json), execution: r.execution };
    }
    const manifest = read(join(fixture, "documents/index.json"));
    for (const grant of documents) {
      const id = grant.slice(("document:" + caseId + "-").length),
        doc = manifest.find((d) => d.id === id);
      assert.ok(doc.acl.includes(firm));
      const bytes = readFileSync(join(fixture, "documents", doc.path));
      assert.equal(sha(bytes), doc.sha256);
      await call("ingest", "policy-index", "local.policy-index@1", {
        op: "upsert",
        id,
        access: grant.slice(9),
        expected: 0,
        text: bytes.toString(),
      });
    }
    if (portal) {
      issueCredentials(
        work,
        identities.buyer ? [firmRole, "buyer"] : [firmRole],
      );
      write(join(project, "profile.json"), {
        actor: "operator",
        workspace_deployment: "durable.json",
        components: [
          "RecordDetail@1",
          "EvidencePanel@1",
          "AgentChat@1",
          "ExecutionStatus@1",
        ],
        public: {
          ...Object.fromEntries(
            Object.keys(def.capabilities).map((n) => [
              def.application_id + "." + n,
              [n, bindings[n].contract],
            ]),
          ),
        },
      });
      prepared = true;
      console.log("Private advice workspace prepared", project);
      continue;
    }
    for (const [name, cap] of Object.entries(def.capabilities)) {
      const contract = bindings[name].contract;
      await assert.rejects(
        call(name, name, contract, {
          case_id: caseId + "-unassigned",
          question: "What is next?",
        }),
        /denied/i,
      );
      if (name === "customer") {
        for (const doc of Object.keys(cap.config.documents))
          assert.ok(manifest.find((d) => d.id === doc).acl.includes("buyer"));
        await assert.rejects(
          call(name, "policy-index", "local.policy-index@1", {
            op: "read",
            id: "title-register",
            version: 1,
          }),
          /denied/i,
        );
      }
      const result = await call(name, name, contract, {
        case_id: caseId,
        question: "Prepare the requested short draft using the case evidence.",
      });
      assert.equal(result.status, "draft");
      assert.ok(result.citations.length > 0);
      assert.ok(result.tokens.output > 0);
      receipts[name] = {
        firm,
        worker: name,
        ...result,
        digest: sha(Buffer.from(result.text)),
      };
      if (name === "draft_contract") {
        const parent = manifest.find((d) => d.id === "draft-contract");
        const content = Buffer.from(
          JSON.stringify({
            case_id: caseId,
            version: 2,
            parent: parent.sha256,
            source_execution: result.execution,
            status: "draft",
            text: result.text,
            citations: result.citations,
          }),
        );
        const put = { op: "put", data_hex: content.toString("hex") };
        const saved = await call(
          "archivist",
          "artifacts",
          "local.artifacts@1",
          put,
        );
        assert.equal(saved.digest, sha(content));
        assert.deepEqual(
          await call("archivist", "artifacts", "local.artifacts@1", put),
          saved,
        );
        const restored = await call(
          "archivist",
          "artifacts",
          "local.artifacts@1",
          { op: "get", digest: saved.digest },
        );
        assert.equal(restored.data_hex, put.data_hex);
        receipts[name].artifact = {
          digest: saved.digest,
          parent: parent.sha256,
          version: 2,
        };
      }
      console.log(JSON.stringify(receipts[name]));
    }
  }
  if (!portal && process.argv[2]) write(process.argv[2], receipts);
} finally {
  await local.close();
  if (prepared || process.env.FASTGENTIC_RETAIN_ADVICE === "1")
    console.log("Private test directory", work);
  else rmSync(work, { recursive: true, force: true });
}
