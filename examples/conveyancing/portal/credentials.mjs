import { randomBytes, createHash } from "node:crypto";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { write } from "../../travel/runtime.mjs";
export function participants(dir, tenant, assignments, capabilities) {
  const identities = {
    operator: { actor: "operator", tenant, scopes: [] },
    store: {
      actor: "store",
      tenant,
      scopes: ["invoke:state", "execution-store.manage", "fs:state"],
    },
  };
  for (const [role, { actor, routes }] of Object.entries(assignments)) {
    identities[role] = {
      actor,
      tenant,
      scopes: [
        ...new Set(
          routes.flatMap((r) => [
            "invoke:" + r,
            ...capabilities[r].permissions,
          ]),
        ),
      ],
    };
  }
  issueCredentials(dir, Object.keys(assignments));
  return identities;
}

export function issueCredentials(dir, roles) {
  mkdirSync(join(dir, "credentials"), { mode: 0o700 });
  const digests = {};
  for (const role of roles) {
    const code = randomBytes(32).toString("hex");
    writeFileSync(join(dir, "credentials", role), code, {
      flag: "wx",
      mode: 0o600,
    });
    digests[role] = createHash("sha256")
      .update("Bearer " + code)
      .digest("hex");
  }
  write(join(dir, "principal-digests.json"), digests);
}
