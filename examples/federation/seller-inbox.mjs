import { demoExpiry } from "../demo-budget.mjs";
// Create a short-lived loopback inbox for the assigned buyer firm's enquiries.
import { randomBytes } from "node:crypto";
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { assets, sha } from "../travel/runtime.mjs";

export function sellerInbox(tenant, permissions, address = "127.0.0.1:49539") {
  return firmInbox({
    tenant,
    permissions,
    address,
    peer: "buyer-firm",
    target: "raise_enquiry",
    folder: "seller-infrastructure",
  });
}

export function firmInbox({
  tenant,
  permissions,
  address,
  peer,
  target,
  folder,
  route = "a2a",
}) {
  const token = randomBytes(32).toString("hex");
  const grants = [
    "tcp:listen:" + address,
    "http:token-sha256:" + sha(token),
    "delegate:" + target,
    "invoke:" + target,
    ...permissions,
  ];
  return {
    identity: {
      actor: peer,
      tenant,
      scopes: ["invoke:" + route, ...grants],
    },
    infrastructure: {
      expiryMs: demoExpiry(),
      source: join(assets, "pr-19", folder),
      routes: {
        [route]: {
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
