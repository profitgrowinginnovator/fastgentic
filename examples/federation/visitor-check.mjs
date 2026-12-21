import { verifyVisitorTrace } from "./visitor-trace.mjs";
// Drive the same signed proposal through the five-role visitor and its independent peer listeners.
import { spawn } from "node:child_process";
import { setTimeout as delay } from "node:timers/promises";
import { existsSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { approvedReviewEnquiries } from "../house-buying/portal/enquiry-delivery.mjs";
import { query } from "./price-delivery.mjs";
const [directory, bin, recovery] = process.argv.slice(2);
if (
  !bin ||
  (recovery &&
    !["--resume-reviewed", "--resume-negotiation", "--resume-legal"].includes(
      recovery,
    ))
)
  throw Error(
    "Supply a newly prepared federated visitor and the public CLI bin directory",
  );
const root = resolve(directory),
  portal = "../house-buying/portal/";
const firm = join(root, "funding/buyerfunding"),
  estate = join(root, "portfolio"),
  sale = join(root, "sale/coordinator");
const signal = new AbortController();
const stop = () => signal.abort();
for (const name of ["SIGINT", "SIGTERM"]) process.once(name, stop);
async function run(script, ...args) {
  const p = spawn(
    process.execPath,
    [fileURLToPath(new URL(script, import.meta.url)), ...args],
    {
      stdio: "inherit",
      signal: signal.signal,
      timeout: 3600000,
      env: {
        ...process.env,
        FASTGENTIC_PROTOCOL_AUDIT: join(root, "protocol-events.jsonl"),
      },
    },
  );
  await new Promise((ok, fail) => {
    p.on("error", fail);
    p.on("exit", (code, sig) =>
      code === 0 ? ok() : fail(Error(script + " stopped: " + (sig ?? code))),
    );
  });
}
function state(dir) {
  const profile = JSON.parse(readFileSync(join(dir, "deployment.json")));
  const mount = profile.routes.state.files.find(
    (f) => f.scope === "fs:state" && f.guest_path === "/data",
  );
  if (!mount) throw Error("Missing private execution store");
  return join(resolve(dir, mount.path), "executions.sqlite");
}
function execution(dir, route) {
  if (!existsSync(state(dir))) return;
  return query(
    state(dir),
    "SELECT id FROM executions WHERE json_extract(record,'$.route')=? AND json_extract(record,'$.status')='completed' ORDER BY rowid DESC LIMIT 1",
    route,
  )?.id;
}
async function waitForExecution(workspace, route) {
  const deadline = Date.now() + 45 * 60_000;
  while (!signal.signal.aborted && Date.now() < deadline) {
    try {
      const completed = execution(workspace, route);
      if (completed) return completed;
    } catch (error) {
      // The signed writer owns journal recovery. A transient hot journal must not terminate it.
      if (![5, 6, 776].includes(error.errcode)) throw error;
    }
    await delay(1000, undefined, { signal: signal.signal });
  }
  throw Error("Timed out waiting for the signed execution");
}
async function estateIntake() {
  const proposal = await waitForExecution(firm, "offer_propose_revision");
  if (JSON.parse(readFileSync(join(estate,"estatefirm/profile.json"))).parent_deliveries?.receive) {
    const end = Date.now() + 180000;
    while (!signal.signal.aborted && Date.now() < end) {
      if (query(join(estate,"estatefirm/sql/business.sqlite"),
        "SELECT 1 FROM proposal_receipt WHERE proposal_id=?",proposal)) return;
      await delay(500, undefined, { signal: signal.signal });
    }
    throw Error("Missing signed estate proposal receipt");
  }
  await run("./estate-proposal-check.mjs", firm, proposal, estate, "--deliver");
}
async function deliverEnquiries() {
  const legal = join(root, "legal/buyerlegal"),
    seller = join(root, "seller");
  const task = await waitForExecution(legal, "review");
  const { case_id, enquiries, deadline } = approvedReviewEnquiries(legal, task);
  if (recovery === "--resume-reviewed") {
    // The first phase already collected a signed A2A receipt. Reconcile
    // the matching destination records before opening a second listener.
    const database = join(seller, "sellerfirm/sql/business.sqlite");
    const count = query(database,
      "SELECT count(*) AS n FROM question WHERE review_task=?", task).n;
    if (count) {
      if (count !== enquiries.length || !enquiries.every(({ subject, question }) =>
        query(database, "SELECT 1 AS found FROM question WHERE case_id=? AND review_task=? AND subject=? AND question_text=? AND deadline=?",
          case_id, task, subject, question, deadline)?.found === 1))
        throw Error("Seller enquiries differ from the approved buyer review");
      return;
    }
  }
  if (JSON.parse(readFileSync(join(seller,"sellerfirm/profile.json"))).parent_deliveries?.receive) return;
  await Promise.all([
    run("./receive-enquiries.mjs", seller, String(1 + enquiries.length)),
    run("./buyer-enquiry.mjs", legal, task, join(seller, "buyer-peer.json")),
  ]);
}
try {
  await Promise.all([
    run(
      portal + "workbench-browser-check.mjs",
      root,
      resolve(bin),
      recovery ?? "--case-review",
    ),
    estateIntake(),
    ...(recovery === "--resume-negotiation" ? [] : [deliverEnquiries()]),
  ]);
  for (const folder of ["funding", "seller", "portfolio"])
    await run(portal + "build.mjs", join(root, folder, "web"));
  await run(
    "./human-price-check.mjs",
    estate,
    join(root, "funding"),
    join(root, "seller"),
  );
  await run(
    "./human-date-check.mjs",
    estate,
    join(root, "funding"),
    join(root, "seller"),
  );
  await run(portal + "visitor-clearance-check.mjs", root);
  await run(
    "./milestone-delivery-check.mjs",
    sale,
    execution(sale, "record_buyer_offer"),
    execution(sale, "exchange"),
    execution(sale, "complete"),
    estate,
  );
  console.log(JSON.stringify(verifyVisitorTrace(root)));
  console.log(
    "The same visitor transaction completed bilateral readiness, exchange and estate acknowledgement.",
  );
} finally {
  signal.abort();
  for (const name of ["SIGINT", "SIGTERM"]) process.removeListener(name, stop);
}
