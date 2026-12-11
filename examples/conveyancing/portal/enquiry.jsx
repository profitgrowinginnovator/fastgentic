import { Questionnaire } from "./questionnaire.jsx";
import { FastgenticFileUpload } from "@fastgentic/react";
import React, { useEffect, useRef, useState } from "react";
import {
  FastgenticApprovalPanel,
  FastgenticAuditTimeline,
  FastgenticFinancialBreakdown,
  FastgenticDocumentViewer,
  FastgenticDocumentVersionHistory,
  FastgenticRecordDetail,
} from "@fastgentic/react";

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
  const [subject, setSubject] = useState("extension-certificate");
  return (
    <>
      <label>
        Evidence subject{" "}
        <select
          value={subject}
          onChange={(event) => setSubject(event.target.value)}
        >
          <option value="extension-certificate">Extension certificate</option>
          <option value="covenant-consent">Covenant consent</option>
        </select>
      </label>
      <EvidenceRequest key={subject} session={session} subject={subject} />
    </>
  );
}
function EvidenceRequest({ session, subject }) {
  const base = { case_id: "FG-CONV-001", subject };
  const extension = subject === "extension-certificate";
  const [row, setRow] = useState(null),
    [busy, setBusy] = useState(false),
    [err, setErr] = useState(""),
    [file, setFile] = useState(null),
    [reopened, setReopened] = useState(""),
    [receipt, setReceipt] = useState(""),
    [document, setDocument] = useState(null),
    [statement, setStatement] = useState(null),
    [audit, setAudit] = useState(null),
    [draft, setDraft] = useState(null);
  const active = useRef(null);
  useEffect(() => () => active.current?.abort(), []);
  const can = (route) => session.routes.includes("sellerfirm." + route);
  async function act(action, reason) {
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
      if (action === "contract_reference") {
        setDraft(null);
        const result = await invoke(action, {
          case_id: base.case_id,
          version: reason,
        });
        const { content, original, digest, version } = result.data;
        const hash = Array.from(
          new Uint8Array(
            await crypto.subtle.digest(
              "SHA-256",
              new TextEncoder().encode(content),
            ),
          ),
          (b) => b.toString(16).padStart(2, "0"),
        ).join("");
        if (
          hash !== digest ||
          version !== reason ||
          !/^[0-9a-f]{64}$/.test(original) ||
          (version === 1 && original !== digest)
        )
          throw Error("Unverified reference");
        if (!controller.signal.aborted) setDraft(result.data);
        return;
      }
      if (action === "enquiry_history") {
        const r = await invoke(action, base);
        const rows = JSON.parse(r.data.entries);
        if (!controller.signal.aborted) setAudit(rows);
        return;
      }
      if (action === "read_statement") {
        const result = await invoke(action, { case_id: base.case_id });
        if (!controller.signal.aborted) setStatement(result);
        return;
      }
      if (action === "respond") {
        if (!file || file.size > 2048 || file.size === 0)
          throw Error(
            "Choose the evidence document for this enquiry (up to 2 KiB).",
          );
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
      let current;
      const query = can("enquiry_inbox") ? "enquiry_inbox" : "enquiry_status";
      for (let attempt = 0; attempt < 3; attempt++) {
        try {
          current = await invoke(query, base);
          break;
        } catch (error) {
          if (
            controller.signal.aborted ||
            attempt === 2 ||
            ![422, 429, 503, 504].includes(error.status)
          )
            throw error;
          await new Promise((resolve) =>
            setTimeout(resolve, 500 * (attempt + 1)),
          );
        }
      }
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
  const actions = Object.entries({
    respond: ["open", "Submit evidence"],
    authorise: ["answered", "Authorise response"],
    accept: ["authorised", "Accept evidence"],
    reopen: ["authorised", "Reopen enquiry"],
  })
    .filter(([id, [state]]) => can(id) && row?.status === state)
    .map(([action, [, label]]) => ({ action, label }));
  return (
    <section aria-busy={busy}>
      <h1>{extension ? "Extension enquiry" : "Covenant consent enquiry"}</h1>
      {can("contract_reference") && (
        <section aria-label="Seller contract pack">
          <h2>Seller contract pack</h2>
          <button
            disabled={busy}
            onClick={() => void act("contract_reference", 1)}
          >
            Read original draft
          </button>
          <button
            disabled={busy}
            onClick={() => void act("contract_reference", 2)}
          >
            Read reference amendment
          </button>
          {draft && (
            <>
              <FastgenticDocumentViewer
                spec={{
                  component: "DocumentViewer@1",
                  title: "Contract reference",
                }}
                text={draft.content}
              />
              {draft.version === 2 && (
                <FastgenticDocumentVersionHistory
                  spec={{
                    component: "DocumentVersionHistory@1",
                    title: "Contract reference versions",
                    originalLabel: "Original draft SHA-256",
                    reviewedLabel: "Reference amendment SHA-256",
                  }}
                  original={draft.original}
                  reviewed={draft.digest}
                />
              )}
            </>
          )}
        </section>
      )}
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
          {can("enquiry_history") && (
            <>
              <button
                disabled={busy}
                onClick={() => void act("enquiry_history")}
              >
                Read enquiry history
              </button>
              {audit && (
                <FastgenticAuditTimeline
                  spec={{
                    component: "AuditTimeline@1",
                    title: "Last 16 enquiry changes",
                    revisionLabel: "Revision",
                    empty: "No recorded changes.",
                  }}
                  items={audit}
                />
              )}
            </>
          )}
          {row.reason && <p>Latest review note · {row.reason}</p>}
          <p>
            Receipt <code>{receipt}</code>
          </p>
          {can("respond") && row.status === "open" && (
            <FastgenticFileUpload
              spec={{
                component: "FileUpload@1",
                label: extension
                  ? "Building completion certificate"
                  : "Covenant consent document",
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
                title: extension
                  ? "Verified certificate"
                  : "Verified covenant consent",
              }}
              text={document}
            />
          )}
          {actions.length > 0 && (
            <FastgenticApprovalPanel
              key={row.case_id + ":" + row.revision}
              spec={{
                component: "ApprovalPanel@1",
                label: "Evidence review",
                noteLabel: "Review note",
                maxLength: 512,
                items: actions,
              }}
              commands={Object.fromEntries(
                actions.map(({ action }) => [
                  action,
                  (note) => void act(action, note),
                ]),
              )}
              busy={busy}
              ready={!actions.some((i) => i.action === "respond") || !!file}
            />
          )}
        </>
      )}
    </section>
  );
}
