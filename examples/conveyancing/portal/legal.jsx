import {EvidenceDecision} from "./evidence-decision.jsx";
import { FastgenticFileUpload } from "@fastgentic/react";
import React, { useEffect, useRef, useState } from "react";
import {
  FastgenticDocumentComparison,
  FastgenticRiskAssessment,
  FastgenticDocumentVersionHistory,
  FastgenticDocumentEditor,
  readTrackedChanges,
  FastgenticTaskActions,
} from "@fastgentic/react";
import peerActions from "./peer-actions.json";

const case_id = "FG-CONV-001";
const bookmarkKey = "fastgentic.buyerlegal.waiting.v1";
function waitingReference(session) {
  if (!session.routes.includes("buyerlegal.review")) return null;
  try {
    const r = JSON.parse(sessionStorage.getItem(bookmarkKey));
    if (
      typeof r?.execution === "string" &&
      /^[A-Za-z0-9_-]{1,160}$/.test(r.execution) &&
      Number.isSafeInteger(r.revision) &&
      r.revision >= 0 &&
      typeof r.original === "string" &&
      /^[a-f0-9]{64}$/.test(r.original)
    )
      return r;
  } catch {
    /* Storage can be unavailable in a private browser. */
  }
  return null;
}
export function Legal({ session }) {
  const [tasks, setTasks] = useState([]),
    [sourceFile, setSourceFile] = useState(null),
    [job, setJob] = useState(null),
    [waiting, setWaiting] = useState(() => waitingReference(session)),
    [completion, setCompletion] = useState(null),
    [reference, setReference] = useState(""),
    [eventRevision, setEventRevision] = useState(""),
    [receipt, setReceipt] = useState(null),
    [result, setResult] = useState(null),
    [selected, setSelected] = useState(null),
    [attached, setAttached] = useState(null),
    [download, setDownload] = useState(null),
    [enquiry, setEnquiry] = useState(""),
    [covenant, setCovenant] = useState(""),
    [findings, setFindings] = useState(""),
    [returned, setReturned] = useState(null),
    [cancelledReview, setCancelledReview] = useState(null),
    [peerReview, setPeerReview] = useState(null),
    [approved, setApproved] = useState(null),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false);
  const active = useRef(null);
  useEffect(() => () => active.current?.abort(), []);
  useEffect(
    () => () => {
      if (download?.url) URL.revokeObjectURL(download.url);
    },
    [download],
  );
  const engine = session.routes.includes("buyerlegal.review");
  useEffect(() => {
    if (!engine) return;
    try {
      if (waiting)
        sessionStorage.setItem(
          bookmarkKey,
          JSON.stringify({
            execution: waiting.execution,
            revision: waiting.revision,
            original: waiting.original,
          }),
        );
      else sessionStorage.removeItem(bookmarkKey);
    } catch {
      /* The current session still has its receipt in memory. */
    }
  }, [engine, waiting]);
  async function action(op, task) {
    if (active.current) return;
    const c = new AbortController();
    active.current = c;
    setBusy(true);
    setError("");
    setDownload(null);
    const commit = (fn, v) => {
      if (!c.signal.aborted) fn(v);
    };
    const call = (capability, input) =>
      session.client.invoke(
        { application: "buyerlegal", capability, input },
        c.signal,
      );
    try {
      if (op === "offer") {
        if (!sourceFile || sourceFile.size > 6000 || sourceFile.size === 0)
          throw Error("Select an original contract within the document budget");
        const original = Array.from(
          new Uint8Array(
            await crypto.subtle.digest(
              "SHA-256",
              await sourceFile.arrayBuffer(),
            ),
          ),
          (b) => b.toString(16).padStart(2, "0"),
        ).join("");
        const r = await call("review", {
          case_id,
          original,
          deadline: Date.now() + 86400000,
        });
        if (r.status !== "waiting" || r.subscription !== "review-" + case_id)
          throw Error("No review offered");
        commit(setReceipt, r.execution);
        commit(setWaiting, { ...r, original });
      } else if (op === "notify") {
        const revision = Number(eventRevision);
        const delivered = await session.client.deliver(
          {
            execution: reference,
            revision,
            subscription: "review-" + case_id,
            event_id: "peer-review-" + reference + "-" + revision,
            payload: {},
          },
          c.signal,
        );
        commit(setReceipt, delivered.execution);
      } else if (op === "resume") {
        const r = await session.client.resume(waiting.execution, c.signal);
        if (r.status === "cancelled") {
          commit(setCancelledReview, waiting.execution);
          commit(setWaiting, null);
          return;
        }
        if (r.status !== "completed") throw Error("Review still waiting");
        const outcome = JSON.parse(r.output_json);
        if (
          outcome.case_id !== case_id ||
          outcome.original !== waiting.original ||
          !outcome.peer ||
          !outcome.reviewer ||
          outcome.reviewer === outcome.peer
        )
          throw Error("Invalid completion");
        commit(setCompletion, outcome);
        commit(setWaiting, null);
      } else if (op === "inbox" || op === "claim") {
        if (op === "claim")
          await session.client.claimTask(task.task, task.revision, c.signal);
        commit(setTasks, await session.client.listContractReviews(c.signal));
      } else if (op === "submit") {
        const rev = await session.client.saveReviewDraft(
          task.task,
          task.revision,
          task.original,
          findings,
          c.signal,
          crypto.randomUUID(),
          [
            enquiry.trim(),
            covenant.trim() ? "Covenant consent: " + covenant.trim() : "",
          ].filter(Boolean),
        );
        commit(
          setTasks,
          tasks.map((t) =>
            t.task === task.task ? { ...t, revision: rev } : t,
          ),
        );
        await session.client.submitReview(
          task.task,
          rev,
          task.original,
          attached.reviewed,
          c.signal,
          crypto.randomUUID(),
        );
        commit(setTasks, await session.client.listContractReviews(c.signal));
      } else if (op === "cancel_review") {
        await session.client.cancelClaimedReview(
          task.task,
          task.revision,
          task.original,
          c.signal,
        );
        commit(setCancelledReview, task.task);
        commit(setTasks, await session.client.listContractReviews(c.signal));
      } else if (op === "withdraw" || op === "return") {
        await session.client.reopenSubmittedReview(
          task.task,
          task.revision,
          task.original,
          op === "withdraw" ? task.submitted : peerReview.reviewed,
          op === "withdraw" ? "withdraw_submission" : "request_revision",
          c.signal,
        );
        commit(setPeerReview, null);
        commit(
          setTasks,
          op === "withdraw"
            ? await session.client.listContractReviews(c.signal)
            : await session.client.listPeerReviews(c.signal),
        );
        commit(setReturned, task.task);
      } else if (op === "peers") {
        commit(setPeerReview, null);
        commit(setTasks, await session.client.listPeerReviews(c.signal));
      } else if (op === "inspect") {
        commit(setPeerReview, null);
        const review = await session.client.readPeerReview(
          task.task,
          task.revision,
          task.original,
          c.signal,
        );
        const edits = await readTrackedChanges(review.bytes, review.reviewed);
        if (!c.signal.aborted) {
          setDownload({
            task: task.task,
            url: URL.createObjectURL(
              new Blob([review.bytes], {
                type: "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
              }),
            ),
          });
          setPeerReview({
            ...task,
            reviewed: review.reviewed,
            reviewer: review.reviewer,
            findings: review.findings,
            enquiries: review.enquiries,
            edits,
          });
        }
      } else if (op === "approve") {
        await session.client.approvePeerReview(
          task.task,
          task.revision,
          task.original,
          peerReview.reviewed,
          c.signal,
        );
        commit(setApproved, task.task);
        commit(
          setTasks,
          tasks.filter((t) => t.task !== task.task),
        );
        commit(setPeerReview, null);
      } else if (op === "download") {
        const bytes = await session.client.downloadOriginal(
          task.task,
          task.revision,
          task.original,
          c.signal,
        );
        if (!c.signal.aborted) setDownload({ task: task.task, bytes });
      } else if (op === "attach") {
        if (
          selected?.task !== task.task ||
          !selected.file.size ||
          selected.file.size > 6000
        )
          throw Error("Invalid file");
        const bytes = new Uint8Array(await selected.file.arrayBuffer());
        const reviewed = await session.client.importReviewedDocument(
          task.task,
          bytes,
          c.signal,
          { revision: task.revision, original: task.original },
        );
        commit(setAttached, { task: task.task, reviewed });
        commit(setSelected, null);
      } else if (op === "delegate" || op === "covenant") {
        const r = await call("research", {
          ...(op === "covenant" ? { topic: "covenant" } : {}),
          case_id,
          original: task.original,
          revision: task.revision,
          task: task.task,
        });
        if (r.status !== "waiting" || !r.subscription?.startsWith("child:"))
          throw Error("Delegation rejected");
        commit(setJob, {
          parent: r.execution,
          finding:
            op === "covenant" ? "covenant_consent" : "short_inspection_period",
          revision: r.revision,
          child: r.subscription.slice(6),
          original: task.original,
          task: task.task,
        });
        commit(setResult, null);
      } else if (op === "cancel") {
        const r = await session.client.cancel(
          job.parent,
          job.revision,
          c.signal,
        );
        commit(setReceipt, r.execution);
        commit(setJob, null);
        commit(setResult, { status: "cancelled" });
      } else if (op === "collect") {
        let assessment = job.assessment;
        if (!assessment) {
          const child = await session.client.resume(job.child, c.signal);
          if (child.status !== "completed")
            throw Error("Child did not complete");
          assessment = JSON.parse(child.output_json);
          if (
            !["none", job.finding].includes(assessment.response?.finding) ||
            !["review", "clear"].includes(assessment.response?.decision) ||
            typeof assessment.model !== "string"
          )
            throw Error("Unexpected assessment");
          if (job.finding === "covenant_consent") {
            const source = assessment.source;
            if (
              typeof source?.passage !== "string" ||
              source.passage.length > 1024 ||
              typeof source.reference !== "string" ||
              source.reference.length > 1024
            )
              throw Error("Missing authority for the title passage");
            const hash = await crypto.subtle.digest(
              "SHA-256",
              new TextEncoder().encode(source.passage),
            );
            if (
              Array.from(new Uint8Array(hash), (v) =>
                v.toString(16).padStart(2, "0"),
              ).join("") !== source.digest
            )
              throw Error("Unverified title passage");
          }
          commit(setJob, { ...job, assessment });
        }
        const parent = await session.client.resume(job.parent, c.signal);
        if (parent.status !== "completed")
          throw Error("Research result not attached");
        commit(setReceipt, parent.execution);
        commit(setResult, {
          status: "attached",
          assessment,
          original: job.original,
          child: job.child,
          task: job.task,
        });
        commit(setJob, null);
        commit(setTasks, await session.client.listContractReviews(c.signal));
      }
    } catch {
      if (!c.signal.aborted)
        setError(
          op === "attach"
            ? "Version rejected. Choose the DOCX attested by the case editor and refresh the task revision."
            : "The signed operation could not be confirmed. Check the local model and refresh the review inbox.",
        );
    } finally {
      if (!c.signal.aborted) {
        active.current = null;
        setBusy(false);
      }
    }
  }
  return (
    <section aria-busy={busy}>
      <h1>Contract review</h1>
      {session.routes.includes("buyerlegal.pending_evidence") && <EvidenceDecision session={session} />}
      {session.actor === "notify" ? (
        <form
          onSubmit={(e) => {
            e.preventDefault();
            void action("notify");
          }}
        >
          <h2>Deliver review notification</h2>
          <label>
            Waiting execution
            <input
              required
              value={reference}
              onChange={(e) => setReference(e.target.value)}
            />
          </label>
          <label>
            Waiting revision
            <input
              required
              type="number"
              min="0"
              step="1"
              value={eventRevision}
              onChange={(e) => setEventRevision(e.target.value)}
            />
          </label>
          <button disabled={busy}>Deliver notification</button>
        </form>
      ) : session.actor === "peer" ? (
        <>
          <button disabled={busy} onClick={() => void action("peers")}>
            Refresh peer inbox
          </button>
          {tasks.map((t) => (
            <section key={t.task}>
              <h2>Submitted contract</h2>
              <button disabled={busy} onClick={() => void action("inspect", t)}>
                Inspect submitted contract
              </button>
              {peerReview?.task === t.task && download?.task === t.task && (
                <>
                  <p>Submitted by {peerReview.reviewer}</p>
                  <p>{peerReview.findings}</p>
                  {peerReview.enquiries.map((q, i) => (
                    <p key={i}>{q}</p>
                  ))}
                  <FastgenticDocumentVersionHistory
                    spec={{
                      component: "DocumentVersionHistory@1",
                      title: "Contract version history",
                      originalLabel: "Original SHA-256",
                      reviewedLabel: "Submitted SHA-256",
                    }}
                    original={t.original}
                    reviewed={peerReview.reviewed}
                  />
                  <FastgenticDocumentComparison
                    spec={{
                      component: "DocumentComparison@1",
                      title: "Tracked text changes",
                    }}
                    edits={peerReview.edits}
                  />
                  <a
                    href={download.url}
                    download="willow-contract-reviewed.docx"
                  >
                    Download submitted DOCX
                  </a>
                  <FastgenticTaskActions
                    spec={peerActions}
                    busy={busy}
                    commands={{
                      countersign: () => void action("approve", t),
                      request_revision: () => void action("return", t),
                    }}
                  />
                </>
              )}
            </section>
          ))}
          {returned && <p>Returned to author · {returned}</p>}
          {approved && <p>Contract countersigned · {approved}</p>}
        </>
      ) : engine ? (
        <>
          {!waiting && !completion && (
            <FastgenticFileUpload
              spec={{
                component: "FileUpload@1",
                label: "Original contract DOCX",
                extensions: [".docx"],
                maxBytes: 6000,
              }}
              disabled={busy}
              onSelect={setSourceFile}
            />
          )}
          <button
            disabled={busy || !!waiting || !!completion || !sourceFile}
            onClick={() => void action("offer")}
          >
            Open contract review
          </button>
        </>
      ) : (
        <>
          <button disabled={busy} onClick={() => void action("inbox")}>
            Refresh contract inbox
          </button>
          {tasks
            .filter((t) => t.submitted)
            .map((t) => (
              <section key={t.task}>
                <p>Submitted for independent review · {t.task}</p>
                <button
                  disabled={busy}
                  onClick={() => void action("withdraw", t)}
                >
                  Withdraw submission
                </button>
              </section>
            ))}
          {tasks
            .filter((t) => !t.submitted)
            .map((t) => (
              <section key={t.task}>
                <h2>Inspection period</h2>
                <p>
                  Case task <samp>{t.task}</samp> · revision {t.revision}
                </p>
                {t.original && (
                  <button
                    disabled={busy}
                    onClick={() => void action("cancel_review", t)}
                  >
                    Cancel claimed review
                  </button>
                )}
                {t.original && (
                  <section>
                    <FastgenticDocumentEditor
                      spec={{
                        component: "DocumentEditor@1",
                        title: "External contract editor",
                        retrieveLabel: "Retrieve original contract",
                        downloadLabel: "Download verified DOCX",
                        uploadLabel: "Editor-verified contract",
                        submitLabel: "Attach verified revision",
                        filename: "willow-contract-original.docx",
                        maxBytes: 6000,
                      }}
                      original={t.original}
                      bytes={
                        download?.task === t.task ? download.bytes : undefined
                      }
                      busy={busy}
                      selected={selected?.task === t.task}
                      retrieve={() => void action("download", t)}
                      select={(file) => {
                        setAttached(null);
                        setSelected(file ? { task: t.task, file } : null);
                      }}
                      submit={() => void action("attach", t)}
                    />
                    {attached?.task === t.task && (
                      <>
                        <p>
                          Attached DOCX <samp>{attached.reviewed}</samp>
                        </p>
                        <label>
                          Review findings
                          <textarea
                            maxLength={2048}
                            value={findings}
                            onChange={(e) => setFindings(e.target.value)}
                          />
                        </label>
                        <label>
                          Enquiry for the seller firm
                          <textarea
                            maxLength={512}
                            value={enquiry}
                            onChange={(e) => setEnquiry(e.target.value)}
                          />
                        </label>
                        <label>
                          Additional covenant consent enquiry
                          <textarea
                            maxLength={480}
                            value={covenant}
                            onChange={(e) => setCovenant(e.target.value)}
                          />
                        </label>
                        <button
                          disabled={
                            busy ||
                            !findings.trim() ||
                            (Boolean(covenant.trim()) && !enquiry.trim())
                          }
                          onClick={() => void action("submit", t)}
                        >
                          Submit for peer review
                        </button>
                      </>
                    )}
                  </section>
                )}
                {!t.original ? (
                  <button
                    disabled={busy}
                    onClick={() => void action("claim", t)}
                  >
                    Claim contract review
                  </button>
                ) : (
                  <>
                    <button
                      disabled={busy || !!job}
                      onClick={() => void action("delegate", t)}
                    >
                      Research inspection period
                    </button>
                    <button
                      disabled={busy || !!job}
                      onClick={() => void action("covenant", t)}
                    >
                      Research title covenant
                    </button>
                  </>
                )}
              </section>
            ))}
        </>
      )}
      {cancelledReview && <p>Contract review cancelled · {cancelledReview}</p>}
      {engine && waiting && (
        <section>
          <p>Waiting revision {waiting.revision}</p>
          <button disabled={busy} onClick={() => void action("resume")}>
            Collect review outcome
          </button>
        </section>
      )}
      {completion && (
        <p>
          Case review completed · {completion.reviewer} and {completion.peer} ·{" "}
          {completion.reviewed}
        </p>
      )}
      {job && (
        <section>
          <p>
            Reviewer execution <code>{job.parent}</code>
          </p>
          <button disabled={busy} onClick={() => void action("collect")}>
            Collect research
          </button>
          <button
            disabled={busy || !!job.assessment}
            onClick={() => void action("cancel")}
          >
            Cancel research
          </button>
        </section>
      )}
      {result?.status === "cancelled" && <p>Research cancelled</p>}
      {result?.status === "attached" && (
        <FastgenticRiskAssessment
          spec={{
            component: "RiskAssessment@1",
            title: "Research attached",
            findingLabel: "Finding",
            decisionLabel: "Decision",
            documentLabel: "Document SHA-256",
            executionLabel: "Child execution",
          }}
          record={{
            finding: result.assessment.response.finding,
            decision: result.assessment.response.decision,
            document: result.original,
            execution: result.child,
          }}
        />
      )}
      {result?.status === "attached" && result.assessment.source && (
        <details>
          <summary>{result.assessment.source.reference}</summary>
          <p style={{ whiteSpace: "pre-wrap" }}>
            {result.assessment.source.passage}
          </p>
        </details>
      )}
      {(receipt || waiting) && (
        <p>
          Receipt <code>{receipt ?? waiting?.execution}</code>
        </p>
      )}
      {error && <p role="alert">{error}</p>}
    </section>
  );
}
