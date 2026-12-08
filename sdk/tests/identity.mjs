import { FastgenticClient } from "@fastgentic/client";
import assert from "node:assert/strict";
const client = new FastgenticClient({
  endpoint: process.env.FG_URL,
  allowLocalHttp: true,
  getAccessToken: async () => process.env.FG_BEARER,
});
if (process.argv[2] === "True") {
  const receipt = await client.delegate(["case:read"]);
  assert.equal(receipt.actor, "reviewer");
  assert.equal(receipt.tenant, "acme");
  assert.deepEqual(receipt.scopes, ["case:read"]);
  await assert.rejects(
    client.delegate(["case:admin"]),
    (e) => e.status === 403,
  );
} else {
  await assert.rejects(client.delegate(["case:read"]), (e) => e.status === 403);
}
