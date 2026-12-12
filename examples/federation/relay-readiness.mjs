// Demo operator starts the recipient's signed listener; only the scoped notice crosses A2A.
import { join } from "node:path";
import { host } from "../house-buying/deploy.mjs";
import { deliverReadiness } from "./deliver-readiness.mjs";
import { acknowledge } from "./acknowledge-readiness.mjs";
import { read } from "../travel/runtime.mjs";
export async function relayReadiness(office, role, proof) {
  const application = role === "buyer" ? "buyerfunding" : "sellerfirm";
  const config = join(office, "legal-peer.json"),
    address = new URL(read(config).origin).host;
  async function serve() {
    for (let i = 0; i < 2; i++) {
      const result = await host(
        join(office, application),
        "run",
        "legal_peer",
        "legal_peer",
        "adapter.a2a@1",
        { listen: address },
      );
      if (result.status !== "completed")
        throw Error("Counterparty listener failed");
    }
  }
  const [service, wire] = await Promise.allSettled([
    serve(),
    deliverReadiness(proof, config),
  ]);
  if (service.status === "rejected") throw service.reason;
  if (wire.status === "rejected") throw wire.reason;
  return acknowledge(office, role, proof);
}
