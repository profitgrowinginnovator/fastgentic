// Installed only in the hosted qualification starter.
import React, { useState } from "react";
import { Button, ScrollView, Text, TextInput, View } from "react-native";
import { SafeAreaProvider, SafeAreaView } from "react-native-safe-area-context";
import {
  FastgenticExecutionPresentation,
  FastgenticProvider,
  FastgenticSignedPresentation,
  useFastgentic,
} from "@fastgentic/react-native";
import { fetch as nativeFetch } from "react-native-nitro-fetch";
import Starter from "./Starter";

const transport = (url, init) =>
  nativeFetch(String(url), { ...init, stream: true });

const localReference = "a".repeat(64);
const spec = {
  root: "card",
  elements: {
    card: {
      type: "Card",
      props: { title: "Catalogue fixture" },
      children: ["record", "approve", "sign"],
    },
    record: {
      type: "RecordDetail",
      props: {
        title: "Review details",
        rows: [{ label: "Record", value: "Synthetic fixture" }],
      },
    },
    approve: {
      type: "ActionButton",
      props: { actionId: "approve" },
      on: { press: { action: "approve" } },
    },
    sign: {
      type: "ActionButton",
      props: { actionId: "sign" },
      on: { press: { action: "sign" } },
    },
  },
};
const actions = [
  { id: "approve", label: "Confirm fixture", reference: localReference },
  {
    id: "sign",
    label: "Sign fixture",
    reference: "b".repeat(64),
    sandbox_document: "Synthetic document",
  },
];

function SignedHandoff({ sessionKey, credentialReady }) {
  const client = useFastgentic();
  const [execution, setExecution] = useState();
  const [status, setStatus] = useState("");
  async function invoke() {
    setStatus("Opening handoff…");
    try {
      const record = await client.invoke({
        application: "service",
        capability: "incident",
        input: { ticket: "Hosted native handoff" },
      });
      setExecution(record.execution);
      setStatus("");
    } catch (error) {
      const code = Number.isInteger(error?.status)
        ? ` (HTTP ${error.status})`
        : "";
      setStatus("Could not open signed handoff" + code);
    }
  }
  async function resume() {
    setStatus("Resuming handoff…");
    try {
      const { snapshot } = await client.executionState(execution);
      if (snapshot?.status !== "runnable") throw new Error("Handoff pending");
      const completed = await client.resume(
        execution,
        undefined,
        snapshot.revision,
      );
      if (completed.status !== "completed")
        throw new Error("Handoff did not complete");
      setStatus("Signed handoff completed");
    } catch {
      setStatus("Could not resume signed handoff");
    }
  }
  return (
    <View>
      <Text accessibilityLiveRegion="polite">
        {execution ? "Signed handoff opened" : status}
      </Text>
      {execution ? (
        <>
          <FastgenticExecutionPresentation
            execution={execution}
            sessionKey={sessionKey}
          />
          <Button title="Resume signed handoff" onPress={() => void resume()} />
          <Text accessibilityLiveRegion="polite">{status}</Text>
        </>
      ) : (
        <Button
          title="Open signed handoff"
          disabled={!credentialReady || status === "Opening handoff…"}
          onPress={() => void invoke()}
        />
      )}
    </View>
  );
}

function SignedCatalogue() {
  const [token, setToken] = useState("");
  const [generation, setGeneration] = useState(0);
  return (
    <>
      <TextInput
        accessibilityLabel="Signed catalogue credential"
        autoCapitalize="none"
        autoCorrect={false}
        autoComplete="off"
        secureTextEntry
        value={token}
        onChangeText={(value) => {
          setToken(value);
          setGeneration((current) => current + 1);
        }}
      />
      <FastgenticProvider
        endpoint="http://127.0.0.1:49415"
        fetch={transport}
        allowLocalHttp
        getAccessToken={async () => token}
      >
        <SignedHandoff
          key={generation}
          sessionKey={String(generation)}
          credentialReady={/^[a-f0-9]{64}$/.test(token)}
        />
      </FastgenticProvider>
    </>
  );
}

export default function CatalogueApp() {
  const [screen, setScreen] = useState(false);
  const [notice, setNotice] = useState("");
  return (
    <SafeAreaProvider>
      <SafeAreaView style={{ flex: 1 }}>
        {screen === "signed" ? (
          <ScrollView
            keyboardShouldPersistTaps="handled"
            contentContainerStyle={{ padding: 24, gap: 16 }}
          >
            <Button
              title="Return to starter"
              onPress={() => setScreen(false)}
            />
            <SignedCatalogue />
          </ScrollView>
        ) : screen ? (
          <ScrollView contentContainerStyle={{ padding: 24, gap: 16 }}>
            <Button
              title="Return to starter"
              onPress={() => setScreen(false)}
            />
            <FastgenticSignedPresentation
              spec={spec}
              actions={actions}
              onAction={(reference) =>
                setNotice(
                  reference === localReference
                    ? "Fixture action received"
                    : "Unexpected action",
                )
              }
              onOpenWorkspace={() => setNotice("Workspace fallback requested")}
            />
            <Text accessibilityLiveRegion="polite">{notice}</Text>
          </ScrollView>
        ) : (
          <View style={{ flex: 1 }}>
            <Starter />
            <Button
              title="Test signed handoff"
              onPress={() => setScreen("signed")}
            />
            <Button
              title="Test catalogue"
              onPress={() => {
                setNotice("");
                setScreen(true);
              }}
            />
          </View>
        )}
      </SafeAreaView>
    </SafeAreaProvider>
  );
}
