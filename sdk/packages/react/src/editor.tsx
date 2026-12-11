import { useEffect, useState } from "react";
import { z } from "zod";
import { FastgenticFileUpload } from "./upload.js";
const label = z.string().trim().min(1).max(120);
export const documentEditorSchema = z.strictObject({
  component: z.literal("DocumentEditor@1"),
  title: label,
  retrieveLabel: label,
  downloadLabel: label,
  uploadLabel: label,
  submitLabel: label,
  filename: z.string().regex(/^[A-Za-z0-9][A-Za-z0-9_-]{0,79}\.docx$/),
  maxBytes: z.number().int().min(1).max(1048576),
});
export function FastgenticDocumentEditor({
  spec,
  original,
  bytes,
  retrieve,
  select,
  submit,
  selected,
  busy = false,
}: {
  spec: unknown;
  original: string;
  bytes?: Uint8Array<ArrayBuffer>;
  retrieve: () => void;
  select: (f: File | null) => void;
  submit: () => void;
  selected: boolean;
  busy?: boolean;
}) {
  const view = documentEditorSchema.safeParse(spec);
  const bound = view.success ? view.data.maxBytes : 0;
  const [download, setDownload] = useState<{
      bytes: Uint8Array<ArrayBuffer>;
      digest: string;
      href: string;
    } | null>(null),
    [invalid, setInvalid] = useState(false);
  useEffect(() => {
    let live = true,
      url = "";
    setDownload(null);
    setInvalid(false);
    if (bytes) {
      if (
        !(bytes instanceof Uint8Array) ||
        !bytes.length ||
        bytes.length > bound ||
        !/^[a-f0-9]{64}$/.test(original)
      )
        setInvalid(true);
      else {
        const copy = new Uint8Array(bytes);
        void crypto.subtle
          .digest("SHA-256", copy)
          .then((hash) => {
            if (!live) return;
            if (
              Array.from(new Uint8Array(hash), (x) =>
                x.toString(16).padStart(2, "0"),
              ).join("") !== original
            ) {
              setInvalid(true);
              return;
            }
            url = URL.createObjectURL(
              new Blob([copy], {
                type: "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
              }),
            );
            setDownload({ bytes, digest: original, href: url });
          })
          .catch(() => {
            if (live) setInvalid(true);
          });
      }
    }
    return () => {
      live = false;
      if (url) URL.revokeObjectURL(url);
    };
  }, [bytes, original, bound]);
  if (!view.success || !/^[a-f0-9]{64}$/.test(original))
    return <p role="alert">Invalid editor reference.</p>;
  const d = view.data;
  return (
    <section aria-label={d.title}>
      <button disabled={busy} onClick={retrieve}>
        {d.retrieveLabel}
      </button>
      {download && download.bytes === bytes && download.digest === original && (
        <p>
          <a download={d.filename} href={download.href}>
            {d.downloadLabel}
          </a>
        </p>
      )}
      {invalid && <p role="alert">Original document failed verification.</p>}
      <FastgenticFileUpload
        spec={{
          component: "FileUpload@1",
          label: d.uploadLabel,
          extensions: [".docx"],
          maxBytes: d.maxBytes,
        }}
        disabled={busy}
        onSelect={select}
      />
      <button disabled={busy || !selected} onClick={submit}>
        {d.submitLabel}
      </button>
    </section>
  );
}
