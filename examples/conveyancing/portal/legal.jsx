import React, { useEffect, useRef, useState } from "react";
import document from "../buyerlegal/documents/editor.json";
const case_id = "FG-CONV-001";
export function Legal({ session }) {
  const [tasks, setTasks] = useState([]),
    [job, setJob] = useState(null),
    [receipt, setReceipt] = useState(null),
    [result, setResult] = useState(null),
    [selected, setSelected] = useState(null),
    [attached, setAttached] = useState(null),
    [download, setDownload] = useState(null),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false);
  const active = useRef(null);
  useEffect(() => () => active.current?.abort(), []);
  useEffect(
    () => () => {
      if (download) URL.revokeObjectURL(download.url);
    },
    [download],
  );
  const engine = session.routes.includes("buyerlegal.review");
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
        const r = await call("review", {
          case_id,
          original: document.original,
          deadline: Date.now() + 86400000,
        });
        if (r.status !== "waiting" || r.subscription !== "review-" + case_id)
          throw Error("No review offered");
        commit(setReceipt, r.execution);
      } else if (op === "inbox" || op === "claim") {
        if (op === "claim")
          await session.client.claimTask(task.task, task.revision, c.signal);
        commit(setTasks, await session.client.listTasks(c.signal));
      } else if (op === "download") {
        const bytes = await session.client.downloadOriginal(
          task.task,
          task.revision,
          document.original,
          c.signal,
        );
        if (!c.signal.aborted)
          setDownload({
            task: task.task,
            url: URL.createObjectURL(
              new Blob([bytes], {
                type: "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
              }),
            ),
          });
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
          { revision: task.revision, original: document.original },
        );
        commit(setAttached, { task: task.task, reviewed });
        commit(setSelected, null);
      } else if (op === "delegate") {
        const r = await call("research", {
          case_id,
          original: document.original,
          revision: task.revision,
          task: task.task,
        });
        if (r.status !== "waiting" || !r.subscription?.startsWith("child:"))
          throw Error("Delegation rejected");
        commit(setJob, {
          parent: r.execution,
          revision: r.revision,
          child: r.subscription.slice(6),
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
            !["none", "short_inspection_period"].includes(
              assessment.response?.finding,
            ) ||
            !["review", "clear"].includes(assessment.response?.decision) ||
            typeof assessment.model !== "string"
          )
            throw Error("Unexpected assessment");
          commit(setJob, { ...job, assessment });
        }
        const parent = await session.client.resume(job.parent, c.signal);
        if (parent.status !== "completed")
          throw Error("Research result not attached");
        commit(setReceipt, parent.execution);
        commit(setResult, {
          status: "attached",
          assessment,
          child: job.child,
          task: job.task,
        });
        commit(setJob, null);
        commit(setTasks, await session.client.listTasks(c.signal));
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
      {engine ? (
        <button
          disabled={busy || !!receipt}
          onClick={() => void action("offer")}
        >
          Open contract review
        </button>
      ) : (
        <>
          <button disabled={busy} onClick={() => void action("inbox")}>
            Refresh contract inbox
          </button>
          {tasks.map((t) => (
            <section key={t.task}>
              <h2>Inspection period</h2>
              <p>
                Case task <samp>{t.task}</samp> · revision {t.revision}
              </p>
              {t.revision > 0 && (
                <button
                  disabled={busy}
                  onClick={() => void action("download", t)}
                >
                  Retrieve original contract
                </button>
              )}
              {download?.task === t.task && (
                <p>
                  <a
                    download="willow-contract-original.docx"
                    href={download.url}
                  >
                    Download verified DOCX
                  </a>
                </p>
              )}
              {t.revision > 0 && (
                <section>
                  <label>
                    Editor-verified contract
                    <input
                      type="file"
                      accept=".docx"
                      onChange={(e) => {
                        setAttached(null);
                        setSelected(
                          e.target.files[0]
                            ? { task: t.task, file: e.target.files[0] }
                            : null,
                        );
                      }}
                    />
                  </label>
                  <button
                    disabled={busy || selected?.task !== t.task}
                    onClick={() => void action("attach", t)}
                  >
                    Attach verified revision
                  </button>
                  {attached?.task === t.task && (
                    <p>
                      Attached DOCX <samp>{attached.reviewed}</samp>
                    </p>
                  )}
                </section>
              )}
              {t.revision === 0 ? (
                <button disabled={busy} onClick={() => void action("claim", t)}>
                  Claim contract review
                </button>
              ) : (
                <button
                  disabled={busy || !!job}
                  onClick={() => void action("delegate", t)}
                >
                  Research inspection period
                </button>
              )}
            </section>
          ))}
        </>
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
        <section>
          <h2>Research attached</h2>
          <dl>
            <dt>Finding</dt>
            <dd>{result.assessment.response.finding}</dd>
            <dt>Decision</dt>
            <dd>{result.assessment.response.decision}</dd>
            <dt>Document SHA-256</dt>
            <dd>{document.original}</dd>
            <dt>Child execution</dt>
            <dd>{result.child}</dd>
          </dl>
        </section>
      )}
      {receipt && (
        <p>
          Receipt <code>{receipt}</code>
        </p>
      )}
      {error && <p role="alert">{error}</p>}
    </section>
  );
}
