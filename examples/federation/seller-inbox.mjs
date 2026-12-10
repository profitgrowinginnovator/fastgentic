// Create a short-lived loopback inbox for the assigned buyer firm's enquiries.
import { randomBytes } from "node:crypto";
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { assets, sha } from "../travel/runtime.mjs";

export function sellerInbox(tenant, permissions, address = "127.0.0.1:49539") {
  const token = randomBytes(32).toString("hex");
  const grants = [
    "tcp:listen:" + address,
    "http:token-sha256:" + sha(token),
    "delegate:raise_enquiry",
    "invoke:raise_enquiry",
    ...permissions,
  ];
  return {
    identity: {
      actor: "buyer-firm",
      tenant,
      scopes: ["invoke:a2a", ...grants],
    },
    infrastructure: {
      expiryMs: Date.now() + 3600000,
      source: join(assets, "pr-19/seller-infrastructure"),
      routes: {
        a2a: {
          capability: "a2a",
          contract: "adapter.a2a@1",
          max_grants: grants,
          files: [],
        },
      },
    },
    connection: { origin: "http://" + address, token, recipient: tenant },
  };
}

export function provisionConnection(path, connection) {
  writeFileSync(path, JSON.stringify(connection), { flag: "wx", mode: 0o600 });
}

export function addResponseReader(inbox, permissions) {
  const address = "127.0.0.1:49540",
    token = randomBytes(32).toString("hex");
  const grants = [
    "tcp:listen:" + address,
    "http:token-sha256:" + sha(token),
    "invoke:enquiry_inbox",
    ...permissions,
  ];
  inbox.infrastructure.routes.mcp = {
    capability: "mcp",
    contract: "adapter.mcp@1",
    max_grants: grants,
    files: [],
  };
  return {
    identity: {
      actor: "assigned-buyer-reader",
      tenant: inbox.identity.tenant,
      scopes: ["invoke:mcp", ...grants],
    },
    connection: {
      origin: "http://" + address,
      token,
      recipient: inbox.identity.tenant,
    },
  };
}
