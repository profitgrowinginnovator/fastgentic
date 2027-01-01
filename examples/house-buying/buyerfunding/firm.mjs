import { installAttestations } from "../../../sdk/tests/record-attestations.mjs";
// Restricted buyer profile. Staff-only record routes are absent from the public CLI template.
import assert from "node:assert/strict";
import { cpSync, mkdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { deployFirm, host } from "../deploy.mjs";
import { read, write, sha } from "../../travel/runtime.mjs";
const source = fileURLToPath(new URL("./", import.meta.url));
export async function buyerFirm(
  dir,
  authoring,
  workspaceParticipants,
  extendProfile,
  configureInfrastructure,
) {
  mkdirSync(authoring);
  const def = read(join(source, "application.json")),
    caps = def.capabilities;
  cpSync(join(source, "schema.sql"), join(authoring, "schema.sql"));
  cpSync(join(source, "statements"), join(authoring, "statements"), {
    recursive: true,
  });
  installAttestations(
    join(authoring, "statements"),
    caps,
    read(join(source, "attestations.json")),
  );
  if (extendProfile) extendProfile(authoring, def);
  write(join(authoring, "application.json"), {
    ...def,
    $include: ["records.json"],
    capabilities: Object.fromEntries(
      Object.entries(caps).filter(([, v]) => v.kind !== "fastgentic.sor@1"),
    ),
  });
  write(join(authoring, "records.json"), {
    capabilities: Object.fromEntries(
      Object.entries(caps).filter(([, v]) => v.kind === "fastgentic.sor@1"),
    ),
  });
  const tenant = "willow-buyer-firm";
  const identity = (actor, routes) => ({
    actor,
    tenant,
    scopes: [
      ...new Set(
        routes.flatMap((route) => [
          "invoke:" + route,
          ...caps[route].permissions,
        ]),
      ),
    ],
  });
  const identities = {
    reviewer: identity("buyer-conveyancer", [
      "review_requirement",
      "clear_finding",
      "buyer_readiness",
    ]),
    specialist: identity("gift-review-specialist", ["clear_gift"]),
    finance: identity("funding-verifier", [
      "confirm_source",
      "settlement_calculate",
    ]),
    negotiator: identity("buyer-negotiator", ["offer_propose_revision"]),
    store: {
      tenant,
      actor: "store",
      scopes: ["invoke:state", "execution-store.manage", "fs:state"],
    },
  };
  if (workspaceParticipants)
    Object.assign(identities, workspaceParticipants(tenant, caps));
  await deployFirm(dir, authoring, tenant, identities, configureInfrastructure);
  return async (actor, route, input) => {
    const r = await host(
      dir,
      "run",
      actor,
      route,
      "buyerfunding." + route + "@1",
      input,
    );
    if (r.status !== "completed")
      throw Error("Buyer firm failed: " + r.failure);
    return { execution: r.execution, row: JSON.parse(r.output_json) };
  };
}
export async function verifyBuyer(call, base, price, review, seller, aml) {
  assert.equal(review.case_id, base.case_id);
  assert.equal(seller.case_id, base.case_id);
  assert.equal(aml.worker, "aml");
  assert.equal(aml.status, "draft");
  assert.equal(aml.digest, sha(Buffer.from(aml.text)));
  assert.notEqual(review.peer, review.reviewer);
  assert.equal(seller.certificate.status, "closed");
  assert.equal(seller.covenant.status, "closed");
  const manifest = read(join(source, "../knowledge/documents/index.json"));
  for (const [id, evidence] of [
    ["certificate", seller.certificate],
    ["covenant-consent", seller.covenant],
  ]) {
    const doc = manifest.find((d) => d.id === id);
    assert.equal(
      sha(readFileSync(join(source, "../knowledge/documents", doc.path))),
      evidence.evidence,
    );
  }
  assert.equal(
    (await call("reviewer", "buyer_readiness", base)).row.status,
    "blocked",
  );
  for (const [sourceName, amount] of [
    ["mortgage", 50000000],
    ["gift", 2500000],
    ["savings", price - 52500000],
  ]) {
    const document =
      sourceName +
      (base.revision === 2 && sourceName !== "gift" ? "-revised" : "");
    const proof = manifest.find((d) => d.id === document);
    const evidence = sha(
      readFileSync(join(source, "../knowledge/documents", proof.path)),
    );
    assert.equal(evidence, proof.sha256);
    const confirmation = await call("finance", "confirm_source", {
      ...base,
      source: sourceName,
      amount_pence: amount,
      evidence,
    });
    assert.equal(confirmation.row.evidence, evidence);
  }
  const evidence = {
    missing_certificate: seller.certificate,
    covenant_consent: seller.covenant,
    gifted_deposit: aml.digest,
  };
  for (const [finding, support] of Object.entries(evidence)) {
    const { row } = await call("reviewer", "review_requirement", {
      ...base,
      finding,
    });
    const attestation = sha(
      Buffer.from(
        JSON.stringify([
          base.case_id,
          base.revision,
          review.task,
          review.original,
          review.reviewed,
          review.reviewer,
          review.peer,
          finding,
          support,
        ]),
      ),
    );
    const gift = finding === "gifted_deposit";
    const actor = gift ? "specialist" : "reviewer";
    const action = gift ? "clear_gift" : "clear_finding";
    if (gift)
      await assert.rejects(
        call("reviewer", "clear_finding", {
          ...base,
          finding,
          version: row.version,
          digest: row.digest,
          attestation,
        }),
        /conflict/i,
      );
    await assert.rejects(
      call(actor, action, {
        ...base,
        finding,
        version: row.version + 1,
        digest: row.digest,
        attestation,
      }),
      /conflict/i,
    );
    await call(actor, action, {
      ...base,
      finding,
      version: row.version,
      digest: row.digest,
      attestation,
    });
  }
  const result = await call("reviewer", "buyer_readiness", base);
  assert.equal(result.row.status, "ready");
  assert.equal(result.row.required_reviews, 3);
  assert.equal(result.row.verified_sources, 3);
  return result;
}
