import { randomBytes } from "node:crypto";
import { join } from "node:path";
import { sha } from "../travel/runtime.mjs";
import { provisionConnection } from "./seller-inbox.mjs";
export function assistantListener(
  work,
  inbox,
  caps,
  { tenant, actor, route, address, tools },
) {
  const token = randomBytes(32).toString("hex");
  const grants = [
    ...new Set([
      "tcp:listen:" + address,
      "http:token-sha256:" + sha(token),
      ...tools.flatMap((k) => ["invoke:" + k, ...caps[k].permissions]),
    ]),
  ];
  inbox.infrastructure.routes[route] = {
    capability: "mcp",
    contract: "adapter.mcp@1",
    max_grants: grants,
    files: [],
  };
  provisionConnection(join(work, route.replaceAll("_", "-") + ".json"), {
    origin: "http://" + address,
    recipient: tenant,
    token,
  });
  return { tenant, actor, scopes: ["invoke:" + route, ...grants] };
}
