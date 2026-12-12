// A local operator transfers signed legal decisions between independently held keys and the coordinator.
import { existsSync, realpathSync, readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { pinVisitorRequest } from "./firm-dossier.mjs";
import { approvalRequest, pinRequest } from "./authority-relay.mjs";
export { approvalRequest };
import { accept } from "../coordinator/legal-authority.mjs";
function load(file) {
  const bytes = readFileSync(file);
  if (bytes.length > 2048) throw Error("Oversized legal instruction");
  return JSON.parse(bytes);
}
if (
  process.argv[1] && existsSync(process.argv[1]) &&
  realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  const [action, dir, role, rev, evidence, file, peerAck] =
    process.argv.slice(2);
  if (action === "visitor-request") {
    if (!evidence || file)
      throw Error(
        "Usage: visitor-request PRIVATE_VISITOR buyer|seller REVISION OUTPUT_FILE",
      );
    const request = await pinVisitorRequest(resolve(dir), role, Number(rev));
    writeFileSync(evidence, JSON.stringify(request), {
      flag: "wx",
      mode: 0o600,
    });
  } else {
    if (!file || !["request", "deliver"].includes(action))
      throw Error(
        "Usage: node exchange-authority.mjs request|deliver COORDINATOR_DIR buyer|seller REVISION VERIFIED_FIRM_EVIDENCE_SHA256 FILE",
      );
    const expected = (action === "request" ? pinRequest : approvalRequest)(
      dir,
      role,
      Number(rev),
      evidence,
    );
    if (action === "request")
      writeFileSync(file, JSON.stringify(expected), {
        flag: "wx",
        mode: 0o600,
      });
    else {
      const v = load(file);
      if (expected.proposal_id) {
        if (!peerAck)
          throw Error(
            "Supply the receiving firm’s signed acknowledgement file",
          );
        v.peer_ack = load(peerAck);
      }
      if (
        !Object.entries(expected).every(
          ([k, val]) => k === "proposal_id" || v[k] === val,
        )
      )
        throw Error(
          "The signed authority does not match the current firm dossier",
        );
      console.log(await accept(dir, v, evidence));
    }
  }
}
