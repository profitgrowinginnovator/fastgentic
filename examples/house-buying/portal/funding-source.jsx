import React, { useEffect, useRef, useState } from "react";
import { FastgenticFileUpload } from "@fastgentic/react";

export function SourceConfirmation({ revision, confirm }) {
  const [source, setSource] = useState("mortgage"),
    [amount, setAmount] = useState(""),
    [file, setFile] = useState(null),
    [busy, setBusy] = useState(false),
    [message, setMessage] = useState(""),
    [error, setError] = useState("");
  const active = useRef(null);
  useEffect(() => () => active.current?.abort(), []);
  async function submit(event) {
    event.preventDefault();
    if (active.current || !file) return;
    const controller = new AbortController();
    active.current = controller;
    setBusy(true);
    setMessage("");
    setError("");
    try {
      if (
        !/^\d{1,9}(\.\d{1,2})?$/.test(amount) ||
        !file.size ||
        file.size > 2048
      )
        throw Error("Invalid evidence");
      const [pounds, pence = ""] = amount.split(".");
      const amount_pence = Number(pounds) * 100 + Number(pence.padEnd(2, "0"));
      const bytes = await file.arrayBuffer();
      const evidence = Array.from(
        new Uint8Array(await crypto.subtle.digest("SHA-256", bytes)),
        (v) => v.toString(16).padStart(2, "0"),
      ).join("");
      if (controller.signal.aborted) return;
      const result = await confirm(
        { revision, source, amount_pence, evidence },
        controller.signal,
      );
      if (
        result.row.evidence !== evidence ||
        result.row.amount_pence !== amount_pence ||
        result.row.revision !== revision ||
        result.row.source !== source
      )
        throw Error("Mismatched receipt");
      if (!controller.signal.aborted)
        setMessage("Funding source confirmed · " + result.receipt);
    } catch {
      if (!controller.signal.aborted)
        setError(
          "Could not confirm this source. Check the accepted revision, document and amount.",
        );
    } finally {
      active.current = null;
      if (!controller.signal.aborted) setBusy(false);
    }
  }
  return (
    <form
      aria-label="Verify funding source"
      onSubmit={submit}
      onChange={() => {
        setMessage("");
        setError("");
      }}
    >
      <fieldset disabled={busy}>
        <legend>Verify funding source</legend>
        <label>
          Funding source
          <select value={source} onChange={(e) => setSource(e.target.value)}>
            <option value="mortgage">Mortgage</option>
            <option value="savings">Savings</option>
            <option value="gift">Gift</option>
          </select>
        </label>
        <label>
          Confirmed amount in pounds
          <input
            required
            inputMode="decimal"
            value={amount}
            onChange={(e) => setAmount(e.target.value)}
          />
        </label>
        <FastgenticFileUpload
          spec={{
            component: "FileUpload@1",
            label: "Funding source document",
            extensions: [".md"],
            maxBytes: 2048,
          }}
          disabled={busy}
          onSelect={setFile}
        />
        <button disabled={!file || !amount}>Confirm funding source</button>
      </fieldset>
      {message && <p role="status">{message}</p>}
      {error && <p role="alert">{error}</p>}
    </form>
  );
}
