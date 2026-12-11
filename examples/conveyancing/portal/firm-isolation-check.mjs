// Present valid credentials from each signed firm to the other firm's gateway.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { withGateway } from "./browser-session.mjs";
const [funding, seller] = process.argv.slice(2).map((p) => resolve(p));
if (!funding || !seller || funding === seller)
  throw Error(
    "Supply two separate prepared workspaces: BUYER_FUNDING SELLER_ENQUIRY",
  );
async function post(url, path, token, body = {}) {
  return fetch(url + path, {
    method: "POST",
    headers: {
      "Content-Type": "application/json",
      Authorization: "Bearer " + token,
    },
    body: JSON.stringify(body),
    signal: AbortSignal.timeout(15000),
  });
}
async function isolate(source, target, work, role, route) {
  const seed = readFileSync(join(work, "credentials", role), "utf8");
  const local = await post(source, "/local-access-token", seed);
  assert.equal(local.status, 200);
  const { access_token } = await local.json();
  assert.equal((await post(source, "/whoami", access_token)).status, 200);
  assert.equal((await post(target, "/local-access-token", seed)).status, 401);
  assert.equal(
    (
      await post(target, route, access_token, {
        case_id: "FG-CONV-001",
        revision: 1,
      })
    ).status,
    401,
  );
  console.log(
    role,
    "authenticated at its own firm; foreign credential exchange and direct access both returned 401",
    route,
  );
}
await withGateway(funding, "buyerfunding", async (buyerUrl) => {
  await withGateway(seller, "sellerfirm", async (sellerUrl) => {
    await isolate(
      sellerUrl,
      buyerUrl,
      seller,
      "seller",
      "/invoke/buyerfunding.read_gift",
    );
    await isolate(
      sellerUrl,
      buyerUrl,
      seller,
      "seller_firm",
      "/workforce/review",
    );
    await isolate(
      buyerUrl,
      sellerUrl,
      funding,
      "buyer",
      "/invoke/sellerfirm.document_get",
    );
  });
});
