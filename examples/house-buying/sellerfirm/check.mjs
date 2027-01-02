import { verifyRejectedDelivery } from "../../../sdk/tests/rejected-delivery.mjs";
import { generateKeyPairSync } from "node:crypto";
import { request, deliver } from "./inbox.mjs";
import assert from "node:assert/strict";
import {
  mkdtempSync,
  rmSync,
  readFileSync,
  writeFileSync,
  mkdirSync,
} from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { DatabaseSync } from "node:sqlite";
import { read, sha, write } from "../../travel/runtime.mjs";
import { deployFirm, host } from "../deploy.mjs";
process.umask(0o077);
const source = fileURLToPath(new URL("./", import.meta.url)),
  base = mkdtempSync(join(tmpdir(), "fg-enquiry-")),
  dir = join(base, "seller");
const records = {
    ...read(join(source, "records.json")).capabilities,
    ...read(join(source, "application.json")).capabilities,
  },
  tenant = "willow-seller-firm";
const principal = (actor, routes) => ({
  actor,
  tenant,
  scopes: [
    ...new Set(
      routes.flatMap((r) => ["invoke:" + r, ...records[r].permissions]),
    ),
  ],
});
const identities = {
  pack: {
    actor: "seller-pack-worker",
    tenant,
    scopes: [
      "invoke:prepare_pack",
      ...read(join(source, "application.json")).capabilities.prepare_pack
        .permissions,
    ],
  },
  searches: {
    actor: "search_simulator",
    tenant,
    scopes: ["deliver:search_report"],
  },
  seller: principal("james", ["document_upload", "respond"]),
  conveyancer: principal("seller-conveyancer", [
    "document_get",
    "compare_versions",
    "authorise",
  ]),
  buyer: principal("buyer-firm-inbox", ["raise_enquiry", "accept", "reopen"]),
  store: {
    actor: "store",
    tenant,
    scopes: ["invoke:state", "execution-store.manage", "fs:state"],
  },
};
async function run(actor, name, input) {
  let result = await host(
    dir,
    "run",
    actor,
    name,
    "sellerfirm." + name + "@1",
    input,
  );
  for (let i = 0; i < 16 && result.status === "runnable"; i++)
    result = await host(dir, "resume", actor, result.execution);
  if (result.status !== "completed")
    throw Error("Execution failed: " + result.failure);
  console.log(name, result.execution);
  return JSON.parse(result.output_json);
}
try {
  await deployFirm(dir, source, tenant, identities);
  const reporter = generateKeyPairSync("ed25519");
  const peerReview = process.argv[3]
    ? read(process.argv[3])
    : {
        case_id: "FG-CONV-001",
        task: "fixture-standalone-review",
        enquiries: [
          "Provide the extension certificate.",
          "Provide the covenant consent.",
        ],
      };
  write(join(dir, "enquiry-authority.json"), {
    enabled: true,
    sender: "buyer-firm",
    audience: tenant,
    case_id: peerReview.case_id,
    key: reporter.publicKey.export({ type: "spki", format: "pem" }),
  });
  for (const [i, subject] of [
    "extension-certificate",
    "covenant-consent",
  ].entries()) {
    const req = request(
      peerReview.case_id,
      subject,
      i === 0 && peerReview.enquiries[2]
        ? [peerReview.enquiries[i], peerReview.enquiries[2]].join(" ")
        : peerReview.enquiries[i],
      peerReview.task,
      Date.now() + 3600000,
      reporter.privateKey,
    );
    await assert.rejects(
      deliver(dir, run, { ...req, audience: "unassigned-firm" }),
      /denied/i,
    );
    assert.deepEqual(
      await deliver(dir, run, req),
      await deliver(dir, run, req),
    );
  }
  const docs = join(source, "../knowledge/documents");
  const pack = await host(
    dir,
    "run",
    "pack",
    "prepare_pack",
    "sellerfirm.prepare_pack@1",
    { case_id: "FG-CONV-001" },
  );
  assert.equal(pack.status, "waiting", JSON.stringify(pack));
  const history = new DatabaseSync(join(dir, "state/executions.sqlite"), {
    readOnly: true,
  });
  let children;
  try {
    children = history
      .prepare("SELECT id FROM executions WHERE parent=? ORDER BY id DESC")
      .all(pack.execution);
  } finally {
    history.close();
  }
  assert.equal(children.length, 2);
  let completedSearches = 0;
  for (const child of children) {
    let result = await host(dir, "resume", "pack", child.id);
    for (let i = 0; i < 8 && result.status === "runnable"; i++)
      result = await host(dir, "resume", "pack", child.id);
    if (result.status === "waiting") {
      assert.equal(result.subscription, "search_report");
      const args = [
        child.id,
        String(result.revision),
        "search_report",
        "surrey-search-001",
        { choice: "available" },
      ];
      await verifyRejectedDelivery(dir, tenant, result, () =>
        host(dir, "deliver", "seller", ...args),
      );
      await host(dir, "deliver", "searches", ...args);
      console.log(
        "Search simulator delivered report to suspended order",
        child.id,
      );
      result = await host(dir, "resume", "pack", child.id);
      for (let i = 0; i < 8 && result.status === "runnable"; i++)
        result = await host(dir, "resume", "pack", child.id);
      completedSearches++;
    }
    assert.equal(result.status, "completed", JSON.stringify(result));
  }
  assert.equal(completedSearches, 1);
  let joined = await host(dir, "resume", "pack", pack.execution);
  for (let i = 0; i < 4 && joined.status === "runnable"; i++)
    joined = await host(dir, "resume", "pack", pack.execution);
  assert.equal(joined.status, "completed", JSON.stringify(joined));
  const results = JSON.parse(joined.output_json).results;
  for (const [branch, expected] of [
    ["search", "search"],
    ["draft", "draft-contract"],
  ]) {
    const doc = results[branch];
    assert.equal(doc.document, expected);
    assert.equal(doc.digest, sha(readFileSync(join(docs, expected + ".md"))));
  }
  console.log("Joined search and contract sources", pack.execution, children);
  const certificate = read(join(docs, "index.json")).find(
    (x) => x.id === "certificate",
  );
  const bytes = readFileSync(join(docs, certificate.path)),
    digest = sha(bytes);
  assert.equal(digest, certificate.sha256);
  const case_id = "FG-CONV-001",
    subject = "extension-certificate";
  const provisional = Buffer.from(
    "FICTIONAL: inspection date supplied; certificate still requested.",
  );
  const docReq = { case_id, document: subject, version: 1 };
  await run("seller", "document_upload", {
    ...docReq,
    data_hex: provisional.toString("hex"),
  });
  await run("seller", "document_upload", {
    ...docReq,
    version: 2,
    data_hex: bytes.toString("hex"),
  });
  const fetched = await run("conveyancer", "document_get", {
    ...docReq,
    version: 2,
  });
  assert.equal(fetched.digest, digest);
  assert.equal(fetched.data_hex, bytes.toString("hex"));
  const compared = await run("conveyancer", "compare_versions", {
    case_id,
    document: subject,
    original_version: 1,
    reviewed_version: 2,
  });
  assert.equal(compared.original, sha(provisional));
  assert.equal(compared.reviewed, digest);
  assert.equal(compared.changed, true);
  const action = (revision, reason) => ({
    case_id,
    subject,
    revision,
    evidence: digest,
    reason,
  });
  await assert.rejects(
    run("seller", "respond", {
      ...action(1, "Stale attachment"),
      evidence: sha(provisional),
    }),
    /conflict/i,
  );
  const respond = action(1, "Fictional building certificate attached.");
  await assert.rejects(
    run("seller", "respond", { ...respond, evidence: "0".repeat(64) }),
    /conflict/i,
  );
  assert.equal((await run("seller", "respond", respond)).revision, 2);
  await assert.rejects(
    run("seller", "authorise", action(2, "self approval")),
    /denied/i,
  );
  const accept = action(2, "Checked the certificate against the case.");
  assert.equal(
    (await run("conveyancer", "authorise", accept)).status,
    "authorised",
  );
  assert.equal(
    (
      await run(
        "buyer",
        "reopen",
        action(3, "Explain the date shown on the certificate."),
      )
    ).status,
    "open",
  );
  const second = action(4, "The date is the inspection date.");
  await run("seller", "respond", second);
  await run(
    "conveyancer",
    "authorise",
    action(5, "The inspection date was checked."),
  );
  const close = action(6, "Evidence and explanation accepted.");
  const result = await run("buyer", "accept", close);
  assert.equal(result.status, "closed");
  assert.deepEqual(await run("buyer", "accept", close), result);
  const consentDoc = read(join(docs, "index.json")).find(
    (d) => d.id === "covenant-consent",
  );
  const consentBytes = readFileSync(join(docs, consentDoc.path)),
    consentDigest = sha(consentBytes);
  assert.equal(consentDigest, consentDoc.sha256);
  const consentSubject = consentDoc.id;
  await run("seller", "document_upload", {
    case_id,
    document: consentSubject,
    version: 1,
    data_hex: consentBytes.toString("hex"),
  });
  const consentAction = (revision, reason) => ({
    case_id,
    subject: consentSubject,
    revision,
    reason,
    evidence: consentDigest,
  });
  await run("seller", "respond", consentAction(1, "Written consent supplied."));
  await run(
    "conveyancer",
    "authorise",
    consentAction(2, "Seller conveyancer reviewed the supplied consent."),
  );
  const covenant = await run(
    "buyer",
    "accept",
    consentAction(3, "Buyer conveyancer accepted the reviewed evidence."),
  );
  if (process.argv[2])
    write(process.argv[2], {
      case_id,
      firm: tenant,
      certificate: result,
      covenant,
      pack: joined.execution,
    });
  const db = new DatabaseSync(join(dir, "sql/business.sqlite"), {
    readOnly: true,
  });
  try {
    assert.equal(
      db.prepare("select count(*) as n from enquiry_history").get().n,
      9,
    );
  } finally {
    db.close();
  }
  console.log("Nine enquiry transitions; both evidence requests closed.");
} finally {
  rmSync(base, { recursive: true, force: true });
}
