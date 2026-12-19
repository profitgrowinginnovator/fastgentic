import { useState } from "react";
import { unzipSync } from "fflate";
import { z } from "zod";
import { FastgenticRecordDetail } from "./records.js";

const digest = z.string().regex(/^[a-f0-9]{64}$/);
const title = z.string().trim().min(1).max(120);
export const documentComparisonSchema = z.strictObject({
  component: z.literal("DocumentComparison@1"),
  title,
});
export const documentVersionHistorySchema = z.strictObject({
  component: z.literal("DocumentVersionHistory@1"),
  title,
  originalLabel: title,
  reviewedLabel: title,
});
export const documentViewerSchema = z.strictObject({
  component: z.literal("DocumentViewer@1"),
  title,
});
const change = z.strictObject({
  kind: z.enum(["inserted", "deleted"]),
  text: z.string().min(1).max(2048),
});
const changes = z.array(change).max(64);

const wordNamespace =
  "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
async function readWordDocument(
  bytes: Uint8Array<ArrayBuffer>,
  expected: string,
  limit: number,
) {
  if (
    !digest.safeParse(expected).success ||
    !(bytes instanceof Uint8Array) ||
    bytes.length < 1 ||
    bytes.length > limit
  )
    throw Error("Invalid document reference");
  const actual = Array.from(
    new Uint8Array(await crypto.subtle.digest("SHA-256", bytes)),
    (b) => b.toString(16).padStart(2, "0"),
  ).join("");
  if (actual !== expected) throw Error("Document digest mismatch");
  let found = 0,
    entries = 0;
  const files = unzipSync(bytes, {
    filter: (file) => {
      if (++entries > 64) throw Error("Document archive exceeds entry budget");
      if (file.name !== "word/document.xml") return false;
      if (
        ++found !== 1 ||
        file.originalSize < 1 ||
        file.originalSize > 65536 ||
        file.size > Math.min(limit, 65536)
      )
        throw Error("Invalid document part");
      return true;
    },
  });
  const data = files["word/document.xml"];
  if (!data || data.length > 65536)
    throw Error("Missing or oversized document part");
  const xml = new TextDecoder("utf-8", { fatal: true }).decode(data);
  if (/<!DOCTYPE|<!ENTITY/i.test(xml))
    throw Error("Unsupported XML declaration");
  const root = new DOMParser().parseFromString(
    xml,
    "application/xml",
  ).documentElement;
  const ns = wordNamespace;
  if (
    root.localName !== "document" ||
    root.namespaceURI !== ns ||
    root.getElementsByTagName("parsererror").length
  )
    throw Error("Invalid DOCX document");
  return root;
}

// Compare paragraph text only. Formatting, headers and graphics are outside
// the tracked text view, and both exact downloads remain available.
function paragraphText(root: Element, accept: boolean) {
  return Array.from(root.getElementsByTagNameNS(wordNamespace, "p"), (p) => {
    let result = "";
    for (const node of p.getElementsByTagNameNS(wordNamespace, "*")) {
      if (!["t", "delText", "tab", "br", "cr"].includes(node.localName))
        continue;
      let inserted = false,
        deleted = false;
      for (
        let parent = node.parentElement;
        parent && parent !== p;
        parent = parent.parentElement
      ) {
        if (parent.namespaceURI !== wordNamespace) continue;
        inserted ||= parent.localName === "ins";
        deleted ||= parent.localName === "del";
      }
      if ((inserted && deleted) || (node.localName === "delText" && !deleted))
        throw Error("Unsupported tracked text");
      if (accept ? deleted : inserted) continue;
      result +=
        node.localName === "tab"
          ? "\t"
          : ["br", "cr"].includes(node.localName)
            ? "\n"
            : (node.textContent ?? "");
    }
    return result;
  });
}

export async function readTrackedChanges(
  bytes: Uint8Array<ArrayBuffer>,
  expected: string,
  original?: { bytes: Uint8Array<ArrayBuffer>; digest: string },
) {
  const ns = wordNamespace;
  const root = await readWordDocument(
    bytes,
    expected,
    original ? 262144 : 8192,
  );
  if (original) {
    const before = await readWordDocument(
      original.bytes,
      original.digest,
      262144,
    );
    if (
      JSON.stringify(paragraphText(before, true)) !==
      JSON.stringify(paragraphText(root, false))
    )
      throw Error("Tracked text does not match original");
  }
  const edits = [];
  for (const node of root.getElementsByTagNameNS(ns, "*")) {
    if (node.localName !== "ins" && node.localName !== "del") continue;
    const inserted = node.localName === "ins";
    const text = Array.from(
      node.getElementsByTagNameNS(ns, inserted ? "t" : "delText"),
      (part) => part.textContent ?? "",
    ).join("");
    if (text) edits.push({ kind: inserted ? "inserted" : "deleted", text });
    if (edits.length > 64) throw Error("Document exceeds change budget");
  }
  return changes.parse(edits);
}
export function FastgenticDocumentComparison({
  spec,
  edits,
}: {
  spec: unknown;
  edits: unknown;
}) {
  const s = documentComparisonSchema.safeParse(spec),
    value = changes.safeParse(edits);
  if (!s.success || !value.success)
    return <p role="alert">Invalid document comparison.</p>;
  return (
    <section aria-label={s.data.title}>
      <h3>{s.data.title}</h3>
      {value.data.length === 0 ? (
        <p>No tracked text changes.</p>
      ) : (
        <ol>
          {value.data.map((e, i) => (
            <li key={i}>
              {e.kind === "deleted" ? (
                <>
                  Deleted <del>{e.text}</del>
                </>
              ) : (
                <>
                  Inserted <ins>{e.text}</ins>
                </>
              )}
            </li>
          ))}
        </ol>
      )}
    </section>
  );
}
export function FastgenticDocumentVersionHistory({
  spec,
  original,
  reviewed,
}: {
  spec: unknown;
  original: string;
  reviewed: string;
}) {
  const s = documentVersionHistorySchema.safeParse(spec);
  if (
    !s.success ||
    original === reviewed ||
    ![original, reviewed].every((v) => digest.safeParse(v).success)
  )
    return <p role="alert">Invalid document lineage.</p>;
  return (
    <FastgenticRecordDetail
      spec={{
        component: "RecordDetail@1",
        title: s.data.title,
        fields: [
          { field: "original", label: s.data.originalLabel, format: "text" },
          { field: "reviewed", label: s.data.reviewedLabel, format: "text" },
        ],
      }}
      record={{ original, reviewed }}
    />
  );
}
export function FastgenticDocumentViewer({
  spec,
  text,
  pages,
  downloads,
}: {
  spec: unknown;
  text: unknown;
  pages?: readonly string[];
  downloads?: readonly { label: string; run: () => Promise<void> }[];
}) {
  const [downloadState, setDownloadState] = useState<
    "idle" | "pending" | "failed"
  >("idle");
  async function downloadFile(run: () => Promise<void>) {
    setDownloadState("pending");
    try {
      await run();
      setDownloadState("idle");
    } catch {
      setDownloadState("failed");
    }
  }
  const s = documentViewerSchema.safeParse(spec);
  if (!s.success || typeof text !== "string" || text.length > 16384)
    return <p role="alert">Unsupported text document.</p>;
  const renderedPages =
    Array.isArray(pages) &&
    pages.length > 0 &&
    pages.length <= 24 &&
    pages.every(
      (page) =>
        typeof page === "string" &&
        page.length <= 2_000_000 &&
        /^[A-Za-z0-9+/]+={0,2}$/.test(page),
    ) &&
    pages.reduce((size, page) => size + page.length, 0) <= 12_000_000;
  return (
    <section aria-label={s.data.title}>
      <h3>{s.data.title}</h3>
      {downloads?.length ? (
        <div
          className="fg-document-downloads"
          role="group"
          aria-label="Document downloads"
        >
          {downloads.map(({ label, run }) => (
            <button
              key={label}
              type="button"
              disabled={downloadState === "pending"}
              onClick={() => void downloadFile(run)}
            >
              {label}
            </button>
          ))}
        </div>
      ) : null}
      {downloadState === "failed" && (
        <p role="alert">The download is unavailable.</p>
      )}
      {renderedPages && pages ? (
        <>
          <ol
            className="fg-document-pages"
            aria-label="Rendered document pages"
          >
            {pages.map((page, index) => (
              <li key={index}>
                <img
                  src={`data:image/svg+xml;base64,${page}`}
                  alt={`Page ${index + 1} of ${pages.length}`}
                  loading="lazy"
                />
              </li>
            ))}
          </ol>
          <details className="fg-document-text">
            <summary>Read as text</summary>
            <pre style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>
              {text}
            </pre>
          </details>
        </>
      ) : (
        <pre style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>
          {text}
        </pre>
      )}
    </section>
  );
}
