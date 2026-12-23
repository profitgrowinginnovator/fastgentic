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
    taskPlacement?: "case";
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

export type DocumentPage = ReturnType<typeof decode>;

async function readPage(
  client: FastgenticClient,
  route: DocumentRoute,
  caseId: string,
  after: number,
  signal: AbortSignal,
) {
  const receipt = await workspaceRead(
    client,
    {
      application: route.application,
      capability: route.capability,
      input: { [route.parentInput]: caseId, [route.cursorInput]: after },
    },
    signal,
  );
  if (receipt.status !== "completed" || !receipt.output_json)
    throw Error("Documents unavailable");
  return decode(receipt.output_json, after, route);
}

export function documentInput(
  binding: DocumentRoute["document"],
  caseId: string,
  row: DocumentRevision,
) {
  return {
    [binding.parentInput]: caseId,
    [binding.keyInput]: row.document_id,
    [binding.revisionInput]: row.revision,
  };
}

// Only the authorised list and revision metadata are read here. The task
// route runs on explicit selection and rechecks the current revision.
export async function caseDocumentOffers(
  client: FastgenticClient,
  route: DocumentRoute,
  caseId: string,
  after: number,
  signal: AbortSignal,
) {
  const binding = route.document;
  const page = await readPage(client, route, caseId, after, signal);
  const offers = [];
  let missing = false;
  const seen = new Set<string>();
  for (const row of page.rows) {
    signal.throwIfAborted();
    const key = JSON.stringify([row.document_id, row.revision]);
    if (!row.document_id || !row.title.trim() || seen.has(key)) {
      missing = true;
      continue;
    }
    seen.add(key);
    const input = documentInput(binding, caseId, row);
    try {
      const result = await workspaceRead(
        client,
        {
          application: binding.application,
          capability: binding.capability,
          input,
        },
        signal,
      );
      if (result.status !== "completed" || !result.output_json) throw Error();
      const fields = JSON.parse(result.output_json);
      for (const task of binding.tasks ?? []) {
        if (typeof fields?.[task.availableOutput] !== "boolean") {
          missing = true;
        } else if (fields[task.availableOutput]) {
          offers.push({
            application: task.application,
            capability: task.capability,
            label: task.label,
            input,
            summary: row.title + " · Revision " + row.revision,
          });
        }
      }
    } catch {
      signal.throwIfAborted();
      missing = true;
    }
  }
  return { page, offers, missing };
}

export function DocumentPanel({
  client,
  route,
  caseId,
  initialPage,
  onOpen,
  onOverview,
  selected,
}: {
  client: FastgenticClient;
  route: DocumentRoute;
  caseId: string;
  initialPage?: DocumentPage;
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
    if (after === 0 && initialPage) {
      setPage(initialPage);
      return;
    }
    void readPage(client, route, caseId, after, controller.signal)
      .then((result) => {
        if (!controller.signal.aborted) setPage(result);
      })
      .catch(() => {
        if (!controller.signal.aborted) setError(true);
      });
    return () => controller.abort();
  }, [client, route, caseId, after, retry, initialPage]);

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
