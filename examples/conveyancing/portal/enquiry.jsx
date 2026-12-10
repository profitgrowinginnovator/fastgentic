import { Questionnaire } from "./questionnaire.jsx";
import { FastgenticFileUpload } from "@fastgentic/react";
import React, { useEffect, useRef, useState } from "react";
import {
  FastgenticFinancialBreakdown,
  FastgenticDocumentViewer,
  FastgenticRecordDetail,
} from "@fastgentic/react";
const base = { case_id: "FG-CONV-001", subject: "extension-certificate" };
const spec = {
  component: "RecordDetail@1",
  title: "Evidence request",
  fields: [
    { field: "question_text", format: "text", label: "Requested evidence" },
    { field: "status", format: "text", label: "Enquiry status" },
    { field: "revision", format: "integer", label: "Enquiry revision" },
    { field: "version", format: "integer", label: "Attachment version" },
  ],
};
export function Enquiry({ session }) {
  const [row, setRow] = useState(null),
    [busy, setBusy] = useState(false),
    [err, setErr] = useState(""),
    [reason, setReason] = useState(""),
    [file, setFile] = useState(null),
    [reopened, setReopened] = useState(""),
    [receipt, setReceipt] = useState(""),
    [document, setDocument] = useState(null),
    [statement, setStatement] = useState(null);
  const active = useRef(null);
  useEffect(() => () => active.current?.abort(), []);
  const can = (route) => session.routes.includes("sellerfirm." + route);
  async function act(action) {
    if (active.current) return;
    const controller = new AbortController();
    active.current = controller;
    setBusy(true);
    setErr("");
    setReopened("");
    setDocument(null);
    async function invoke(capability, input) {
      let r = await session.client.invoke(
        { application: "sellerfirm", capability, input },
        controller.signal,
      );
      for (let i = 0; r.status === "runnable" && i < 12; i++)
        r = await session.client.resume(r.execution, controller.signal);
      if (r.status !== "completed" || controller.signal.aborted)
        throw Error("Record unavailable or stale");
      return { id: r.execution, data: JSON.parse(r.output_json) };
    }
    try {
      if (action === "read_statement") {
        const result = await invoke(action, { case_id: base.case_id });
        if (!controller.signal.aborted) setStatement(result);
        return;
      }
      if (action === "respond") {
        if (!file || file.size > 2048 || file.size === 0)
          throw Error("Choose the supplied demo certificate (up to 2 KiB).");
        const b = new Uint8Array(await file.arrayBuffer());
        const hex = Array.from(b, (x) => x.toString(16).padStart(2, "0")).join(
          "",
        );
        const digest = Array.from(
          new Uint8Array(await crypto.subtle.digest("SHA-256", b)),
          (v) => v.toString(16).padStart(2, "0"),
        ).join("");
        if (row.version === 0)
          await invoke("document_upload", {
            case_id: base.case_id,
            document: base.subject,
            version: 1,
            data_hex: hex,
          });
        await invoke("respond", {
          ...base,
          revision: row.revision,
          evidence: digest,
          reason,
        });
      } else if (action === "document_get") {
        const d = await invoke(action, {
          case_id: base.case_id,
          document: base.subject,
          version: row.version,
        });
        const hex = d.data.data_hex;
        if (!/^(?:[a-f0-9]{2}){1,2048}$/.test(hex))
          throw Error("Unsupported attachment");
        const bytes = Uint8Array.from(hex.match(/../g), (v) => parseInt(v, 16));
        const digest = Array.from(
          new Uint8Array(await crypto.subtle.digest("SHA-256", bytes)),
          (v) => v.toString(16).padStart(2, "0"),
        ).join("");
        if (digest !== row.evidence || digest !== d.data.digest)
          throw Error("Document digest mismatch");
        if (!controller.signal.aborted)
          setDocument(new TextDecoder("utf-8", { fatal: true }).decode(bytes));
      } else if (action !== "refresh") {
        const decision = await invoke(action, {
          ...base,
          revision: row.revision,
          evidence: row.evidence,
          reason,
        });
        if (action === "reopen") {
          if (
            decision.data.status !== "open" ||
            decision.data.revision !== row.revision + 1
          )
            throw Error("Unexpected reopen receipt");
          if (!controller.signal.aborted) {
            setRow(null);
            setReceipt("");
            setReopened(decision.id);
          }
          return;
        }
      }
      const current = await invoke(
        can("enquiry_inbox") ? "enquiry_inbox" : "enquiry_status",
        base,
      );
      if (!controller.signal.aborted) {
        setRow(current.data);
        setReceipt(current.id);
      }
    } catch {
      if (!controller.signal.aborted) {
        setRow(null);
        setReceipt("");
        setDocument(null);
        setErr(
          "No authorised current response. Refresh to retrieve the latest version before acting.",
        );
      }
    } finally {
      if (!controller.signal.aborted) {
        active.current = null;
        setBusy(false);
      }
    }
  }
  return (
    <section aria-busy={busy}>
      <h1>Extension enquiry</h1>
      {can("read_statement") && (
        <section aria-label="Seller completion statement">
          <h2>Seller completion statement</h2>
          <button disabled={busy} onClick={() => void act("read_statement")}>
            Read latest statement
          </button>
          {statement &&
            (statement.data.revision === 0 ? (
              <p>Awaiting a reconciled settlement.</p>
            ) : (
              <>
                <p>Statement for offer revision {statement.data.revision}</p>
                <FastgenticFinancialBreakdown
                  spec={{
                    component: "FinancialBreakdown@1",
                    title: "Estimated net proceeds",
                    currency: "GBP",
                    lines: [
                      { field: "price", label: "Sale price" },
                      { field: "redemption", label: "Mortgage redemption" },
                      { field: "proceeds", label: "Estimated proceeds" },
                    ],
                  }}
                  record={statement.data}
                />
                <p>
                  Statement receipt <samp>{statement.id}</samp>
                </p>
              </>
            ))}
        </section>
      )}
      {can("read_questionnaire") && <Questionnaire session={session} />}
      <button disabled={busy} onClick={() => void act("refresh")}>
        Refresh enquiry
      </button>
      {busy && <p role="status">Retrieving case evidence…</p>}
      {reopened && (
        <p role="status">
          Enquiry reopened for the seller firm · <samp>{reopened}</samp>
        </p>
      )}
      {err && <p role="alert">{err}</p>}
      {row && (
        <>
          <FastgenticRecordDetail spec={spec} record={row} />
          {row.reason && <p>Latest review note · {row.reason}</p>}
          <p>
            Receipt <code>{receipt}</code>
          </p>
          {can("respond") && row.status === "open" && (
            <FastgenticFileUpload
              spec={{
                component: "FileUpload@1",
                label: "Building completion certificate",
                extensions: [".md"],
                maxBytes: 2048,
              }}
              disabled={busy}
              onSelect={setFile}
            />
          )}
          {can("document_get") && row.evidence && (
            <button disabled={busy} onClick={() => void act("document_get")}>
              Read version {row.version}
            </button>
          )}
          {document && (
            <FastgenticDocumentViewer
              spec={{
                component: "DocumentViewer@1",
                title: "Verified certificate",
              }}
              text={document}
            />
          )}
          <label>
            Review note
            <input
              value={reason}
              maxLength={512}
              onChange={(e) => setReason(e.target.value)}
            />
          </label>
          {Object.entries({
            respond: ["open", "Submit evidence"],
            authorise: ["answered", "Authorise response"],
            accept: ["authorised", "Accept evidence"],
            reopen: ["authorised", "Reopen enquiry"],
          }).map(
            ([r, [state, label]]) =>
              can(r) &&
              row.status === state && (
                <button
                  key={r}
                  disabled={
                    busy || !reason.trim() || (r === "respond" && !file)
                  }
                  onClick={() => void act(r)}
                >
                  {label}
                </button>
              ),
          )}
        </>
      )}
    </section>
  );
}
