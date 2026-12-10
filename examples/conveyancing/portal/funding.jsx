import React, { useEffect, useRef, useState } from "react";
import { FastgenticRecordDetail } from "@fastgentic/react";
const presentation = {
  component: "RecordDetail@1",
  title: "Funding breakdown",
  fields: [
    { field: "revision", label: "Offer revision", format: "integer" },
    { field: "status", label: "Offer status", format: "text" },
    { field: "price_pence", label: "Price", format: "gbp-pence" },
    { field: "confirmed_pence", label: "Confirmed funds", format: "gbp-pence" },
    { field: "balance_pence", label: "Still to confirm", format: "gbp-pence" },
    { field: "funding_status", label: "Funding status", format: "text" },
  ],
};
export function Funding({ session }) {
  const [entry, setEntry] = useState(null),
    [err, setErr] = useState(""),
    [busy, setBusy] = useState(false),
    [price, setPrice] = useState("");
  const active = useRef(null);
  useEffect(() => () => active.current?.abort(), []);
  async function view(revision, propose = false) {
    if (active.current) return;
    const controller = new AbortController();
    active.current = controller;
    setBusy(true);
    setErr("");
    setEntry(null);
    async function invoke(capability, input) {
      let r = await session.client.invoke(
        {
          application: "buyerfunding",
          capability,
          input: { case_id: "FG-CONV-001", ...input },
        },
        controller.signal,
      );
      for (let i = 0; r.status === "runnable" && i < 12; i++)
        r = await session.client.resume(r.execution, controller.signal);
      if (r.status !== "completed") throw Error("Execution incomplete");
      return { row: JSON.parse(r.output_json), receipt: r.execution };
    }
    try {
      if (propose) {
        if (!/^\d{1,9}(\.\d{1,2})?$/.test(price)) throw Error("Invalid price");
        const [pounds, pence = ""] = price.split(".");
        const amount = Number(pounds) * 100 + Number(pence.padEnd(2, "0"));
        const result = await invoke("offer_propose_revision", {
          revision,
          price_pence: amount,
        });
        revision = result.row.revision;
      }
      const result = await invoke("settlement_calculate", { revision });
      if (!controller.signal.aborted) setEntry(result);
    } catch {
      if (!controller.signal.aborted)
        setErr(
          "This revision could not be retrieved. Read the accepted offer to check the current position.",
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
      <h1>Buyer funding</h1>
      <div className="controls">
        <button disabled={busy} onClick={() => void view(1)}>
          Read accepted offer
        </button>
        <button disabled={busy} onClick={() => void view(2)}>
          Read survey proposal
        </button>
      </div>
      {busy && <p role="status">Retrieving the funding record…</p>}
      {err && <p role="alert">{err}</p>}
      {entry && (
        <>
          <FastgenticRecordDetail spec={presentation} record={entry.row} />
          <p>
            Receipt <code>{entry.receipt}</code>
          </p>
          {entry.row.status === "accepted" &&
            session.routes.includes("buyerfunding.offer_propose_revision") && (
              <form
                onSubmit={(e) => {
                  e.preventDefault();
                  void view(entry.row.revision, true);
                }}
              >
                <label>
                  Proposed price in pounds
                  <input
                    required
                    inputMode="decimal"
                    pattern="[0-9]{1,9}([.][0-9]{1,2})?"
                    value={price}
                    onChange={(e) => setPrice(e.target.value)}
                  />
                </label>
                <button disabled={busy}>Submit survey proposal</button>
              </form>
            )}
        </>
      )}
    </section>
  );
}
