import { FastgenticFileUpload } from "@fastgentic/react";
import { FundingReview } from "./funding-review.jsx";
import { SourceConfirmation } from "./funding-source.jsx";
import { GiftInbox } from "./gift-inbox.jsx";
import React, { useEffect, useRef, useState } from "react";
import {
  FastgenticRecordDetail,
  FastgenticFinancialBreakdown,
} from "@fastgentic/react";
const presentation = {
  component: "RecordDetail@1",
  title: "Offer details",
  fields: [
    { field: "revision", label: "Offer revision", format: "integer" },
    { field: "status", label: "Offer status", format: "text" },
    { field: "funding_status", label: "Funding status", format: "text" },
  ],
};
const breakdown = {
  component: "FinancialBreakdown@1",
  title: "Funding breakdown",
  currency: "GBP",
  lines: [
    { field: "price_pence", label: "Price" },
    { field: "confirmed_pence", label: "Allocated funding" },
    { field: "balance_pence", label: "Amount still to allocate" },
  ],
};
async function invoke(session, signal, capability, input) {
  let r = await session.client.invoke(
    {
      application: "buyerfunding",
      capability,
      input: { case_id: "FG-CONV-001", ...input },
    },
    signal,
  );
  for (let i = 0; r.status === "runnable" && i < 12; i++)
    r = await session.client.resume(r.execution, signal);
  if (r.status !== "completed") throw Error("Execution incomplete");
  return { row: JSON.parse(r.output_json), receipt: r.execution };
}
const readiness = {
  component: "RecordDetail@1",
  title: "Private buyer-firm clearance",
  fields: [
    { field: "status", label: "Clearance", format: "text" },
    {
      field: "verified_sources",
      label: "Verified funding sources",
      format: "integer",
    },
    { field: "cleared_reviews", label: "Cleared reviews", format: "integer" },
    { field: "required_reviews", label: "Required reviews", format: "integer" },
  ],
};
export function Funding({ session }) {
  const [entry, setEntry] = useState(null),
    [err, setErr] = useState(""),
    [busy, setBusy] = useState(false),
    [price, setPrice] = useState(""),
    [proposalReceipt, setProposalReceipt] = useState(null);
  const active = useRef(null);
  useEffect(() => () => active.current?.abort(), []);
  async function view(revision, propose = false) {
    if (active.current) return;
    const controller = new AbortController();
    active.current = controller;
    setBusy(true);
    setErr("");
    setEntry(null);
    try {
      let confirmed;
      if (revision === undefined) {
        if (session.routes.includes("buyerfunding.current_funding_offer")) {
          confirmed = (
            await invoke(
              session,
              controller.signal,
              "current_funding_offer",
              {},
            )
          ).row;
          revision = confirmed.revision;
        } else revision = 1;
      }
      if (propose) {
        if (!/^\d{1,9}(\.\d{1,2})?$/.test(price)) throw Error("Invalid price");
        const [pounds, pence = ""] = price.split(".");
        const amount = Number(pounds) * 100 + Number(pence.padEnd(2, "0"));
        const result = await invoke(
          session,
          controller.signal,
          "offer_propose_revision",
          {
            revision,
            price_pence: amount,
          },
        );
        revision = result.row.revision;
        if (!controller.signal.aborted) setProposalReceipt(result.receipt);
      }
      const result = await invoke(
        session,
        controller.signal,
        "settlement_calculate",
        { revision },
      );
      if (confirmed) {
        if (
          result.row.revision !== confirmed.revision ||
          result.row.price_pence !== confirmed.price_pence
        )
          throw Error("Funding record no longer matches the accepted price");
        result.row.status = confirmed.status;
      }
      if (session.routes.includes("buyerfunding.buyer_readiness")) {
        result.readiness = await invoke(
          session,
          controller.signal,
          "buyer_readiness",
          { revision },
        );
      }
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
      {session.routes.includes("buyerfunding.read_gift") && (
        <GiftInbox session={session} />
      )}
      <div className="controls">
        <button disabled={busy} onClick={() => void view()}>
          Read accepted offer
        </button>
        <button disabled={busy} onClick={() => void view(2)}>
          Read survey proposal
        </button>
      </div>
      {busy && <p role="status">Retrieving the funding record…</p>}
      {proposalReceipt && (
        <p>
          Buyer-firm proposal execution <samp>{proposalReceipt}</samp>
        </p>
      )}
      {err && <p role="alert">{err}</p>}
      {entry && (
        <>
          <FastgenticRecordDetail spec={presentation} record={entry.row} />
          <FastgenticFinancialBreakdown spec={breakdown} record={entry.row} />
          {entry.row.status === "accepted" &&
            session.routes.includes("buyerfunding.confirm_source") && (
              <SourceConfirmation
                key={entry.row.revision}
                revision={entry.row.revision}
                confirm={(input, signal) =>
                  invoke(session, signal, "confirm_source", input)
                }
              />
            )}
          {entry.row.status === "accepted" &&
            session.routes.some((route) =>
              [
                "buyerfunding.clear_finding",
                "buyerfunding.clear_gift",
              ].includes(route),
            ) && (
              <FundingReview
                key={entry.row.revision}
                revision={entry.row.revision}
                gift={session.routes.includes("buyerfunding.clear_gift")}
                invoke={(route, input, signal) =>
                  invoke(session, signal, route, input)
                }
              />
            )}
          {entry.readiness && (
            <FastgenticRecordDetail
              spec={readiness}
              record={entry.readiness.row}
            />
          )}
          {entry.row.status === "accepted" && entry.row.revision === 1 && (
            <Gift session={session} revision={entry.row.revision} />
          )}
          <p>
            Receipt <code>{entry.receipt}</code>
          </p>
          {entry.row.status === "accepted" &&
            entry.row.revision === 1 &&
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

function hex(bytes) {
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
}
function Gift({ session, revision }) {
  const upload = session.routes.includes("buyerfunding.upload_gift");
  const read = session.routes.includes("buyerfunding.read_gift");
  const [file, setFile] = useState(null),
    [state, setState] = useState(null),
    [busy, setBusy] = useState(false);
  const active = useRef(null);
  useEffect(() => () => active.current?.abort(), []);
  if (!upload && !read) return null;
  async function submit() {
    if (active.current) return;
    const controller = new AbortController();
    active.current = controller;
    setBusy(true);
    setState(null);
    try {
      let bytes;
      let input = { revision };
      if (upload) {
        if (!file || file.size === 0 || file.size > 2048)
          throw Error("Invalid document size");
        bytes = new Uint8Array(await file.arrayBuffer());
        input.data_hex = hex(bytes);
      }
      const result = await invoke(
        session,
        controller.signal,
        upload ? "upload_gift" : "read_gift",
        input,
      );
      if (!upload) {
        if (!/^(?:[a-f0-9]{2}){1,2048}$/.test(result.row.data_hex))
          throw Error("Invalid document");
        bytes = Uint8Array.from(result.row.data_hex.match(/../g), (b) =>
          parseInt(b, 16),
        );
      }
      if (
        hex(new Uint8Array(await crypto.subtle.digest("SHA-256", bytes))) !==
        result.row.digest
      )
        throw Error("Digest mismatch");
      if (!controller.signal.aborted)
        setState({
          receipt: result.receipt,
          text: upload
            ? null
            : new TextDecoder("utf-8", { fatal: true }).decode(bytes),
        });
    } catch {
      if (!controller.signal.aborted) setState({ error: true });
    } finally {
      if (!controller.signal.aborted) {
        active.current = null;
        setBusy(false);
      }
    }
  }
  return (
    <section aria-label="Gifted deposit evidence" aria-busy={busy}>
      <h2>Gifted deposit evidence</h2>
      {upload && (
        <FastgenticFileUpload
          spec={{
            component: "FileUpload@1",
            label: "Fictional gift declaration",
            extensions: [".md"],
            maxBytes: 2048,
          }}
          disabled={busy}
          onSelect={(file) => {
            setState(null);
            setFile(file);
          }}
        />
      )}
      <button
        disabled={busy || (upload && !file)}
        onClick={() => void submit()}
      >
        {upload ? "Submit gift evidence" : "Read submitted declaration"}
      </button>
      {busy && <p role="status">Checking the private declaration…</p>}
      {state?.error && (
        <p role="alert">
          {upload
            ? "Upload rejected. Select the supplied fictional gift.md for this offer."
            : "No verified gift declaration is available for this offer."}
        </p>
      )}
      {state?.receipt && (
        <p>
          Gift evidence receipt <samp>{state.receipt}</samp>
        </p>
      )}
      {state?.text && (
        <pre style={{ whiteSpace: "pre-wrap" }}>{state.text}</pre>
      )}
    </section>
  );
}
