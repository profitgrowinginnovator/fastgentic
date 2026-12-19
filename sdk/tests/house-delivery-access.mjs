// Test-only negative authorization checks. No business state or receiver
// files are opened. All five human identities and the dispatch identity
// authenticate with distinct invitations against a running local gateway.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
const root = process.argv[2],
  workspace = join(root, "session/workspace");
const url = new URL(readFileSync(join(root, "url"), "utf8").trim());
assert.equal(url.protocol, "http:");
assert.equal(url.hostname, "127.0.0.1");
async function post(route, bearer, input) {
  const response = await fetch(new URL(route, url), {
    method: "POST",
    redirect: "error",
    headers: {
      Authorization: "Bearer " + bearer,
      "Content-Type": "application/json",
    },
    body: JSON.stringify(input),
    signal: AbortSignal.timeout(20000),
  });
  return response;
}
const authorities = {
  "matter_portfolio.price_review": ["buyer", "seller"],
  "sale_clearance.respond": ["seller_conveyancer"],
  "sale_clearance.clear": ["buyer_conveyancer"],
  "sale_clearance.consent": ["buyer", "seller"],
  "sale_clearance.funds": ["buyer_conveyancer"],
  "matter_portfolio.exchange": ["buyer_conveyancer"],
  "matter_portfolio.complete": ["buyer_conveyancer"],
  "matter_portfolio.release_keys": ["estate_agent"],
  "matter_portfolio.register": ["buyer_conveyancer"],
};
const invitations = new Set();
let checks = 0;
async function denied(file, names) {
  const invitation = readFileSync(join(workspace, file), "utf8").trim();
  assert(!invitations.has(invitation));
  invitations.add(invitation);
  const auth = await post("/local-access-token", invitation, {});
  assert.equal(auth.status, 200);
  const { access_token: token } = await auth.json();
  try {
    for (const name of names) {
      const response = await post("/invoke/" + name, token, {});
      assert.equal(response.status, 403, name);
      await response.text();
      checks++;
    }
  } finally {
    const logout = await post("/logout", token, {});
    assert.equal(logout.status, 200);
    await logout.text();
  }
}
for (const role of [
  "buyer",
  "seller",
  "buyer_conveyancer",
  "seller_conveyancer",
  "estate_agent",
])
  await denied("invitations/" + role, [
    "receipt_delivery.delivery_pair",
    "receipt_delivery.accept_delivery",
    ...Object.keys(authorities).filter(
      (route) => !authorities[route].includes(role),
    ),
  ]);
await denied("project/delivery-client/delegate", [
  "matter_portfolio.entry",
  "matter_portfolio.list",
  "matter_portfolio.detail",
  "matter_portfolio.documents",
  "matter_portfolio.document",
  "document_signing.signature_tasks",
  "document_signing.sign_revision",
  "document_signing.countersign_revision",
  "sale_clearance.clearance_tasks",
  ...Object.keys(authorities),
]);
console.log(checks, "unauthorised calls refused");
