// Invoke the signed workspace exposed by fastgentic sdk serve.
import assert from "node:assert/strict";
import {readFile} from "node:fs/promises";

const [mode, file, node = "edge-a"] = process.argv.slice(2);
if (!["network", "dispatch"].includes(mode) || !file) {
  throw new Error("Usage: node lookup.mjs network|dispatch TOKEN_FILE [NODE]");
}
const token = (await readFile(file, "utf8")).trim();
const endpoint = new URL(process.env.FASTGENTIC_ENDPOINT ?? "http://127.0.0.1:49414");
if (endpoint.protocol !== "http:" || endpoint.hostname !== "127.0.0.1") {
  throw new Error("This local example requires an IPv4 loopback endpoint");
}
async function post(path, payload) {
  const response = await fetch(new URL(path, endpoint), {
    method: "POST", redirect: "error", signal: AbortSignal.timeout(190000),
    headers: {"Content-Type":"application/json", Authorization: `Bearer ${token}`},
    body: JSON.stringify(payload)
  });
  if (!response.ok) throw new Error(`${path} returned HTTP ${response.status}`);
  return response.json();
}
const alias = mode === "network" ? "network.topology" : "dispatch.lookup";
let receipt = await post("/invoke/" + alias, {node});
if (mode === "dispatch") {
  assert.equal(receipt.status, "waiting");
  assert.match(receipt.subscription, /^child:[a-zA-Z0-9_-]+$/);
  const child = await post("/resume", {execution:receipt.subscription.slice("child:".length)});
  assert.equal(child.status, "completed");
  receipt = await post("/resume", {execution:receipt.execution});
}
assert.equal(receipt.status, "completed");
console.log(JSON.stringify(JSON.parse(receipt.output_json)));
