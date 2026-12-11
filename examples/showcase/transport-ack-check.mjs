// A renewed lawyer notice needs its own acknowledgement, even at the same case revision.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { resolve, join } from "node:path";
import { currentAcknowledgement } from "./transport.mjs";
const root = resolve(process.argv[2]);
for (const role of ["buyer", "seller"]) {
  const proof = JSON.parse(
    readFileSync(
      join(root, "instructions", role + "-exchange-authority.json"),
      "utf8",
    ),
  ).peer_readiness;
  assert.equal(currentAcknowledgement(root, role, proof), true);
  const document = JSON.parse(proof.document);
  document.expires_ms++;
  assert.equal(
    currentAcknowledgement(root, role, {
      ...proof,
      document: JSON.stringify(document),
    }),
    false,
  );
}
console.log(
  "Both real acknowledgements verify; changed expiry cannot reuse an old acknowledgement. No approvals or stores modified.",
);
