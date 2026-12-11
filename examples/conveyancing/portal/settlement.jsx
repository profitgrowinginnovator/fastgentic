import React, { useEffect, useRef, useState } from "react";
import {
  FastgenticDynamicForm,
  FastgenticFinancialBreakdown,
} from "@fastgentic/react";
const fields = [
  ["lender", "Mortgage advance"],
  ["fees", "Buyer fees"],
  ["deposit", "Deposit already paid"],
  ["redemption", "Seller mortgage redemption"],
];
const form = {
  component: "DynamicForm@1",
  action: "reconcile",
  title: "Reconcile settlement",
  submitLabel: "Confirm settlement figures",
  fields: fields.map(([id, label]) => ({
    id,
    label: label + " in pounds",
    type: "text",
    maxLength: 14,
  })),
};
function pence(text) {
  if (!/^(0|[1-9][0-9]{0,9})(?:\.[0-9]{1,2})?$/.test(text)) throw Error();
  const [whole, part = ""] = text.split(".");
  const amount = Number(whole) * 100 + Number(part.padEnd(2, "0"));
  if (amount > 100000000000) throw Error();
  return amount;
}
export function Settlement({ session, record }) {
  const [busy, setBusy] = useState(false),
    [receipt, setReceipt] = useState(null),
    [error, setError] = useState("");
  const active = useRef(null);
  useEffect(() => () => active.current?.abort(), []);
  async function reconcile(values) {
    if (active.current) return;
    const c = new AbortController();
    active.current = c;
    setBusy(true);
    setError("");
    try {
      const terms = Object.fromEntries(
        fields.map(([id]) => [id, pence(values[id])]),
      );
      terms.buyer = record.price_pence - terms.lender + terms.fees;
      terms.proceeds = record.price_pence - terms.redemption;
      if (terms.proceeds < 0 || terms.buyer - terms.fees < terms.deposit)
        throw Error();
      const input = {
        case_id: record.case_id,
        revision: record.revision,
        ...terms,
      };
      const result = await session.client.invoke(
        { application: "coordinator", capability: "reconcile", input },
        c.signal,
      );
      if (result.status !== "completed") throw Error();
      const row = JSON.parse(result.output_json);
      if (!Object.entries(input).every(([k, v]) => row[k] === v)) throw Error();
      if (!c.signal.aborted) setReceipt({ id: result.execution, row });
    } catch {
      if (!c.signal.aborted)
        setError(
          "Could not reconcile these figures. Check the accepted offer, mortgage, fees and deposit. An existing statement must match exactly.",
        );
    } finally {
      if (!c.signal.aborted) {
        active.current = null;
        setBusy(false);
      }
    }
  }
  return (
    <section aria-label="Settlement clerk">
      <FastgenticDynamicForm
        spec={form}
        initial={{}}
        commands={{ reconcile }}
        busy={busy || record.stage !== "pre_exchange"}
      />
      {receipt && (
        <>
          <FastgenticFinancialBreakdown
            spec={{
              component: "FinancialBreakdown@1",
              title: "Reconciled settlement",
              currency: "GBP",
              lines: [
                { field: "buyer", label: "Buyer contribution including fees" },
                { field: "proceeds", label: "Seller proceeds" },
              ],
            }}
            record={receipt.row}
          />
          <p>
            Settlement receipt <samp>{receipt.id}</samp>
          </p>
        </>
      )}
      {error && <p role="alert">{error}</p>}
    </section>
  );
}
