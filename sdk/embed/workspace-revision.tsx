import { useEffect, useState } from "react";
import type { FastgenticClient } from "@fastgentic/client";
import {
  FastgenticDocumentComparison,
  readTrackedChanges,
} from "@fastgentic/react";
import { z } from "zod";

const hash = z.string().regex(/^[a-f0-9]{64}$/);
const subjectSchema = z.object({
  resource: z.string().min(1).max(128),
  task: z.string().min(1).max(128),
  format: z.enum(["docx", "pmd"]),
  revision: z.number().int().positive(),
  original: hash,
  reviewed: hash,
  purpose: z.string().trim().min(1).max(128),
});
type Subject = z.infer<typeof subjectSchema>;
export type ReviewBinding = {
  subjectInput: string;
  receivedOutput?: string;
  upload: boolean;
  comparison: { component: "DocumentComparison@1"; title: string };
};
type Change = { kind: "inserted" | "deleted"; text: string };

function body(bytes: Uint8Array) {
  const source = new TextDecoder("utf-8", { fatal: true })
    .decode(bytes)
    .replaceAll("\r\n", "\n");
  const parts = source.split("\n%PMD:body\n");
  if (parts.length !== 2 || !source.startsWith("%PMD-0.1\n"))
    throw Error("Unknown PMD");
  const lines = parts[1].split("\n%PMD:style\n");
  if (lines.length !== 2 || !lines[0].trim()) throw Error("No PMD body");
  return lines[0].split("\n");
}
function compare(original: Uint8Array, reviewed: Uint8Array): Change[] {
  const a = body(original),
    b = body(reviewed);
  let start = 0;
  while (start < a.length && a[start] === b[start]) start++;
  while (a.length > start && b.length > start && a.at(-1) === b.at(-1)) {
    a.pop();
    b.pop();
  }
  const edits: Change[] = [];
  for (const [lines, kind] of [
    [a, "deleted"],
    [b, "inserted"],
  ] as const) {
    const text = lines.slice(start).join("\n");
    if (text.length > 2048) throw Error("Comparison exceeds display limit");
    if (text) edits.push({ kind, text });
  }
  return edits;
}
async function verified(file: Blob, expected: string) {
  if (!file.size || file.size > 262144) throw Error("Invalid file size");
  const bytes = new Uint8Array(await file.arrayBuffer());
  const digest = Array.from(
    new Uint8Array(await crypto.subtle.digest("SHA-256", bytes)),
    (x) => x.toString(16).padStart(2, "0"),
  ).join("");
  if (digest !== expected) throw Error("File mismatch");
  return bytes;
}
function parse(raw: unknown, resource: string) {
  try {
    if (typeof raw === "string") {
      const value = subjectSchema.parse(JSON.parse(raw));
      if (value.resource === resource && value.original !== value.reviewed)
        return value;
    }
  } catch {}
}
export function revisionLabel(raw: unknown, resource: string) {
  const subject = parse(raw, resource);
  return subject && [subject.purpose, subject.format.toUpperCase(), "Revision " + subject.revision].join(" · ");
}

export function RevisionReview({
  client,
  raw,
  resource,
  binding,
  onReady,
}: {
  client: FastgenticClient;
  raw: unknown;
  resource: string;
  binding: ReviewBinding;
  onReady: () => void;
}) {
  const subject = parse(raw, resource);
  if (!subject)
    return (
      <p role="alert">
        This document reference is unavailable. Reopen the task.
      </p>
    );
  return (
    <Comparison
      client={client}
      subject={subject}
      binding={binding}
      onReady={onReady}
    />
  );
}
function Comparison({
  client,
  subject: s,
  binding,
  onReady,
}: {
  client: FastgenticClient;
  subject: Subject;
  binding: ReviewBinding;
  onReady: () => void;
}) {
  const [selected, setSelected] = useState<File>();
  const [upload, setUpload] = useState<File>();
  const [problem, setProblem] = useState("");
  const [attempt, setAttempt] = useState(0);
  const [files, setFiles] = useState<{
    original: string;
    reviewed?: string;
    edits?: Change[];
  }>();
  const raw = JSON.stringify(s);
  useEffect(() => {
    const subject: Subject = JSON.parse(raw);
    const controller = new AbortController(),
      signal = controller.signal;
    const urls: string[] = [];
    setFiles(undefined);
    setProblem("");
    const read = async (part: "original" | "reviewed") => {
      const blob = await client.readArtifact(
        {
          case_id: subject.resource,
          request_id: subject.task,
          revision_part: part,
        },
        subject.format === "docx"
          ? "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
          : "text/plain",
        signal,
      );
      const bytes = await verified(blob, subject[part]);
      signal.throwIfAborted();
      const url = URL.createObjectURL(blob);
      urls.push(url);
      return { bytes, url };
    };
    void (async () => {
      const original = await read("original");
      if (binding.upload && !upload) {
        setFiles({ original: original.url });
        return;
      }
      if (upload) {
        await verified(upload, subject.reviewed);
        await client.submitArtifact(
          {
            caseId: subject.resource,
            requestId: subject.task,
            assignedRevision: true,
          },
          upload,
          signal,
        );
      }
      const revised = await read("reviewed");
      const edits =
        subject.format === "docx"
          ? await readTrackedChanges(revised.bytes, subject.reviewed, {
              bytes: original.bytes,
              digest: subject.original,
            })
          : compare(original.bytes, revised.bytes);
      if (!signal.aborted)
        setFiles({ original: original.url, reviewed: revised.url, edits });
    })().catch(() => {
      if (!signal.aborted)
        setProblem(
          upload
            ? "The file could not be verified. Check the assigned revision and reopen the review."
            : "Could not verify the assigned files. Check access and retry.",
        );
    });
    return () => {
      controller.abort();
      urls.forEach((url) => URL.revokeObjectURL(url));
    };
  }, [client, raw, binding.upload, upload, attempt]);
  return (
    <section
      className="live-documents revision-review"
      aria-label="Document review"
    >
      <h2>
        {s.purpose} · {s.format.toUpperCase()} · Revision {s.revision}
      </h2>
      {problem ? (
        <>
          <p role="alert">{problem}</p>
          <button
            onClick={() => {
              setUpload(undefined);
              setSelected(undefined);
              setAttempt((n) => n + 1);
            }}
          >
            Reopen review
          </button>
        </>
      ) : !files ? (
        <p role="status">Verifying document…</p>
      ) : (
        <>
          <nav aria-label="Verified files">
            <a href={files.original} download={"original." + s.format}>
              Download original
            </a>
            {files.reviewed && (
              <a href={files.reviewed} download={"reviewed." + s.format}>
                Download reviewed
              </a>
            )}
          </nav>
          {binding.upload && !files.reviewed && (
            <>
              <label>
                Reviewed {s.format.toUpperCase()}
                <input
                  type="file"
                  accept={"." + s.format}
                  onChange={(e) => setSelected(e.target.files?.[0])}
                />
              </label>
              <button disabled={!selected} onClick={() => setUpload(selected)}>
                Upload reviewed file
              </button>
            </>
          )}
          {files.edits && (
            <>
              <FastgenticDocumentComparison
                spec={binding.comparison}
                edits={files.edits}
              />
              <p>
                {s.format === "docx"
                  ? "Tracked text changes only."
                  : "Changed body text only."}{" "}
                Check both files for formatting and other changes.
              </p>
              <button onClick={onReady}>Continue to confirmation</button>
            </>
          )}
        </>
      )}
      <details>
        <summary>File fingerprints · SHA-256</summary>
        <p>Original {s.original}</p>
        <p>Reviewed {s.reviewed}</p>
      </details>
    </section>
  );
}
