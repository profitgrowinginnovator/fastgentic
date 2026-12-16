import { useEffect, useRef, useState } from "react";
import { Button, Share, Text, View } from "react-native";
import {
  JSONUIProvider,
  Renderer,
  type ComponentRenderProps,
} from "@json-render/react-native";
import {
  useAssistant,
  useWorkspace,
  useFastgentic,
} from "@fastgentic/react/hooks";
import type { AgentInput } from "@fastgentic/client";
export {
  FastgenticProvider,
  useFastgentic,
  useAssistant,
  useWorkspace,
} from "@fastgentic/react/hooks";

const registry = {
  Answer: ({ element }: ComponentRenderProps<{ text: string }>) => (
    <Text testID="fastgentic-assistant-answer" accessibilityLiveRegion="polite">{element.props.text}</Text>
  ),
};
export function FastgenticAssistant({
  request,
  label = "Ask",
  loadingLabel = "Working…",
  errorLabel = "Request failed",
}: {
  request: () => AgentInput;
  label?: string;
  loadingLabel?: string;
  errorLabel?: string;
}) {
  const { run, text, status } = useAssistant();
  const spec = {
    root: "answer",
    elements: { answer: { type: "Answer", props: { text }, children: [] } },
  };
  return (
    <View>
      <Button
        title={status === "loading" ? loadingLabel : label}
        disabled={status === "loading"}
        onPress={() => void run(request())}
      />
      {status === "error" && (
        <Text accessibilityRole="alert">{errorLabel}</Text>
      )}
      <JSONUIProvider registry={registry}>
        <Renderer spec={spec} registry={registry} includeStandard={false} />
      </JSONUIProvider>
    </View>
  );
}

function ShareReference({ execution }: { execution: string }) {
  const client = useFastgentic();
  const active = useRef<AbortController | null>(null);
  const [status, setStatus] = useState("");
  useEffect(() => {
    setStatus("");
    return () => {
      active.current?.abort();
      active.current = null;
    };
  }, [client, execution]);
  async function share() {
    if (active.current) return;
    const current = new AbortController();
    active.current = current;
    setStatus("Opening");
    try {
      const reference = await client.shareReference(execution, current.signal);
      if (current.signal.aborted) return;
      const result = await Share.share({ message: reference });
      if (!current.signal.aborted)
        setStatus(
          result.action === Share.dismissedAction
            ? "Sharing cancelled"
            : "Share sheet completed",
        );
    } catch {
      if (!current.signal.aborted) setStatus("Sharing unavailable");
    } finally {
      if (active.current === current) active.current = null;
    }
  }
  return (
    <View>
      <Button
        title="Share execution reference"
        disabled={status === "Opening"}
        onPress={() => void share()}
      />
      <Text accessibilityLiveRegion="polite">{status}</Text>
    </View>
  );
}

export function FastgenticWorkspace({
  allowShare = false,
  application,
  capability,
  input,
  executionId,
  onExecution,
  restoreLabel = "Restore previous execution",
  label = "Submit",
  resumeLabel = "Resume",
  errorLabel = "Request failed",
}: {
  allowShare?: boolean;
  application: string;
  capability: string;
  input: unknown;
  executionId?: string;
  onExecution?: (value: import("@fastgentic/client").Execution) => void;
  restoreLabel?: string;
  label?: string;
  resumeLabel?: string;
  errorLabel?: string;
}) {
  const { busy, error, invoke, resume, execution, restore } =
    useWorkspace(onExecution);
  return (
    <View>
      <Button
        title={label}
        disabled={busy}
        onPress={() => void invoke(application, capability, input)}
      />
      {executionId && !execution && (
        <Button
          title={restoreLabel}
          disabled={busy}
          onPress={() => void restore(executionId)}
        />
      )}
      {execution?.status === "runnable" && (
        <Button
          title={resumeLabel}
          disabled={busy}
          onPress={() => void resume(execution.execution)}
        />
      )}
      {allowShare && execution && (
        <ShareReference execution={execution.execution} />
      )}
      {error && <Text accessibilityRole="alert">{errorLabel}</Text>}
      <Text accessibilityLiveRegion="polite">
        {execution?.output_json ?? execution?.status}
      </Text>
    </View>
  );
}
export {
  ReviewedDocumentPicker,
  type DocumentPicker,
} from "./document-action.js";

export { FastgenticSignedPresentation } from "./presentation.js";

export { FastgenticExecutionPresentation } from "./execution-presentation.js";
