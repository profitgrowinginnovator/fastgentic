import { useEffect, useRef, useState } from "react";
import { FastgenticError, type FastgenticClient } from "@fastgentic/client";
import type { DocumentRoute } from "./workspace-documents";

const formats = {
  pmd: "text/plain",
  pdf: "application/pdf",
  html: "text/html",
  page: "image/svg+xml",
} as const;

function asBase64(blob: Blob) {
  return new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === "string")
        resolve(reader.result.split(",", 2)[1]);
      else reject(Error("Invalid rendered page"));
    };
    reader.onerror = () => reject(Error("Rendered page unavailable"));
    reader.readAsDataURL(blob);
  });
}

export function usePublication(
  client: FastgenticClient,
  delivery: DocumentRoute["document"]["delivery"],
  input: Record<string, unknown> | undefined,
  count: number | undefined,
  title: string | undefined,
) {
  const [preview, setPreview] = useState<{
    input: typeof input;
    text: string;
    pages: string[];
    ready: boolean;
  }>();
  const [error, setError] = useState<typeof input>();
  const [retry, setRetry] = useState(0);
  const active = useRef<AbortSignal | null>(null);

  useEffect(() => {
    setPreview(undefined);
    setError(undefined);
    if (!delivery || !input || !count) return;
    const binding = delivery;
    const controller = new AbortController();
    const { signal } = controller;
    active.current = signal;
    // Reads are serial because the gateway has a bounded shared admission queue.
    async function read(format: keyof typeof formats, page: number) {
      const request = {
        ...input,
        [binding.formatInput]: format,
        [binding.pageInput]: page,
      };
      for (const delay of [250, 550, 1000]) {
        try {
          return await client.readArtifact(request, formats[format], signal);
        } catch (error) {
          if (
            signal.aborted ||
            !(error instanceof FastgenticError) ||
            error.status !== 429
          )
            throw error;
        }
        await new Promise<void>((resolve) => setTimeout(resolve, delay));
      }
      return client.readArtifact(request, formats[format], signal);
    }
    void (async () => {
      const pmd = await (await read("pmd", 0)).text();
      const text = pmd
        .split(/^%PMD:body\s*$/m)[1]
        ?.split(/^%PMD:/m)[0]
        ?.trim();
      if (!text) throw Error("Invalid PMD body");
      let pages: string[] = [];
      for (let page = 1; page <= count; page++) {
        const encoded = await asBase64(await read("page", page));
        if (
          encoded.length > 2_000_000 ||
          pages.reduce((size, item) => size + item.length, encoded.length) >
            12_000_000
        )
          throw Error("Rendered publication exceeds the preview budget");
        pages = [...pages, encoded];
        if (signal.aborted) return;
        setPreview({
          input,
          text: text.slice(0, 16000),
          pages,
          ready: page === count,
        });
      }
    })().catch(() => {
      if (!signal.aborted) setError(input);
    });
    return () => controller.abort();
  }, [client, delivery, input, count, retry]);

  const downloads =
    delivery && input && count && (preview?.ready || error === input)
      ? (["pmd", "pdf", "html"] as const).map((format) => ({
          label: "Download " + format.toUpperCase(),
          async run() {
            const signal = active.current;
            if (!signal || signal.aborted) throw Error("Document view changed");
            const blob = await client.readArtifact(
              {
                ...input,
                [delivery.formatInput]: format,
                [delivery.pageInput]: 0,
              },
              formats[format],
              signal,
            );
            if (signal.aborted) throw Error("Document view changed");
            const link = document.createElement("a");
            const url = URL.createObjectURL(blob);
            link.href = url;
            link.download =
              (title?.replace(/[^a-zA-Z0-9_-]+/g, "-").slice(0, 90) ||
                "document") +
              "." +
              format;
            link.click();
            setTimeout(() => URL.revokeObjectURL(url), 30000);
          },
        }))
      : undefined;
  return {
    preview: preview?.input === input ? preview : undefined,
    failed: Boolean(input && error === input),
    downloads,
    retry: () => setRetry((value) => value + 1),
  };
}
