import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { buyerFirm } from "../buyerfunding/firm.mjs";
import { installGiftRecords } from "./gift-records.mjs";
import { participants } from "./credentials.mjs";
import { write } from "../../travel/runtime.mjs";
process.umask(0o077);
if (!process.argv[2]) throw Error("Supply a new private workspace directory");
const work = resolve(process.argv[2]),
  firm = join(work, "buyerfunding"),
  stage = join(work, "authoring");
mkdirSync(work, { mode: 0o700 });
try {
  writeFileSync(join(work, ".gitignore"), "*\n");
  const read = "settlement_calculate",
    propose = "offer_propose_revision";
  await buyerFirm(
    firm,
    stage,
    (tenant, caps) =>
      participants(
        work,
        tenant,
        {
          buyer: { actor: "sarah", routes: [read, "upload_gift"] },
          buyer_firm: {
            actor: "buyer-conveyancer",
            routes: [read, propose, "read_gift"],
          },
        },
        caps,
      ),
    installGiftRecords,
  );
  write(join(firm, "profile.json"), {
    actor: "operator",
    workspace_deployment: "deployment.json",
    components: ["RecordDetail@1"],
    public: Object.fromEntries(
      [read, propose, "upload_gift", "read_gift"].map((r) => [
        "buyerfunding." + r,
        [r, "buyerfunding." + r + "@1"],
      ]),
    ),
  });
  console.log("Private buyer funding workspace ready", work);
} catch (error) {
  rmSync(work, { recursive: true, force: true });
  throw error;
} finally {
  rmSync(stage, { recursive: true, force: true });
}
