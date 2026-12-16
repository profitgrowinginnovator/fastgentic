import { useEffect, useRef, useState } from "react";
import { Button, Text, View } from "react-native";
import type { FastgenticClient } from "@fastgentic/client";
import { useFastgentic } from "@fastgentic/react/hooks";
import { FastgenticSignedPresentation } from "./presentation.js";

type Update = Exclude<
  Awaited<
    ReturnType<ReturnType<FastgenticClient["observeExecution"]>["next"]>
  >["value"],
  void
>;
type Result = {
  client: FastgenticClient;
  execution: string;
  attempt: number;
  sessionKey: string;
} & ({ state: "ready"; update: Update } | { state: "error" });

export function FastgenticExecutionPresentation({
  execution,
  sessionKey,
  onOpenWorkspace,
}: {
  execution: string;
  sessionKey: string;
  onOpenWorkspace?: (execution: string) => void;
}) {
  const client = useFastgentic();
  const [attempt, setAttempt] = useState(0);
  const [result, setResult] = useState<Result>();
  const lifecycle = useRef<AbortController | null>(null);
  const submitted = useRef(new Set<string>());
  const submitting = useRef(false);
  const [busy, setBusy] = useState(false);
  const [actionError, setActionError] = useState(false);

  useEffect(() => {
    submitted.current.clear();
    setActionError(false);
  }, [client, execution, sessionKey]);

  useEffect(() => {
    const controller = new AbortController();
    lifecycle.current = controller;
    submitting.current = false;
    setBusy(false);
    const context = { client, execution, attempt, sessionKey };
    async function observe() {
      try {
        for await (const update of client.observeExecution(execution, {
          signal: controller.signal,
        })) {
          if (controller.signal.aborted) return;
          if (update.snapshot)
            setResult({ ...context, state: "ready", update });
        }
      } catch {
        if (!controller.signal.aborted)
          setResult({ ...context, state: "error" });
      }
    }
    void observe();
    return () => controller.abort();
  }, [client, execution, attempt, sessionKey]);

  const current =
    result?.client === client &&
    result.execution === execution &&
    result.attempt === attempt &&
    result.sessionKey === sessionKey
      ? result
      : undefined;
  if (!current)
    return <Text accessibilityLiveRegion="polite">Loading workspace…</Text>;
  if (current.state === "error") {
    return (
      <View>
        <Text accessibilityRole="alert">
          The workspace connection was interrupted.
        </Text>
        <Button
          title="Reconnect"
          onPress={() => setAttempt((value) => value + 1)}
        />
      </View>
    );
  }
  const view = current.update.presentation;
  if (!view?.spec) {
    return (
      <Text accessibilityLiveRegion="polite">
        {current.update.fallback ??
          "No presentation is available for this execution."}
      </Text>
    );
  }
  async function act(reference: string) {
    const controller = lifecycle.current;
    if (
      !controller ||
      controller.signal.aborted ||
      submitting.current ||
      submitted.current.has(reference)
    )
      return;
    submitting.current = true;
    submitted.current.add(reference);
    if (submitted.current.size > 64) {
      const oldest = submitted.current.values().next().value;
      if (oldest !== undefined) submitted.current.delete(oldest);
    }
    setBusy(true);
    setActionError(false);
    try {
      await client.performPresentationAction(
        execution,
        reference,
        controller.signal,
      );
    } catch {
      if (!controller.signal.aborted) setActionError(true);
    }
    if (!controller.signal.aborted) setAttempt((value) => value + 1);
  }
  return (
    <View>
      <FastgenticSignedPresentation
        spec={view.spec}
        patches={view.patches}
        actions={view.actions}
        onAction={(reference) => void act(reference)}
        actionDisabled={busy}
        submittedReferences={submitted.current}
        onOpenWorkspace={
          onOpenWorkspace ? () => onOpenWorkspace(execution) : undefined
        }
      />
      {actionError && (
        <Text accessibilityRole="alert">
          Action could not be confirmed. Review the current execution before
          trying again.
        </Text>
      )}
    </View>
  );
}
