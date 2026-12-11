import { generateKeyPairSync } from "node:crypto";
import { provision } from "../coordinator/session.mjs";
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { resolve, join } from "node:path";
import { prepareCaseWorkspace } from "./case-workspace.mjs";
process.umask(0o077);
if (!process.argv[2])
  throw Error(
    "Usage: node examples/conveyancing/portal/prepare.mjs NEW_DIRECTORY",
  );
const dir = resolve(process.argv[2]);
mkdirSync(dir, { mode: 0o700 });
try {
  writeFileSync(join(dir, ".gitignore"), "*\n", { flag: "wx" });
  await prepareCaseWorkspace(dir, false, process.argv[3] === "--federated");
  const keys = {};
  for (const role of ["buyer", "seller"]) {
    const { privateKey, publicKey } = generateKeyPairSync("ed25519");
    writeFileSync(
      join(dir, "credentials", role + ".pk8"),
      privateKey.export({ type: "pkcs8", format: "der" }),
      { flag: "wx", mode: 0o600 },
    );
    keys[role] = publicKey.export({ type: "spki", format: "pem" });
  }
  provision(join(dir, "coordinator"), keys);
  const authorities = {};
  for (const role of ["buyer", "seller"]) {
    const { publicKey, privateKey } = generateKeyPairSync("ed25519");
    writeFileSync(
      join(dir, "credentials", role + "-lawyer.pk8"),
      privateKey.export({ type: "pkcs8", format: "der" }),
      { flag: "wx", mode: 0o600 },
    );
    authorities[role] = {
      actor: role + "-lawyer",
      case_id: "FG-CONV-001",
      enabled: true,
      publicKey: publicKey.export({ type: "spki", format: "pem" }),
    };
  }
  writeFileSync(
    join(dir, "coordinator", "legal-keys.json"),
    JSON.stringify(authorities),
    { flag: "wx", mode: 0o600 },
  );
  console.log("Private coordinator and role credentials prepared in", dir);
} catch (error) {
  rmSync(dir, { recursive: true, force: true });
  throw error;
}
