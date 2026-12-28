import { useEffect, useRef, useState } from "react";
import type { FastgenticClient } from "@fastgentic/client";
import {
  FastgenticProcessTimeline,
  FastgenticSignedPresentation,
} from "@fastgentic/react";
import {
  interactiveSteps,
  command,
  runStep,
  type Directory,
  type Simulation,
} from "./synthetic-step";

// Only public, fictional fixture sessions. Broadcasts carry progress hints,
// never invitations, action references, model output or request payloads.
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
  detail,
  dark,
}: {
  client: FastgenticClient;
  actor: string;
  plan: Simulation;
  detail: Directory;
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
  }>({
    phase: "ready",
    index: 0,
  });
  const click = useRef((_choice: number) => {});
  useEffect(() => {
    const channel = new BroadcastChannel("synthetic-session:" + plan.caseId);
    const lifetime = new AbortController();
    const signal = lifetime.signal;
    let steps = plan.steps,
      interactive = false,
      decision = -1,
      hold = "";
    const history: string[] = [];
    const chooseMode = (mode: boolean) => {
      interactive = mode;
      steps = mode ? interactiveSteps(plan) : plan.steps;
    };
    let session = "",
      index = 0,
      phase: Phase = "ready",
      running = false,
      toggling = false;
    const members = new Set(plan.steps.map((s) => s.actor));
    const participant = crypto.randomUUID();
    const present = new Map([[actor, participant]]);
    let timer: number | undefined;
    const send = (type: string) =>
      channel.postMessage({
        type,
        interactive,
        decision: type === "done" || type === "advance" ? decision : undefined,
        session,
        index,
        actor,
        participant,
        roster: type === "active" ? Object.fromEntries(present) : undefined,
      });
    const show = (next: Phase) => {
      phase = next;
      set({
        phase,
        index,
        interactive,
        history: [...history],
        hold,
        busy: running,
      });
    };
    const stop = () => {
      if (signal.aborted || phase === "stopped" || phase === "complete") return;
      send("stop");
      clearTimeout(timer);
      show("stopped");
      lifetime.abort();
    };
    const deadline = () => {
      clearTimeout(timer);
      if (phase === "starting" || !interactive || !steps[index]?.decision)
        timer = window.setTimeout(stop, 300000);
    };
    const execute = async (choice = -1) => {
      if (
        signal.aborted ||
        running ||
        phase !== "active" ||
        steps[index]?.actor !== actor
      )
        return;
      const step = steps[index];
      const prompt = interactive ? step.decision : undefined;
      if (prompt && !prompt.choices[choice]) return;
      if (interactive && plan.interactive!.people[actor] && !prompt)
        return stop();
      decision = choice;
      running = true;
      show(phase);
      clearTimeout(timer);
      timer = window.setTimeout(stop, 300000);
      try {
        const selected = prompt?.choices[choice];
        if (!selected || selected.action !== null) {
          const current = selected
            ? { ...step, label: selected.action! }
            : step;
          await runStep(
            client,
            actor,
            { ...plan, steps: [current] },
            0,
            detail,
            signal,
          );
        }
        if (!signal.aborted) {
          running = false;
          if (controller) await commitStep();
          else send("done");
        }
      } catch {
        stop();
      }
    };
    // The controller orders all progress messages. A pause is acknowledged
    // only after the active participant has received its outstanding receipt.
    async function commitStep() {
      if (phase === "pausing" && index + 1 < steps.length) {
        toggling = true;
        try {
          await command(client, plan, signal, "Pause automation");
          if (signal.aborted) return;
          clearTimeout(timer);
          show("paused");
          toggling = false;
          send("paused");
        } catch {
          stop();
          return;
        }
      }
      send("advance");
      advance();
    }
    function advance() {
      const step = steps[index];
      const prompt = interactive ? step.decision : undefined;
      const selected = prompt?.choices[decision];
      if (prompt && !selected) return stop();
      if (selected?.hold) {
        clearTimeout(timer);
        hold =
          actor === step.actor
            ? selected.hold
            : "New instructions or amended evidence are required before continuing.";
        show("held");
        lifetime.abort();
        return;
      }
      history.unshift(selected?.receipt ?? step.title);
      index = selected?.next
        ? steps.findIndex((s) => s.id === selected.next)
        : index + 1;
      decision = -1;
      running = false;
      if (index === steps.length) {
        clearTimeout(timer);
        show("complete");
        return;
      }
      show(phase);
      if (phase === "active") {
        deadline();
        void execute();
      }
    }
    async function activate() {
      if (
        !controller ||
        phase !== "starting" ||
        present.size !== members.size ||
        toggling
      )
        return;
      toggling = true;
      try {
        await command(client, plan, signal, "Start automation");
        if (signal.aborted) return;
        send("active");
        show("active");
        deadline();
        void execute();
      } catch {
        stop();
      } finally {
        toggling = false;
      }
    }
    channel.onmessage = ({ data: m }) => {
      if (!m || signal.aborted || !members.has(m.actor)) return;
      if (
        m.type === "join" &&
        m.actor === plan.controller &&
        phase === "ready" &&
        !controller
      ) {
        chooseMode(m.interactive === true);
        session = m.session;
        show("starting");
        deadline();
        send("present");
        return;
      }
      if (!session || session !== m.session || m.interactive !== interactive)
        return;
      if (m.type === "stop") return stop();
      if (m.index !== index) return;
      if (m.type === "present" && controller && phase === "starting") {
        if (present.has(m.actor)) return stop();
        present.set(m.actor, m.participant);
        void activate();
      }

      if (
        m.actor === plan.controller &&
        m.type === "active" &&
        (phase === "starting" || phase === "paused")
      ) {
        if (
          m.roster?.[actor] !== participant ||
          (phase === "paused" && present.get(m.actor) !== m.participant)
        )
          return stop();
        for (const id of members) present.set(id, m.roster[id]);
        show("active");
        deadline();
        void execute();
      }
      if (
        m.actor === plan.controller &&
        m.type === "paused" &&
        present.get(m.actor) === m.participant &&
        phase === "active"
      ) {
        show("paused");
        clearTimeout(timer);
      }
      if (
        controller &&
        !toggling &&
        m.type === "done" &&
        present.get(m.actor) === m.participant &&
        m.actor === steps[index]?.actor &&
        m.actor !== actor &&
        (phase === "active" || phase === "pausing")
      ) {
        decision = m.decision;
        void commitStep();
      }
      if (
        !controller &&
        m.type === "advance" &&
        m.actor === plan.controller &&
        present.get(m.actor) === m.participant &&
        (phase === "active" || phase === "paused")
      ) {
        decision = m.decision;
        advance();
      }
    };
    if (controller) {
      // Reopening a used session must never offer a second simulation.
      void client
        .workScreen(
          ["@authorized"],
          { history: false, task: null, page: 0 },
          undefined,
          signal,
        )
        .then((screen) => {
          if (
            !signal.aborted &&
            phase === "ready" &&
            !screen.actions.some(
              (action) => action.label === "Start automation",
            )
          )
            stop();
        })
        .catch(stop);
    }
    click.current = async (choice) => {
      if (phase === "active" && interactive && steps[index]?.decision) {
        if (choice >= 0 && !running && decision === -1) await execute(choice);
        return;
      }
      if (!controller || toggling || signal.aborted) return;
      if (phase === "ready") {
        chooseMode(choice === -2);
        session = crypto.randomUUID();
        show("starting");
        send("join");
        timer = window.setTimeout(stop, 30000);
        return;
      }
      if (phase === "active") {
        show("pausing");
        return;
      }
      if (phase !== "paused") return;
      toggling = true;
      try {
        await command(client, plan, signal, "Resume automation");
        if (signal.aborted) return;
        show("active");
        send("active");
        deadline();
        void execute();
      } catch {
        stop();
      } finally {
        toggling = false;
      }
    };
    return () => {
      clearTimeout(timer);
      lifetime.abort();
      channel.close();
    };
  }, [client, actor, plan, detail, controller]);
  const { phase, index, interactive } = state;
  const ui = plan.interactive;
  const steps = interactive ? interactiveSteps(plan) : plan.steps;
  const current = steps[index];
  const decision =
    interactive && phase === "active" ? current?.decision : undefined;
  const mine = decision && actor === current.actor && !state.busy;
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
  const status = complete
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
  const description =
    state.hold ||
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
      tone: held || stopped || decision ? "warning" : "success",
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
  if (controller) {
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
        const text = complete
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
            label: complete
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
    <section className="live-session" aria-label="Synthetic participants" aria-live="polite">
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
