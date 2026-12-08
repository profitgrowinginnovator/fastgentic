import { useEffect, useRef, useState } from "react";
import { Button, Text, View } from "react-native";
import { useFastgentic } from "@fastgentic/react/hooks";

export interface DocumentPicker {
  requestPermission(signal: AbortSignal): Promise<boolean>;
  // The host returns null when the user dismisses the operating-system picker.
  pick(signal: AbortSignal): Promise<Uint8Array | null>;
}

export function ReviewedDocumentPicker({
  task,
  picker,
}: {
  task: string;
  picker: DocumentPicker;
}) {
  const client = useFastgentic();
  const active = useRef<AbortController | null>(null);
  const [status, setStatus] = useState("idle");
  useEffect(() => {
    setStatus("idle");
    return () => {
      active.current?.abort();
      active.current = null;
    };
  }, [client, task, picker]);
  async function select() {
    if (active.current) return;
    const controller = new AbortController();
    active.current = controller;
    const signal = controller.signal;
    setStatus("opening");
    try {
      const allowed = await picker.requestPermission(signal);
      if (signal.aborted) return;
      if (!allowed) {
        setStatus("Permission denied");
        return;
      }
      const bytes = await picker.pick(signal);
      if (signal.aborted) return;
      if (!bytes) {
        setStatus("Selection cancelled");
        return;
      }
      await client.importReviewedDocument(task, bytes, signal);
      if (!signal.aborted) setStatus("Document imported");
    } catch {
      if (!signal.aborted) setStatus("Import failed");
    } finally {
      if (active.current === controller) active.current = null;
    }
  }
  return (
    <View>
      <Button
        title="Select reviewed document"
        disabled={status === "opening"}
        onPress={() => void select()}
      />
      <Text accessibilityLiveRegion="polite">
        {status === "idle" || status === "opening" ? "" : status}
      </Text>
    </View>
  );
}
