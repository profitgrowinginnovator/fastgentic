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
import { read, sha } from "../../travel/runtime.mjs";
import { deployFirm, host } from "../deploy.mjs";
process.umask(0o077);
const source = fileURLToPath(new URL("./", import.meta.url)),
  base = mkdtempSync(join(tmpdir(), "fg-enquiry-")),
  dir = join(base, "seller");
const records = read(join(source, "records.json")).capabilities,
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
  seller: principal("james", ["upload", "respond"]),
  conveyancer: principal("seller-conveyancer", ["authorise"]),
  buyer: principal("buyer-firm-inbox", ["accept", "reopen"]),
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
  for (const child of children)
    assert.equal(
      (await host(dir, "resume", "pack", child.id)).status,
      "completed",
    );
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
  const vault = join(dir, "documents");
  mkdirSync(vault, { mode: 0o700 });
  writeFileSync(join(vault, digest), bytes, { flag: "wx", mode: 0o400 });
  const case_id = "FG-CONV-001",
    subject = "extension-certificate";
  await run("seller", "upload", {
    case_id,
    document: subject,
    version: 1,
    digest,
  });
  const action = (revision, reason) => ({
    case_id,
    subject,
    revision,
    evidence: digest,
    reason,
  });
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
  const db = new DatabaseSync(join(dir, "sql/business.sqlite"), {
    readOnly: true,
  });
  try {
    assert.equal(
      db.prepare("select count(*) as n from enquiry_history").get().n,
      6,
    );
  } finally {
    db.close();
  }
  console.log("Six enquiry transitions; one closing effect.");
} finally {
  rmSync(base, { recursive: true, force: true });
}
