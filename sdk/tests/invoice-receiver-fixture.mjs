// Isolated protocol conformance vectors only. No invoice workflow, user
// decisions or business stores. Ephemeral keys are discarded after signing.
import { generateKeyPairSync, sign, createHash } from "node:crypto";
import { writeFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";
const root = process.argv[2];
mkdirSync(root, { mode: 0o700 });
const hash = (s) => createHash("sha256").update(s).digest("hex");
const make = () => generateKeyPairSync("ed25519");
const pub = (k) =>
  Buffer.from(k.publicKey.export({ format: "jwk" }).x, "base64url").toString(
    "hex",
  );
const author = make(),
  peer = make();
const expiry = Date.now() + 3500000;
const proofs = {};
const assignments = ["docx", "pmd"].map((format) => {
  const subject = {
    task: "invoice-review-" + format,
    resource: "invoice-723",
    revision: 1,
    original: hash(format + " original"),
    reviewed: hash(format + " reviewed"),
    purpose: "Synthetic invoice evidence",
    format,
  };
  const payload = {
    subject,
    author: "clerk",
    peer: "reviewer",
    author_key: pub(author),
    peer_key: pub(peer),
    tenant: "payables",
  };
  const envelope = { expires_ms: expiry, recipient: "audit" };
  const seal = (schema, body, key) => {
    const document = JSON.stringify({
      ...envelope,
      resource: subject.resource,
      message_id: subject.task,
      schema,
      payload: body,
    });
    const proof = JSON.stringify({
      document,
      signature: sign(null, Buffer.from(document), key.privateKey).toString(
        "hex",
      ),
    });
    return { proof, digest: hash(proof) };
  };
  const first = seal("artifact.approved@1", payload, author);
  const second = seal(
    "artifact.countersigned@1",
    { ...payload, prior_sha256: first.digest },
    peer,
  );
  proofs[subject.task] = { clerk: first, reviewer: second };
  return { ...payload, ...envelope };
});
for (const [name, data] of Object.entries({ assignments, proofs }))
  writeFileSync(join(root, name + ".json"), JSON.stringify(data), {
    flag: "wx",
    mode: 0o600,
  });
