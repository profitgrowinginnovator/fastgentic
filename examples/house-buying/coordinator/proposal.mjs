import { proposalRoute } from "../../federation/linked-proposal.mjs";
// The sender runs with buyer-firm authority. Only the signed projection crosses firms.
import { sign, verify, createPublicKey } from "node:crypto";
import { existsSync } from "node:fs";
import { join } from "node:path";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { native, write, read } from "../../travel/runtime.mjs";
import { host } from "./session.mjs";
const protocol = "fastgentic.offer-proposed@1";
function bytes({
  source,
  audience,
  case_id,
  revision,
  price_pence,
  execution,
}) {
  return Buffer.from(
    JSON.stringify([
      protocol,
      source,
      audience,
      case_id,
      revision,
      price_pence,
      execution,
    ]),
  );
}
export async function propose(cwd, key, case_id, baseRevision, price_pence) {
  let service, stopped;
  try {
    if (!existsSync(cwd))
      await native("fastgentic", ["init", cwd, "--example", "buyerfunding"]);
    await native(
      "fastgentic",
      ["build", "application.json", "-o", "application.wasm"],
      { cwd },
    );
    service = spawn(
      "fastgentic",
      ["run", "application.wasm", "--profile", "local"],
      { cwd, stdio: ["ignore", "pipe", "inherit"] },
    );
    stopped = once(service, "exit");
    await Promise.race([
      once(service.stdout, "data", { signal: AbortSignal.timeout(120000) }),
      stopped.then(() => {
        throw Error("Buyer service exited before readiness");
      }),
    ]);
    write(join(cwd, "request.json"), {
      case_id,
      revision: baseRevision,
      price_pence,
    });
    let r = await native(
      "fastgentic",
      [
        "invoke",
        "buyerfunding.offer_propose_revision",
        "--input",
        "request.json",
      ],
      { cwd },
    );
    for (let i = 0; i < 16 && r.status === "runnable"; i++)
      r = await native("fastgentic", ["resume", r.execution], { cwd });
    if (r.status !== "completed") throw Error("Buyer proposal failed");
    const row = JSON.parse(r.output_json);
    if (
      row.status !== "proposed" ||
      row.case_id !== case_id ||
      row.revision !== baseRevision + 1 ||
      row.price_pence !== price_pence
    )
      throw Error("Unexpected signed application output");
    return signProposal(row, r.execution, key);
  } finally {
    if (service && service.exitCode === null && service.signalCode === null) {
      service.kill();
      const timer = setTimeout(() => service.kill("SIGKILL"), 5000);
      try {
        await stopped;
      } finally {
        clearTimeout(timer);
      }
    }
  }
}
export function signProposal(row, execution, key) {
  if (
    row.status !== "proposed" ||
    !Number.isSafeInteger(row.price_pence) ||
    !Number.isSafeInteger(row.revision)
  )
    throw Error("Invalid buyer firm proposal");
  const envelope = {
    source: "buyer-firm",
    audience: "coordinator",
    case_id: row.case_id,
    revision: row.revision,
    price_pence: row.price_pence,
    execution,
  };
  return {
    ...envelope,
    signature: sign(null, bytes(envelope), key).toString("base64"),
  };
}
export async function receive(dir, envelope, apply) {
  const authority = read(join(dir, "proposal-authority.json"));
  const {
    source,
    audience,
    case_id,
    revision,
    price_pence,
    execution,
    signature,
  } = envelope;
  if (
    !authority.enabled ||
    source !== authority.source ||
    audience !== "coordinator" ||
    case_id !== authority.case_id ||
    !Number.isSafeInteger(revision) ||
    revision < 2 ||
    !Number.isSafeInteger(price_pence) ||
    price_pence < 1 ||
    typeof execution !== "string" ||
    !/^(?:(?:local|resident)-[0-9]+-[0-9]+|gateway-[a-f0-9]{64})$/.test(execution) ||
    typeof signature !== "string" ||
    !verify(
      null,
      bytes(envelope),
      createPublicKey(authority.key),
      Buffer.from(signature, "base64"),
    )
  )
    throw Error("Unauthorised proposal");
  if (apply) return apply({ case_id, revision, price_pence }, execution);
  const intakeRoute = proposalRoute(read(join(dir, "deployment.json")).routes);
  const linked = intakeRoute !== "receive_proposal";
  const route = intakeRoute;
  const terms = { case_id, revision, price_pence };
  let r = await host(
    dir,
    "run",
    "buyerfirm",
    route,
    "coordinator." + route + "@1",
    linked ? { ...terms, proposal_id: execution } : terms,
  );
  for (let i = 0; i < 16 && r.status === "runnable"; i++)
    r = await host(dir, "resume", "buyerfirm", r.execution);
  if (r.status !== "completed")
    throw Error("Proposal delivery failed: " + r.failure);
  const receipt = JSON.parse(r.output_json);
  if (route === "record_buyer_offer") {
    if (receipt.proposal_id !== execution)
      throw Error("Different proposal receipt");
    return terms;
  }
  return receipt;
}
