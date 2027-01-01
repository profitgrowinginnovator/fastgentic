import { isExecutionId } from "./execution-id.mjs";
import { proposalRoute } from "../../federation/linked-proposal.mjs";
import { offerMessage } from "./offer-message.mjs";
import { existsSync } from "node:fs";
import { createPublicKey, randomUUID, sign, verify } from "node:crypto";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { DatabaseSync } from "node:sqlite";
import { read, write } from "../../travel/runtime.mjs";
import { deployFirm, host } from "../deploy.mjs";
export { host };
const defaultSource = fileURLToPath(new URL("./", import.meta.url));
const terms = { case_id: "FG-CONV-001", revision: 2, price_pence: 61500000 };
const roles = {
  buyer: { actor: "sarah", subscription: "buyer_acceptance" },
  seller: { actor: "james", subscription: "seller_acceptance" },
};
const tenant = "local",
  contract = "coordinator.agree@1";
export async function prepare(
  dir,
  { source = defaultSource, configureIdentities, createCase = true } = {},
) {
  const records = read(join(source, "records.json")).capabilities;
  const intake = proposalRoute(records);
  const flow = read(join(source, "application.json")).capabilities.agree;
  const identities = {
    engine: {
      actor: "coordinator",
      tenant,
      scopes: ["invoke:agree", "cancel:agree", ...flow.permissions],
    },
    buyerfirm: {
      actor: "buyer-firm-inbox",
      tenant,
      scopes: ["invoke:" + intake, ...records[intake].permissions],
    },
    store: {
      actor: "store",
      tenant,
      scopes: ["invoke:state", "execution-store.manage", "fs:state"],
    },
  };
  for (const [role, { actor, subscription }] of Object.entries(roles))
    identities[role] = { actor, tenant, scopes: ["deliver:" + subscription] };
  const assignments = {
    buyer_lawyer: ["buyer_legal"],
    seller_lawyer: ["seller_legal"],
    settlement_clerk: ["reconcile"],
    funds_verifier: ["confirm_funds"],
    coordinator: [
      "case_status",
      "case_blockers",
      "exchange",
      "set_date",
      "withdraw",
      "escalate",
      "complete",
    ],
    risk_officer: ["report_fraud"],
    independent_verifier: ["verify_payee"],
    clock: ["date_reached"],
    estate_agent: ["create_case", "release_keys"],
    registrar: ["register"],
  };
  for (const [actor, routes] of Object.entries(assignments))
    identities[actor] = {
      actor,
      tenant,
      scopes: [
        ...new Set(
          routes.flatMap((r) => ["invoke:" + r, ...records[r].permissions]),
        ),
      ],
    };
  for (const role of ["buyer", "seller"])
    identities[role].scopes.push(
      "invoke:instruct_" + role,
      ...records["instruct_" + role].permissions,
    );
  const follow = read(join(source, "application.json")).capabilities
    .follow_case;
  identities.coordinator.scopes.push(
    "invoke:follow_case",
    ...follow.permissions,
  );
  const onboarding = read(join(source, "application.json")).capabilities
    .onboard_parties;
  identities.coordinator.scopes.push(
    "invoke:onboard_parties",
    ...onboarding.permissions,
  );
  for (const role of ["buyer", "seller"])
    identities[role].scopes.push("deliver:" + role + "_instructed");
  identities.clock.scopes.push("deliver:completion_due");
  identities.registrar.scopes.push("deliver:registration_ack");
  configureIdentities?.(identities, records);
  await deployFirm(dir, source, tenant, identities, undefined, read(join(defaultSource, "receipts.json")), read(join(defaultSource, "events.json")));
  if (!createCase) return;
  const initial = await host(
    dir,
    "run",
    "estate_agent",
    "create_case",
    "coordinator.create_case@1",
    {
      case_id: terms.case_id,
      title: "DEMO-0001",
      address: "18 Willow Avenue, fictional Surrey",
      price_pence: 62500000,
    },
  );
  if (initial.status !== "completed")
    throw Error("Case creation failed: " + initial.failure);
}
export async function open(dir, offer = terms) {
  const r = await host(dir, "run", "engine", "agree", contract, offer);
  write(join(dir, "offer-" + r.execution + ".json"), offer);
  return r;
}
export function resumeAgreement(dir, run, execution, revision) {
  // The standalone host CLI accepts only the execution ID.
  if (run === host) return host(dir, "resume", "engine", execution);
  return run(dir, "resume", "engine", execution, revision);
}
export async function advance(dir, state, run = host) {
  for (let n = 0; n < 32 && state.status === "runnable"; n++)
    state = await resumeAgreement(dir, run, state.execution, state.revision);
  if (state.status === "runnable") throw Error("Transition budget exhausted");
  return state;
}
// The operator provisions the verifier file. Private signing keys belong to the actors.
export function provision(dir, publicKeys) {
  if (existsSync(join(dir, "actors.json"))) throw Error("Already provisioned");
  const fingerprints = Object.keys(roles).map((role) => {
    const key = createPublicKey(publicKeys[role]);
    if (key.asymmetricKeyType !== "ed25519")
      throw Error("Expected an Ed25519 key for " + role);
    return key.export({ type: "spki", format: "der" }).toString("hex");
  });
  if (new Set(fingerprints).size !== fingerprints.length)
    throw Error("Independent principals require distinct keys");
  write(
    join(dir, "actors.json"),
    Object.fromEntries(
      Object.entries(roles).map(([role, identity]) => [
        role,
        {
          ...identity,
          tenant,
          case_id: terms.case_id,
          enabled: true,
          publicKey: publicKeys[role],
        },
      ]),
    ),
  );
}
const message = (v) => Buffer.from(offerMessage(v));
export function makeDecision(
  role,
  state,
  choice,
  key,
  expires = Date.now() + 60000,
) {
  const vote = {
    role,
    tenant,
    case_id: terms.case_id,
    offer_revision: terms.revision,
    price_pence: terms.price_pence,
    execution: state.execution,
    revision: state.revision,
    subscription: state.subscription,
    event_id: randomUUID(),
    choice,
    expires,
  };
  return {
    ...vote,
    signature: sign(null, message(vote), key).toString("base64"),
  };
}
export async function deliver(dir, v, run = host) {
  if (
    !v ||
    typeof v.role !== "string" ||
    !Number.isSafeInteger(v.revision) ||
    v.revision < 1 ||
    typeof v.signature !== "string" ||
    !/^[0-9a-f-]{36}$/.test(v.event_id)
  )
    throw Error("Invalid decision");
  const actor = Object.hasOwn(roles, v.role)
    ? read(join(dir, "actors.json"))[v.role]
    : null;
  if (
    !actor?.enabled ||
    actor.actor !== roles[v.role].actor ||
    actor.subscription !== v.subscription ||
    actor.case_id !== v.case_id ||
    actor.tenant !== v.tenant ||
    !Number.isSafeInteger(v.expires) ||
    v.expires <= Date.now() ||
    !["accept", "decline"].includes(v.choice) ||
    !isExecutionId(v.execution) ||
    !verify(
      null,
      message(v),
      actor.publicKey,
      Buffer.from(v.signature, "base64"),
    )
  )
    throw Error("Unauthorised decision");
  const offer = read(join(dir, "offer-" + v.execution + ".json"));
  if (
    offer.case_id !== v.case_id ||
    offer.revision !== v.offer_revision ||
    offer.price_pence !== v.price_pence
  )
    throw Error("Offer mismatch");
  // Preserve the signed instruction before delivery. The execution store owns event replay.
  const receipts = new DatabaseSync(join(dir, "signed-decisions.sqlite"));
  try {
    receipts.exec(
      "CREATE TABLE IF NOT EXISTS decision(execution TEXT,event_id TEXT,envelope TEXT NOT NULL,signature TEXT NOT NULL,receipt TEXT,PRIMARY KEY(execution,event_id)) STRICT",
    );
    const envelope = message(v).toString();
    receipts
      .prepare(
        "INSERT INTO decision(execution,event_id,envelope,signature) VALUES(?,?,?,?) ON CONFLICT(execution,event_id) DO NOTHING",
      )
      .run(v.execution, v.event_id, envelope, v.signature);
    const stored = receipts
      .prepare("SELECT * FROM decision WHERE execution=? AND event_id=?")
      .get(v.execution, v.event_id);
    if (stored.envelope !== envelope || stored.signature !== v.signature)
      throw Error("Conflicting signed event");
    if (stored.receipt !== null) return JSON.parse(stored.receipt);
    const result = await run(
      dir,
      "deliver",
      v.role,
      v.execution,
      String(v.revision),
      v.subscription,
      v.event_id,
      { choice: v.choice },
    );
    receipts
      .prepare("UPDATE decision SET receipt=? WHERE execution=? AND event_id=?")
      .run(JSON.stringify(result), v.execution, v.event_id);
    return result;
  } finally {
    receipts.close();
  }
}
