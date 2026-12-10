import React, { useEffect, useRef, useState } from "react";
export function OfferCoordination({ session }) {
  const [offer, setOffer] = useState(null),
    [message, setMessage] = useState(""),
    [busy, setBusy] = useState(false);
  const active = useRef(null);
  useEffect(() => () => active.current?.abort(), []);
  async function run(circulate) {
    if (active.current || (circulate && !offer)) return;
    const controller = new AbortController();
    active.current = controller;
    setBusy(true);
    setMessage("");
    try {
      const input = circulate ? offer : { case_id: "FG-CONV-001" };
      let r = await session.client.invoke(
        {
          application: "estatefirm",
          capability: circulate
            ? "circulate_survey_offer"
            : "pending_survey_offer",
          input,
        },
        controller.signal,
      );
      for (let i = 0; i < 12 && r.status === "runnable"; i++)
        r = await session.client.resume(r.execution, controller.signal);
      if (r.status !== "completed") throw Error("Proposal unavailable");
      const row = JSON.parse(r.output_json);
      if (
        row.case_id !== input.case_id ||
        !Number.isSafeInteger(row.price_pence) ||
        !Number.isSafeInteger(row.revision) ||
        (circulate &&
          (row.price_pence !== offer.price_pence ||
            row.revision !== offer.revision))
      )
        throw Error("Stale proposal");
      if (!controller.signal.aborted) {
        setOffer(circulate ? null : row);
        if (circulate)
          setMessage("Client decisions requested · " + r.execution);
      }
    } catch {
      if (!controller.signal.aborted) {
        setOffer(null);
        setMessage(
          "No matching proposal is available. Check the buyer firm's revised offer.",
        );
      }
    } finally {
      active.current = null;
      if (!controller.signal.aborted) setBusy(false);
    }
  }
  return (
    <section aria-label="Coordinate revised offer">
      <h2>Coordinate revised offer</h2>
      <button disabled={busy} onClick={() => void run(false)}>
        Check survey proposal
      </button>
      {offer && (
        <p>
          Revision {offer.revision} ·{" "}
          {new Intl.NumberFormat("en-GB", {
            style: "currency",
            currency: "GBP",
          }).format(offer.price_pence / 100)}{" "}
          <button disabled={busy} onClick={() => void run(true)}>
            Request both client decisions
          </button>
        </p>
      )}
      {message && <p role="status">{message}</p>}
    </section>
  );
}
