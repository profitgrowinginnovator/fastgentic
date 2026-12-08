import React, { useState, useMemo, useRef } from "react";
import { Button, ScrollView, Text, TextInput } from "react-native";
import {
  FastgenticAssistant,
  FastgenticProvider,
  FastgenticWorkspace,
} from "@fastgentic/react-native";

export default function App({ previousExecution, rememberExecution, fetch, accessTokenProvider }) {
  const runSequence = useRef(0);
  const [token, setToken] = useState("");
  const [reference, setReference] = useState("synthetic-42");
  const [consent, setConsent] = useState(false);
  const [node, setNode] = useState("edge-a");
  const getAccessToken = useMemo(
    () => accessTokenProvider ? accessTokenProvider(token) : async () => token,
    [token, accessTokenProvider],
  );
  return (
    <ScrollView keyboardShouldPersistTaps="handled" contentContainerStyle={{ padding: 24 }}>
      <Text>Network desk</Text>
      <TextInput
        accessibilityLabel="Local access token"
        secureTextEntry
        autoCapitalize="none"
        value={token}
        onChangeText={setToken}
      />
      <TextInput
        accessibilityLabel="Network node"
        value={node}
        onChangeText={setNode}
      />
      <FastgenticProvider
        endpoint="http://127.0.0.1:49414"
        fetch={fetch}
        allowLocalHttp
        getAccessToken={getAccessToken}
      >
        <FastgenticAssistant
          label="Ask about this node"
          request={() => ({
            threadId: "network",
            runId: `mobile-${Date.now()}-${++runSequence.current}`,
            text: node,
          })}
        />
        <FastgenticWorkspace
          allowShare
          executionId={previousExecution}
          onExecution={rememberExecution}
          application="network"
          capability="topology"
          input={{ node }}
          label="Read topology record"
        />
        <Text>Customer onboarding</Text>
        <TextInput
          accessibilityLabel="Application reference"
          value={reference}
          onChangeText={setReference}
        />
        <Button
          title={consent ? "Consent received" : "Record consent"}
          onPress={() => setConsent((v) => !v)}
        />
        <FastgenticWorkspace
          application="onboarding"
          capability="start"
          input={{ reference, consent }}
          label="Record onboarding"
        />
      </FastgenticProvider>
    </ScrollView>
  );
}
