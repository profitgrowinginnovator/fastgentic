import React, { useEffect, useRef, useState } from "react";
import {
  FastgenticTaskActions,
  FastgenticOfferComparison,
} from "@fastgentic/react";
import { offerMessage } from "../coordinator/offer-message.mjs";
const decisions = {
  component: "TaskActions@1",
  label: "Price instruction",
  items: [
    { action: "accept", label: "Sign acceptance" },
    { action: "decline", label: "Sign rejection" },
  ],
};
export function OfferDecision({ session, accepted }) {
  const [offer, setOffer] = useState(null),
    [key, setKey] = useState(null),
    [receipt, setReceipt] = useState(""),
    [outcome, setOutcome] = useState(""),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false);
  const active = useRef(null);
  useEffect(() => () => active.current?.abort(), []);
  const role = session.actor;
  async function act(choice) {
    if (active.current) return;
    const controller = new AbortController();
    active.current = controller;
    setBusy(true);
    setError("");
    if (choice !== "receipt") {
      setReceipt("");
      setOutcome("");
    }
    const run = async (suffix, input) => {
      const r = await session.client.invoke(
        {
          application: "coordinator",
          capability: role + "_offer_" + suffix,
          input,
        },
        controller.signal,
      );
      if (r.status !== "completed") throw Error("Request unavailable");
      return JSON.parse(r.output_json);
    };
    try {
      if (choice === "receipt") {
        let r;
        for (let attempt = 0; attempt < 5; attempt++) {
          try {
            r = await run("receipt", { event_id: receipt });
            break;
          } catch (error) {
            if (
              controller.signal.aborted ||
              ![422, 429, 503, 504].includes(error.status) ||
              attempt === 4
            )
              throw error;
            await new Promise((resolve) =>
              setTimeout(resolve, 500 * (attempt + 1)),
            );
          }
        }
        if (
          r.event_id !== receipt ||
          !["queued", "rejected", "delivered"].includes(r.outcome)
        )
          throw Error("Invalid receipt");
        if (!controller.signal.aborted) setOutcome(r.outcome);
      } else if (!choice) {
        setOffer(null);
        setKey(null);
        const prompt = await run("request", { case_id: "FG-CONV-001" });
        if (
          prompt.role !== role ||
          prompt.case_id !== "FG-CONV-001" ||
          !Number.isSafeInteger(prompt.price_pence) ||
          prompt.price_pence <= 0 ||
          !Number.isSafeInteger(prompt.expires) ||
          prompt.expires <= Date.now()
        )
          throw Error("Expired request");
        if (!controller.signal.aborted) setOffer(prompt);
      } else {
        if (
          !offer ||
          offer.case_id !== accepted.case_id ||
          offer.offer_revision <= accepted.revision ||
          !key ||
          key.size > 256 ||
          !["accept", "decline"].includes(choice)
        )
          throw Error("Invalid key or decision");
        const privateKey = await crypto.subtle.importKey(
          "pkcs8",
          await key.arrayBuffer(),
          { name: "Ed25519" },
          false,
          ["sign"],
        );
        const decision = {
          ...offer,
          tenant: "local",
          subscription: role + "_acceptance",
          event_id: crypto.randomUUID(),
          choice,
          expires: Math.min(Date.now() + 300000, offer.expires),
        };
        if (decision.expires <= Date.now()) throw Error("Expired request");
        const signed = await crypto.subtle.sign(
          "Ed25519",
          privateKey,
          new TextEncoder().encode(offerMessage(decision)),
        );
        const result = await run("response", {
          execution: offer.execution,
          revision: offer.revision,
          event_id: decision.event_id,
          envelope: JSON.stringify({
            ...decision,
            signature: btoa(String.fromCharCode(...new Uint8Array(signed))),
          }),
        });
        if (result.event_id !== decision.event_id)
          throw Error("Invalid receipt");
        if (!controller.signal.aborted) {
          setReceipt(result.event_id);
          setOffer(null);
          setKey(null);
        }
      }
    } catch {
      if (!controller.signal.aborted)
        setError(
          choice === "receipt"
            ? "Delivery status is temporarily unavailable. Check instruction delivery again."
            : choice
              ? "Instruction could not be queued. Check the signing key and refresh the proposal."
              : "No current proposal is available for your signature.",
        );
    } finally {
      if (!controller.signal.aborted) {
        active.current = null;
        setBusy(false);
      }
    }
  }
  return (
    <section aria-busy={busy}>
      <h2>Price instruction</h2>
      <button disabled={busy} onClick={() => void act()}>
        Check proposed price
      </button>
      {offer && (
        <>
          <FastgenticOfferComparison
            spec={{
              component: "OfferComparison@1",
              title: "Compare offer terms",
              acceptedLabel: "Accepted terms",
              proposedLabel: "Proposed terms",
              fields: [
                { field: "price_pence", label: "Price", format: "gbp-pence" },
              ],
            }}
            accepted={{ revision: accepted.revision, values: accepted }}
            proposed={{ revision: offer.offer_revision, values: offer }}
          />
          <label>
            Personal signing key
            <input
              type="file"
              onChange={(e) => setKey(e.target.files[0] ?? null)}
            />
          </label>
          <FastgenticTaskActions
            spec={decisions}
            busy={
              busy ||
              !key ||
              offer.case_id !== accepted.case_id ||
              offer.offer_revision <= accepted.revision
            }
            commands={{
              accept: () => void act("accept"),
              decline: () => void act("decline"),
            }}
          />
        </>
      )}
      {receipt && (
        <p role="status">
          Signed instruction queued · <samp>{receipt}</samp>
        </p>
      )}
      {receipt && (
        <button disabled={busy} onClick={() => void act("receipt")}>
          Check instruction delivery
        </button>
      )}
      {outcome && <p>Delivery status · {outcome}</p>}
      {error && <p role="alert">{error}</p>}
    </section>
  );
}
