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
  const background = useRef<AbortController | undefined>(undefined);
  const submitting = useRef(false);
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
  // Re-read the current page on return. Never replace an open decision form,
  // retry a submission or let an older background read undo an action.
  useEffect(() => {
    if (error || !screen || screen.page.task !== null) return;
    const refreshPage = () => {
      if (document.hidden || submitting.current || background.current) return;
      const controller = new AbortController();
      background.current = controller;
      void client.workScreen(queues, screen.page, undefined, controller.signal)
        .then((next) => {
          if (!controller.signal.aborted) setScreen(next);
        })
        .catch(() => {
          if (!controller.signal.aborted) setError(true);
        })
        .finally(() => {
          if (background.current === controller) background.current = undefined;
        });
    };
    window.addEventListener("focus", refreshPage);
    document.addEventListener("visibilitychange", refreshPage);
    return () => {
      window.removeEventListener("focus", refreshPage);
      document.removeEventListener("visibilitychange", refreshPage);
      background.current?.abort();
      background.current = undefined;
    };
  }, [client, identity, screen, error]);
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
          if (!signal || signal.aborted || submitting.current) return;
          submitting.current = true;
          background.current?.abort();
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
          } finally {
            submitting.current = false;
          }
        }}
      />
    </section>
  );
}
