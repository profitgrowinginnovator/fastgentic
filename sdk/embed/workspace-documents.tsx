import { workspaceRead } from "./workspace-read";
import { useEffect, useState } from "react";
import type { FastgenticClient } from "@fastgentic/client";

export type DocumentTask = {
  application: string;
  capability: string;
  availableOutput: string;
  label: string;
};

export type DocumentRoute = {
  application: string;
  capability: string;
  parentInput: string;
  cursorInput: string;
  rowsOutput: string;
  cursorOutput: string;
  document: {
    application: string;
    capability: string;
    source: string;
    parentInput: string;
    keyInput: string;
    revisionInput: string;
    textOutput: string;
    review?: {
      application: string;
      capability: string;
      availableOutput: string;
    };
    tasks?: DocumentTask[];
    delivery?: {
      pageCountOutput: string;
      formatInput: string;
      pageInput: string;
    };
  };
};
export type DocumentRevision = {
  document_id: string;
  revision: number;
  title: string;
};

function decode(output: string, after: number, route: DocumentRoute) {
  const result: unknown = JSON.parse(output);
  if (result === null || typeof result !== "object")
    throw Error("Invalid document page");
  const fields = result as Record<string, unknown>;
  const documents = fields[route.rowsOutput];
  const next = fields[route.cursorOutput];
  if (
    typeof documents !== "string" ||
    typeof next !== "number" ||
    !Number.isSafeInteger(next) ||
    (next !== 0 && next <= after)
  )
    throw Error("Invalid document page");
  const rows: unknown = JSON.parse(documents);
  if (
    !Array.isArray(rows) ||
    rows.length > 8 ||
    !rows.every(
      (row) =>
        typeof row?.document_id === "string" &&
        typeof row.title === "string" &&
        Number.isSafeInteger(row.revision) &&
        row.revision > 0,
    )
  )
    throw Error("Invalid document revisions");
  return { rows: rows as DocumentRevision[], next };
}

export function DocumentPanel({
  client,
  route,
  caseId,
  onOpen,
  onOverview,
  selected,
}: {
  client: FastgenticClient;
  route: DocumentRoute;
  caseId: string;
  onOpen: (document: DocumentRevision) => void;
  onOverview: () => void;
  selected?: DocumentRevision;
}) {
  const [after, setAfter] = useState(0);
  const [previous, setPrevious] = useState<number[]>([]);
  const [page, setPage] = useState<ReturnType<typeof decode>>();
  const [error, setError] = useState(false);
  const [retry, setRetry] = useState(0);
  useEffect(() => {
    const controller = new AbortController();
    setPage(undefined);
    setError(false);
    void workspaceRead(
      client,
      {
        application: route.application,
        capability: route.capability,
        input: { [route.parentInput]: caseId, [route.cursorInput]: after },
      },
      controller.signal,
    )
      .then((receipt) => {
        if (receipt.status !== "completed" || !receipt.output_json)
          throw Error("Documents unavailable");
        if (!controller.signal.aborted)
          setPage(decode(receipt.output_json, after, route));
      })
      .catch(() => {
        if (!controller.signal.aborted) setError(true);
      });
    return () => controller.abort();
  }, [client, route, caseId, after, retry]);

  return (
    <section className="live-documents" aria-label="Case documents">
      <header>
        <h2>Case documents</h2>
        {selected && (
          <button type="button" onClick={onOverview}>
            Back to case
          </button>
        )}
      </header>
      {error ? (
        <p role="alert">
          Could not load documents.{" "}
          <button onClick={() => setRetry((value) => value + 1)}>Retry</button>
        </p>
      ) : !page ? (
        <p role="status">Loading documents…</p>
      ) : !page.rows.length ? (
        <p>No shared documents for this matter.</p>
      ) : (
        <ul>
          {page.rows.map((document) => (
            <li key={JSON.stringify([document.document_id, document.revision])}>
              <button
                type="button"
                aria-current={
                  selected?.document_id === document.document_id &&
                  selected.revision === document.revision
                    ? "page"
                    : undefined
                }
                onClick={() => onOpen(document)}
              >
                {document.title} <small>Revision {document.revision}</small>
              </button>
            </li>
          ))}
        </ul>
      )}
      {(previous.length > 0 || Boolean(page?.next)) && (
        <nav aria-label="Document pages">
          <button
            disabled={!previous.length || !page}
            onClick={() => {
              setAfter(previous.at(-1) ?? 0);
              setPrevious(previous.slice(0, -1));
            }}
          >
            Previous
          </button>
          <button
            disabled={!page?.next}
            onClick={() => {
              if (page?.next) {
                setPrevious([...previous, after]);
                setAfter(page.next);
              }
            }}
          >
            Next
          </button>
        </nav>
      )}
    </section>
  );
}
