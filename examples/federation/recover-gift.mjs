// Resume the ordinary audited gift-review flow from a committed assistant disclosure.
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { host } from "../house-buying/deploy.mjs";
import { query } from "./price-delivery.mjs";
export async function recoverGift(firm, case_id, revision) {
  const row = query(
    join(firm, "sql/business.sqlite"),
    `SELECT g.data_hex,g.digest,g.task FROM gift_submission g JOIN gift_disclosure d USING(case_id,revision,digest)
 WHERE d.case_id=? AND d.revision=? AND d.state='submitted'`,
    case_id,
    revision,
  );
  if (!row) throw Error("No authorised gift submission to reconcile");
  if (row.task) return row.task;
  let state = await host(
    firm,
    "run",
    "gift_processor",
    "upload_gift",
    "buyerfunding.upload_gift@1",
    { case_id, revision, data_hex: row.data_hex },
  );
  for (let n = 0; state.status === "runnable" && n < 16; n++)
    state = await host(firm, "resume", "gift_processor", state.execution);
  if (state.status !== "completed")
    throw Error("Check the pending gift intake execution " + state.execution);
  const result = JSON.parse(state.output_json);
  if (
    result.case_id !== case_id ||
    result.revision !== revision ||
    result.digest !== row.digest ||
    !result.task
  )
    throw Error("Unexpected gift review receipt");
  return result.task;
}
if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  const [firm, caseId, version] = process.argv.slice(2);
  if (!version) throw Error("Supply BUYER_FIRM CASE_ID REVISION");
  console.log(await recoverGift(firm, caseId, Number(version)));
}
