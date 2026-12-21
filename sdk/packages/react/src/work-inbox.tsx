import { useEffect, useRef, useState } from "react";
import type { FastgenticClient } from "@fastgentic/client";
import { FastgenticSignedPresentation } from "./presentation.js";

type Screen = Awaited<ReturnType<FastgenticClient["workScreen"]>>;
type Props = {
  client: Pick<FastgenticClient, "workScreen">;
  queues: readonly string[];
  theme?: "system" | "light" | "dark";
};

export function FastgenticWorkInbox({ client, queues, theme }: Props) {
  const [screen, setScreen] = useState<Screen>();
  const [error, setError] = useState(false);
  const [refresh, reload] = useState(0);
  const lifetime = useRef<AbortController | undefined>(undefined);
  const identity = JSON.stringify(queues);
  useEffect(() => {
    const controller = new AbortController();
    lifetime.current = controller;
    setScreen(undefined);
    setError(false);
    void client
      .workScreen(
        queues,
        { history: false, task: null, page: 0 },
        undefined,
        controller.signal,
      )
      .then((next) => {
        if (!controller.signal.aborted) setScreen(next);
      })
      .catch(() => {
        if (!controller.signal.aborted) setError(true);
      });
    return () => controller.abort();
  }, [client, identity, refresh]);
  if (error)
    return (
      <section role="alert">
        The current work state could not be confirmed.{" "}
        <button type="button" onClick={() => reload((n) => n + 1)}>
          Reload inbox
        </button>
      </section>
    );
  if (!screen) return <p role="status">Loading work inbox…</p>;
  return (
    <section className="fg-work-inbox" aria-label="Reviewer workspace">
      <FastgenticSignedPresentation
        key={JSON.stringify(screen.page) + refresh}
        theme={theme}
        spec={screen.spec}
        actions={screen.actions}
        onAction={async (reference, text) => {
          const signal = lifetime.current?.signal;
          if (!signal || signal.aborted) return;
          try {
            const next = await client.workScreen(
              queues,
              screen.page,
              { reference, text },
              signal,
            );
            if (!signal.aborted) setScreen(next);
          } catch {
            if (!signal.aborted) setError(true);
          }
        }}
      />
    </section>
  );
}
