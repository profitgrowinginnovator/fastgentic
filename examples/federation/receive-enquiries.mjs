// Run one fresh, signed A2A listener per HTTP request for the local qualification.
import { join, resolve } from "node:path";
import { host } from "../conveyancing/deploy.mjs";
import { read } from "../travel/runtime.mjs";
const [root, requests, firmName = "sellerfirm"] = process.argv.slice(2);
const count = Number(requests);
if (!root || !Number.isInteger(count) || count < 1 || count > 16)
  throw Error(
    "Usage: node receive-enquiries.mjs SELLER_WORKSPACE REQUEST_COUNT (1–16)",
  );
if (!["sellerfirm", "estatefirm"].includes(firmName))
  throw Error("Choose sellerfirm or estatefirm");
const firm = join(resolve(root), firmName);
const grants = read(join(firm, "deployment.json")).identities.a2a_peer?.scopes;
const listen = grants
  ?.find((x) => x.startsWith("tcp:listen:"))
  ?.slice("tcp:listen:".length);
if (!listen) throw Error("Prepare the firm workspace with --federated-inbox");
for (let i = 0; i < count; i++) {
  const r = await host(firm, "run", "a2a_peer", "a2a", "adapter.a2a@1", {
    listen,
  });
  if (r.status !== "completed") throw Error("The signed peer listener failed");
}
