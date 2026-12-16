// Installed only in the hosted qualification starter.
import React, { useState } from "react";
import { Button, ScrollView, Text, View } from "react-native";
import { SafeAreaProvider, SafeAreaView } from "react-native-safe-area-context";
import { FastgenticSignedPresentation } from "@fastgentic/react-native";
import Starter from "./Starter";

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

export default function CatalogueApp() {
  const [screen, setScreen] = useState(false);
  const [notice, setNotice] = useState("");
  return (
    <SafeAreaProvider>
      <SafeAreaView style={{ flex: 1 }}>
        {screen ? (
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
