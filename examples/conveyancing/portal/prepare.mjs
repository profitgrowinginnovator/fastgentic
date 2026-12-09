// Prepare one private loopback workspace. The operator distributes one credential per role.
import { randomBytes, createHash } from "node:crypto";
import { mkdirSync, mkdtempSync, cpSync, rmSync, writeFileSync } from "node:fs";
import { resolve, join } from "node:path";
import { fileURLToPath } from "node:url";
import { deployFirm } from "../deploy.mjs";
import { read, write } from "../../travel/runtime.mjs";
process.umask(0o077);
const dir = process.argv[2] && resolve(process.argv[2]);
if (!dir)
  throw Error(
    "Usage: node examples/conveyancing/portal/prepare.mjs NEW_DIRECTORY",
  );
const source = fileURLToPath(new URL("../coordinator/", import.meta.url));
mkdirSync(dir, { mode: 0o700 });
writeFileSync(join(dir, ".gitignore"), "*\n", { flag: "wx" });
const stage = mkdtempSync(join(dir, "authoring-"));
try {
  const records = read(join(source, "records.json")).capabilities;
  const projection = structuredClone(records.case_status);
  projection.permissions = projection.permissions
    .map((s) => s.replace("case_status_get", "assigned_case_get"))
    .sort();
  projection.config.statements[0].id = "assigned_case_get";
  const caps = { create_case: records.create_case, assigned_case: projection };
  write(join(stage, "application.json"), {
    schema_version: "1.0",
    application_id: "coordinator",
    version: "0.3.0",
    $include: ["records.json"],
    capabilities: {},
    exports: Object.fromEntries(
      Object.keys(caps).map((k) => [k, { protocols: [] }]),
    ),
  });
  write(join(stage, "records.json"), { capabilities: caps });
  mkdirSync(join(stage, "statements"));
  cpSync(join(source, "schema.sql"), join(stage, "schema.sql"));
  for (const id of ["create_case_set", "create_case_get"])
    cpSync(
      join(source, "statements", id + ".sql"),
      join(stage, "statements", id + ".sql"),
    );
  cpSync(
    fileURLToPath(new URL("assigned_case_get.sql", import.meta.url)),
    join(stage, "statements/assigned_case_get.sql"),
  );
  const tenant = "willow-demo",
    roles = {
      buyer: "sarah",
      seller: "james",
      buyer_firm: "buyer-conveyancer",
      seller_firm: "seller-conveyancer",
      estate_agent: "estate-agent",
    };
  const identities = {
    operator: { actor: "operator", tenant, scopes: [] },
    store: {
      actor: "store",
      tenant,
      scopes: ["invoke:state", "execution-store.manage", "fs:state"],
    },
  };
  const digests = {};
  mkdirSync(join(dir, "credentials"), { mode: 0o700 });
  for (const [role, actor] of Object.entries(roles)) {
    const routes =
      role === "estate_agent"
        ? ["assigned_case", "create_case"]
        : ["assigned_case"];
    identities[role] = {
      actor,
      tenant,
      scopes: [
        ...new Set(
          routes.flatMap((r) => ["invoke:" + r, ...caps[r].permissions]),
        ),
      ],
    };
    const key = randomBytes(32).toString("hex");
    writeFileSync(join(dir, "credentials", role), key, {
      flag: "wx",
      mode: 0o600,
    });
    digests[role] = createHash("sha256")
      .update("Bearer " + key)
      .digest("hex");
  }
  const firm = join(dir, "coordinator");
  await deployFirm(firm, stage, tenant, identities);
  write(join(dir, "principal-digests.json"), digests);
  write(join(firm, "profile.json"), {
    actor: "operator",
    workspace_deployment: "deployment.json",
    public: Object.fromEntries(
      Object.keys(caps).map((r) => [
        "coordinator." + r,
        [r, "coordinator." + r + "@1"],
      ]),
    ),
    components: ["RecordDetail@1"],
  });
  console.log("Private coordinator and role credentials prepared in", dir);
} catch (error) {
  rmSync(dir, { recursive: true, force: true });
  throw error;
} finally {
  rmSync(stage, { recursive: true, force: true });
}
