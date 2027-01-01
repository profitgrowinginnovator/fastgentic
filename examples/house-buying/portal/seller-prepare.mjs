import plans from "../../../sdk/tests/house-record-plan.cjs";
import {
  configureReadiness,
  installReadiness,
} from "../../federation/readiness.mjs";
import {
  installSellerSuggestions,
  configureSellerAssistant,
} from "../../federation/seller-dates.mjs";
import {
  installClientTerms,
  clientInbox,
} from "../../federation/client-terms.mjs";
import {
  configureTaskListener,
  configureTaskViews,
  installSellerTask,
} from "../../federation/seller-task.mjs";
import { installSellerDecision } from "../../federation/seller-decision-record.mjs";
import {
  addResponseReader,
  firmInbox,
  sellerInbox,
  provisionConnection,
} from "../../federation/seller-inbox.mjs";
import { installSellerAttachments } from "./seller-attachments.mjs";
import { approvedEnquiries } from "./enquiry-delivery.mjs";
import { installSellerStatement } from "./seller-statement.mjs";
// Start from the private seller application and a separately authorised local buyer-firm inbox.
import {
  cpSync,
  mkdirSync,
  mkdtempSync,
  rmSync,
  readFileSync,
  appendFileSync,
  writeFileSync,
} from "node:fs";
import { resolve, join } from "node:path";
import { fileURLToPath } from "node:url";
import { createHash, generateKeyPairSync } from "node:crypto";
import { DatabaseSync } from "node:sqlite";
import { deployFirm, host } from "../deploy.mjs";
import { deliver, request } from "../sellerfirm/inbox.mjs";
import { read, write } from "../../travel/runtime.mjs";
import { installQuestionnaire } from "./questionnaire-records.mjs";
import { participants } from "./credentials.mjs";
process.umask(0o077);
const [where, reviewFile] = process.argv.slice(2);
if (!where || !reviewFile)
  throw Error(
    "Usage: node examples/house-buying/portal/seller-prepare.mjs NEW_DIRECTORY REVIEW_RECEIPT.json",
  );
const review = ["--await-review", "--federated-inbox"].includes(reviewFile)
    ? null
    : read(resolve(reviewFile)),
  case_id = "FG-CONV-001";
if (
  review &&
  (review.case_id !== case_id ||
    !/^(?:local|resident)-\d+-\d+$/.test(review.task) ||
    review.reviewer !== "reviewer" ||
    review.peer !== "peer" ||
    typeof review.enquiries?.[0] !== "string")
)
  throw Error("Choose the local operator's completed Willow review receipt");
const dir = resolve(where),
  source = fileURLToPath(new URL("../sellerfirm/", import.meta.url)),
  tenant = "willow-seller-firm";
mkdirSync(dir, { mode: 0o700 });
const stage = mkdtempSync(join(dir, "authoring-"));
try {
  writeFileSync(join(dir, ".gitignore"), "*\n");
  cpSync(source, stage, { recursive: true });
  plans.stage(source, stage);
  const app = read(join(stage, "application.json")),
    rec = read(join(stage, "records.json"));
  if (reviewFile === "--federated-inbox") {
    installClientTerms(stage, rec);
    if (process.argv[4]) installReadiness(stage, rec);
    installSellerSuggestions(stage, rec);
    installSellerDecision(stage, rec);
    installSellerTask(stage, app, rec);
  }
  const fields = {
    case_id: "text",
    subject: "text",
    status: "text",
    revision: "integer",
    evidence: "text",
    question_text: "text",
    reason: "text",
    version: "integer",
  };
  function query(name, inputs, outputs, entity = "question") {
    const all = { ...inputs, ...outputs },
      id = name + "_read";
    return {
      kind: "fastgentic.sor@1",
      permissions: ["fs:sql", "invoke:sql", "sql:" + id],
      config: {
        schema_version: 1,
        entities: { [entity]: { key: "case_id", fields: all, relations: [] } },
        inputs,
        outputs: Object.fromEntries(Object.keys(outputs).map((k) => [k, k])),
        output_types: outputs,
        statements: [
          {
            entity,
            id,
            mode: "read",
            parameters: Object.keys(inputs).map((k) => [k, k]),
            columns: Object.keys(outputs),
          },
        ],
      },
    };
  }
  rec.capabilities.contract_reference = query(
    "contract_reference",
    { case_id: "text", version: "integer" },
    { version: "integer", digest: "text", original: "text", content: "text" },
    "contract_reference",
  );
  appendFileSync(
    join(stage, "schema.sql"),
    `
CREATE TABLE contract_reference(case_id TEXT NOT NULL REFERENCES assignment(case_id),
version INTEGER NOT NULL CHECK(version IN (1,2)), digest TEXT NOT NULL CHECK(length(digest)=64),
content TEXT NOT NULL, PRIMARY KEY(case_id,version)) STRICT;
`,
  );
  writeFileSync(
    join(stage, "statements/contract_reference_read.sql"),
    `
SELECT r.version,r.digest,src.digest AS original,r.content FROM contract_reference r
JOIN case_source src ON src.case_id=r.case_id AND src.document='draft-contract' AND src.version=1
WHERE r.case_id=?1 AND r.version=?2 AND
(r.version=1 OR EXISTS (SELECT 1 FROM question q WHERE q.case_id=r.case_id
 AND q.subject='extension-certificate' AND length(q.review_task)>0))`,
  );
  rec.capabilities.enquiry_history = query(
    "enquiry_history",
    { case_id: "text", subject: "text" },
    { entries: "text" },
  );
  writeFileSync(
    join(stage, "statements/enquiry_history_read.sql"),
    "SELECT json_group_array(json_object('revision',revision,'event',status,'note',reason)) entries FROM (SELECT * FROM (SELECT revision,status,reason FROM enquiry_history WHERE case_id=?1 AND subject=?2 ORDER BY revision DESC LIMIT 16) ORDER BY revision) HAVING EXISTS(SELECT 1 FROM assignment WHERE case_id=?1)",
  );
  rec.capabilities.enquiry_status = query(
    "enquiry_status",
    { case_id: "text", subject: "text" },
    fields,
  );
  rec.capabilities.enquiry_inbox = query(
    "enquiry_inbox",
    { case_id: "text", subject: "text" },
    fields,
  );
  rec.capabilities.check_attachment = query(
    "check_attachment",
    { case_id: "text", document: "text", version: "integer", data_hex: "text" },
    { case_id: "text" },
  );
  writeFileSync(
    join(stage, "statements/enquiry_status_read.sql"),
    "SELECT q.case_id,q.subject,q.status,q.revision,q.evidence,q.question_text,q.reason,coalesce((SELECT max(a.version) FROM artifact a WHERE a.case_id=q.case_id AND a.document=q.subject),0) version FROM question q WHERE q.case_id=?1 AND q.subject=?2",
  );
  writeFileSync(
    join(stage, "statements/enquiry_inbox_read.sql"),
    readFileSync(join(stage, "statements/enquiry_status_read.sql"), "utf8") +
      " AND q.status IN ('authorised','closed')",
  );
  writeFileSync(
    join(stage, "statements/check_attachment_read.sql"),
    "SELECT q.case_id FROM question q JOIN allowed_attachment a ON a.document=q.subject WHERE q.case_id=?1 AND q.subject=?2 AND q.status='open' AND ?3 BETWEEN 1 AND 100 AND a.data_hex=?4",
  );
  appendFileSync(
    join(stage, "schema.sql"),
    "\nCREATE TABLE allowed_attachment(document TEXT NOT NULL,data_hex TEXT NOT NULL,PRIMARY KEY(document,data_hex)) STRICT;\n",
  );
  const up = app.capabilities.document_upload;
  up.permissions = [
    ...up.permissions,
    "invoke:check_attachment",
    "sql:check_attachment_read",
  ].sort();
  up.config.steps.unshift({
    op: "call",
    target: "check_attachment",
    contract: "sellerfirm.check_attachment@1",
    input: {
      case_id: "case_id",
      document: "document",
      version: "version",
      data_hex: "data_hex",
    },
    output: {},
  });
  write(join(stage, "application.json"), app);
  installQuestionnaire(stage, rec);
  installSellerStatement(stage, rec);
  write(join(stage, "records.json"), rec);
  const caps = { ...app.capabilities, ...rec.capabilities };
  const identities = participants(
    dir,
    tenant,
    {
      seller: {
        actor: "james",
        routes: [
          "enquiry_history",
          ...(reviewFile === "--federated-inbox"
            ? [
                "read_circulation",
                "instruct_estate",
                "current_date_instruction",
                "share_completion_day",
                "review_assistant_day",
              ]
            : []),
          "read_statement",
          "read_questionnaire",
          "submit_questionnaire",
          "enquiry_status",
          "document_upload",
          "respond",
        ],
      },
      seller_firm: {
        actor: "seller-conveyancer",
        routes: [
          "contract_reference",
          "enquiry_history",
          "read_statement",
          "read_questionnaire",
          "enquiry_status",
          "document_get",
          "authorise",
        ],
      },
      buyer_firm: {
        actor: "buyer-firm-inbox",
        routes: ["enquiry_inbox", "accept", "reopen"],
      },
    },
    caps,
  );
  identities.settlement_delivery = {
    actor: "settlement-delivery",
    tenant,
    scopes: ["invoke:receive_statement", ...caps.receive_statement.permissions],
  };
  identities.buyer = {
    actor: "buyer-firm-inbox",
    tenant,
    scopes: ["invoke:raise_enquiry", ...caps.raise_enquiry.permissions],
  };
  const firm = join(dir, "sellerfirm");
  const inbox =
    reviewFile === "--federated-inbox"
      ? sellerInbox(tenant, caps.raise_enquiry.permissions)
      : undefined;
  if (inbox) {
    identities.a2a_peer = inbox.identity;
    identities.date_assistant = configureSellerAssistant(
      dir,
      inbox,
      caps,
      tenant,
    );
    const terms = clientInbox(
      dir,
      tenant,
      caps.receive_circulation.permissions,
      "seller",
    );
    identities.estate_circulation = terms.identity;
    configureReadiness(dir, inbox, caps, identities, "seller", process.argv[4]);
    Object.assign(inbox.infrastructure.routes, terms.infrastructure.routes);
    configureTaskListener(dir, firm, inbox, identities);
    const decision = firmInbox({
      tenant,
      permissions: caps.receive_buyer_decision.permissions,
      address: "127.0.0.1:49543",
      peer: "buyer-firm",
      target: "receive_buyer_decision",
      folder: "seller-infrastructure",
      route: "decision_peer",
    });
    identities.decision_peer = decision.identity;
    identities.response_sender = {
      tenant,
      actor: "seller-response-publisher",
      scopes: ["queue_response", "ack_response"]
        .flatMap((n) => ["invoke:" + n, ...caps[n].permissions])
        .filter((v, i, a) => a.indexOf(v) === i),
    };
    Object.assign(inbox.infrastructure.routes, decision.infrastructure.routes);
    provisionConnection(
      join(dir, "buyer-decision-peer.json"),
      decision.connection,
    );
    const reader = addResponseReader(inbox, caps.enquiry_inbox.permissions);
    identities.mcp_reader = reader.identity;
    provisionConnection(
      join(dir, "buyer-response-peer.json"),
      reader.connection,
    );
  }
  await deployFirm(
    firm,
    stage,
    tenant,
    identities,
    () => inbox?.infrastructure,
  );
  if (inbox) configureTaskViews(firm);
  if (inbox)
    provisionConnection(join(dir, "buyer-peer.json"), inbox.connection);
  const manifest = read(
    fileURLToPath(
      new URL("../knowledge/documents/index.json", import.meta.url),
    ),
  );
  const db = new DatabaseSync(join(firm, "sql/business.sqlite"));
  try {
    for (const id of ["draft-contract", "draft-contract-v2"]) {
      const doc = manifest.find((entry) => entry.id === id);
      const bytes = readFileSync(
        new URL("../knowledge/documents/" + doc.path, import.meta.url),
      );
      if (
        doc.owner !== "seller-firm" ||
        createHash("sha256").update(bytes).digest("hex") !== doc.sha256
      )
        throw Error("Seller contract reference does not match its manifest");
      db.prepare("INSERT INTO contract_reference VALUES (?,?,?,?)").run(
        case_id,
        doc.version,
        doc.sha256,
        bytes.toString("utf8"),
      );
    }
    installSellerAttachments(db, manifest);
  } finally {
    db.close();
  }
  if (review) {
    const keys = generateKeyPairSync("ed25519");
    write(join(firm, "enquiry-authority.json"), {
      enabled: true,
      sender: "buyer-firm",
      audience: tenant,
      case_id,
      key: keys.publicKey.export({ type: "spki", format: "pem" }),
    });
    for (const enquiry of approvedEnquiries(review.enquiries))
      await deliver(
        firm,
        async (actor, route, v) => {
          const r = await host(
            firm,
            "run",
            actor,
            route,
            "sellerfirm." + route + "@1",
            v,
          );
          if (r.status !== "completed") throw Error("Enquiry delivery failed");
          return JSON.parse(r.output_json);
        },
        request(
          case_id,
          enquiry.subject,
          enquiry.question,
          review.task,
          Date.now() + 86400000,
          keys.privateKey,
        ),
      );
  }
  const routes = [
    ...(inbox
      ? [
          "read_circulation",
          "instruct_estate",
          "current_date_instruction",
          "share_completion_day",
          "review_assistant_day",
        ]
      : []),
    "contract_reference",
    "enquiry_history",
    "read_statement",
    "read_questionnaire",
    "submit_questionnaire",
    "enquiry_status",
    "enquiry_inbox",
    "document_upload",
    "respond",
    "document_get",
    "authorise",
    "accept",
    "reopen",
  ];
  write(join(firm, "profile.json"), {
    actor: "operator",
    workspace_deployment: "deployment.json",
    ...(reviewFile === "--federated-inbox" ? {
      parent_deliveries: { receive: ["a2a_peer", "a2a", "adapter.a2a@1"] },
    } : {}),
    components: [
      "AuditTimeline@1",
      "ApprovalPanel@1",
      "DynamicForm@1",
      "FinancialBreakdown@1",
      "FileUpload@1",
      "RecordDetail@1",
      "DocumentViewer@1",
      "DocumentVersionHistory@1",
    ],
    public: Object.fromEntries(
      routes.map((r) => ["sellerfirm." + r, [r, "sellerfirm." + r + "@1"]]),
    ),
  });
  console.log(
    review
      ? "Private seller enquiry ready " + review.task
      : "Private seller inbox ready for a signed review",
  );
} catch (e) {
  rmSync(dir, { recursive: true, force: true });
  throw e;
} finally {
  rmSync(stage, { recursive: true, force: true });
}
