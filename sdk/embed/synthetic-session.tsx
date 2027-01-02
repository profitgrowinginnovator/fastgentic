import { useEffect, useRef, useState } from "react";
import type { FastgenticClient } from "@fastgentic/client";
import {
  FastgenticProcessTimeline,
  FastgenticSignedPresentation,
} from "@fastgentic/react";
import type { Simulation } from "./synthetic-step";

type Phase =
  | "held"
  | "ready"
  | "starting"
  | "active"
  | "pausing"
  | "paused"
  | "stopped"
  | "complete";
export function SyntheticSession({
  client,
  actor,
  plan,
  dark,
}: {
  client: FastgenticClient;
  actor: string;
  plan: Simulation;
  dark: boolean;
}) {
  const controller = actor === plan.controller;
  const [state, set] = useState<{
    phase: Phase;
    index: number;
    interactive?: boolean;
    history?: string[];
    hold?: string;
    busy?: boolean;
    disconnected?: boolean;
  }>({
    phase: "starting",
    index: 0,
  });
  const click = useRef((_choice: number) => {});
  useEffect(() => {
    const lifetime = new AbortController();
    const { signal } = lifetime;
    let revision: number | undefined;
    let phase: Phase = "ready";
    let sending = false;
    let disconnected = false;
    const request = async (
      data: Parameters<FastgenticClient["rehearsal"]>[0],
    ) => {
      const result = await client.rehearsal(data, signal);
      if (
        signal.aborted ||
        (revision !== undefined &&
          (revision > result.revision ||
            (!disconnected && revision === result.revision)))
      )
        return;
      disconnected = false;
      revision = result.revision;
      phase = result.phase === "resuming" ? "paused" : (result.phase as Phase);
      set({ ...result, phase });
    };
    const disconnectedFromGateway = () => {
      if (signal.aborted || ["complete", "held", "stopped"].includes(phase))
        return;
      disconnected = true;
      set((previous) => ({ ...previous, disconnected: true }));
    };
    click.current = async (choice) => {
      if (signal.aborted || disconnected || sending || revision === undefined)
        return;
      sending = true;
      try {
        if (choice >= 0) await request({ op: "choose", revision, choice });
        else if (controller)
          await request({
            op:
              phase === "ready"
                ? choice === -2
                  ? "interactive"
                  : "start"
                : phase === "paused"
                  ? "resume"
                  : "pause",
            revision,
          });
      } catch {
        // The operation may have committed before the connection failed.
        // Read the authoritative revision. Never resend a decision.
        try {
          await request({ op: "join" });
        } catch {
          disconnectedFromGateway();
        }
      } finally {
        sending = false;
      }
    };
    void (async () => {
      while (!signal.aborted) {
        try {
          await request({ op: "join", revision });
        } catch {
          disconnectedFromGateway();
          await new Promise((resolve) => setTimeout(resolve, 2000));
          continue;
        }
        if (["complete", "held", "stopped"].includes(phase)) break;
        if (phase === "ready")
          await new Promise((resolve) => setTimeout(resolve, 1000));
      }
    })();
    return () => lifetime.abort();
  }, [client, actor, plan, controller]);
  const { phase, index, interactive } = state;
  const ui = plan.interactive;
  const steps = interactive ? plan.interactive!.steps : plan.steps;
  const current = steps[index];
  const decision =
    interactive && phase === "active" ? current?.decision : undefined;
  const mine =
    !state.disconnected && decision && actor === current.actor && !state.busy;
  const complete = phase === "complete",
    stopped = phase === "stopped",
    held = phase === "held";
  const stage =
    phase === "ready"
      ? 0
      : complete
        ? (ui?.milestones.length ?? 1) - 1
        : (current?.stage ?? 0);
  const active = phase === "active";
  const controls: {
    id: string;
    reference: string;
    label: string;
    value: number;
  }[] = [];
  const elements: Record<string, unknown> = {};
  function add(
    id: string,
    type: string,
    props: Record<string, unknown>,
    children?: string[],
  ) {
    elements[id] = { type, props, ...(children ? { children } : {}) };
    return id;
  }
  const answer = (id: string, text: string) => add(id, "Answer", { text });
  function button(label: string, value: number) {
    const id = "control" + controls.length;
    controls.push({
      id,
      label,
      value,
      reference: (controls.length + 1).toString(16).padStart(64, "0"),
    });
    elements[id] = {
      type: "ActionButton",
      props: {
        actionId: id,
        emphasis: controls.length === 1 ? "primary" : "secondary",
      },
      on: { press: { action: id } },
    };
    return id;
  }
  const waiting = ui?.people[current?.actor];
  const status = state.disconnected
    ? "Connection lost"
    : complete
      ? "Simulation complete"
      : stopped
        ? "Simulation stopped"
        : held
          ? (ui?.labels.held ?? "On hold")
          : phase === "ready"
            ? "Ready for simulation"
            : phase === "starting"
              ? "Connecting participants"
              : phase === "pausing"
                ? "Pausing after this step"
                : phase === "paused"
                  ? "Paused"
                  : decision
                    ? mine
                      ? waiting + " · Your decision"
                      : state.busy
                        ? "Recording decision"
                        : "Waiting for " + waiting
                    : "Working · " + index + " of " + steps.length;
  const description = state.disconnected
    ? "Checking the current status. Work may still be running."
    : state.hold ||
      (stopped
        ? "Check participant tabs and evidence before continuing. No automatic retry."
        : phase === "ready" && ui
          ? controller
            ? ui.labels.controller
            : ui.labels.participant
          : decision
            ? mine
              ? decision.text
              : state.busy
                ? "Checking your instruction against the current record."
                : "Work continues when the assigned participant responds."
            : plan.notice);
  const parts = [
    add("status", "StatusBadge", {
      label: status,
      tone:
        state.disconnected || held || stopped || decision
          ? "warning"
          : "success",
    }),
    answer("detail", description),
  ];
  if (description !== plan.notice) parts.push(answer("notice", plan.notice));
  if (mine && decision) {
    if (decision.evidence)
      parts.push(
        add("source", "Accordion", { title: "Review evidence" }, [
          answer("excerpt", decision.evidence),
        ]),
      );
    decision.choices.forEach((c, i) => parts.push(button(c.label, i)));
  }
  if (controller && !state.disconnected) {
    if (phase === "ready") {
      if (ui) parts.push(button(ui.labels.start, -2));
      parts.push(button("Start simulation", -1));
    } else if (active && !decision) parts.push(button("Pause automation", -1));
    else if (phase === "paused") parts.push(button("Resume automation", -1));
  }
  const root = [
    add(
      "main",
      "Card",
      { title: mine && decision ? decision.title : plan.subject },
      parts,
    ),
  ];
  const agents = Object.entries(ui?.agents ?? plan.firms);
  const history = state.history ?? [];
  root.push(
    add(
      "firms",
      "Grid",
      { columns: agents.length === 3 ? 3 : 2 },
      agents.map(([id, title], i) => {
        const latest = history.find((t) =>
          steps.some((s) => s.actor === id && s.title === t),
        );
        const text = state.disconnected
          ? "Waiting for an update."
          : complete
            ? (latest ?? "Complete")
            : held || stopped
              ? "No further action."
              : phase === "ready"
                ? "Standing by"
                : ((interactive
                    ? (current?.updates?.[id] ?? ui?.updates[stage]?.[i])
                    : undefined) ??
                  latest ??
                  "Waiting for instructions");
        return add("agent" + i, "Card", { title }, [
          add("mode" + i, "StatusBadge", {
            label: state.disconnected
              ? "Unknown"
              : complete
                ? "Finished"
                : held || stopped || phase === "paused"
                  ? "On hold"
                  : active && current.actor === id
                    ? "Working"
                    : "Automated",
            tone: "neutral",
          }),
          answer("work" + i, text),
        ]);
      }),
    ),
  );
  if (history.length)
    root.push(
      add("history", "RecordDetail", {
        title: "Correspondence and decisions",
        rows: history.slice(0, 5).map((value, i) => ({
          label: i === 0 ? "Latest" : "#" + String(history.length - i),
          value,
        })),
      }),
    );
  add("root", "Stack", { gap: "spacious" }, root);
  return (
    <section
      className="live-session"
      aria-label="Synthetic participants"
      aria-live="polite"
    >
      {ui && (interactive || phase === "ready") && (
        <div className="fg-presentation" data-theme={dark ? "dark" : "light"}>
          <FastgenticProcessTimeline
            spec={{
              component: "ProcessTimeline@1",
              title: ui.labels.progress,
              field: "phase",
              milestones: ui.milestones.map((label, i) => ({
                id: "s" + i,
                label,
              })),
              exceptions: [],
            }}
            record={{ phase: "s" + stage }}
          />
        </div>
      )}
      <FastgenticSignedPresentation
        key={phase + index + status}
        theme={dark ? "dark" : "light"}
        spec={{
          catalogue: "fastgentic.presentation@1",
          root: "root",
          elements,
        }}
        actions={controls.map(({ id, label, reference }) => ({
          id,
          label,
          reference,
        }))}
        onAction={async (ref) => {
          const action = controls.find((a) => a.reference === ref);
          if (action) click.current(action.value);
        }}
      />
    </section>
  );
}
