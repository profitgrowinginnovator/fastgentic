import { useEffect, useRef, useState } from "react";
import type { FastgenticClient } from "@fastgentic/client";
import { FastgenticSignedPresentation } from "@fastgentic/react";
import {
  command,
  runStep,
  type Directory,
  type Simulation,
} from "./synthetic-step";

// Only public, fictional fixture sessions. Broadcasts carry progress hints,
// never invitations, action references, model output or request payloads.
type Phase =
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
  const [state, set] = useState<{ phase: Phase; index: number }>({
    phase: "ready",
    index: 0,
  });
  const click = useRef(() => {});
  useEffect(() => {
    const channel = new BroadcastChannel("synthetic-session:" + plan.caseId);
    const lifetime = new AbortController();
    const signal = lifetime.signal;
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
        session,
        index,
        actor,
        participant,
        roster: type === "active" ? Object.fromEntries(present) : undefined,
      });
    const show = (next: Phase) => {
      phase = next;
      set({ phase, index });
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
      timer = window.setTimeout(stop, 300000);
    };
    const execute = async () => {
      if (
        signal.aborted ||
        running ||
        phase !== "active" ||
        plan.steps[index]?.actor !== actor
      )
        return;
      running = true;
      try {
        await runStep(client, actor, plan, index, detail, signal);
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
      if (phase === "pausing" && index + 1 < plan.steps.length) {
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
      index++;
      if (index === plan.steps.length) {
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
        session = m.session;
        show("starting");
        deadline();
        send("present");
        return;
      }
      if (!session || session !== m.session) return;
      if (m.type === "stop") return stop();
      if (m.index !== index) return;
      if (m.type === "present" && controller) {
        if (present.has(m.actor)) return stop();
        present.set(m.actor, m.participant);
        void activate();
      }

      if (
        m.actor === plan.controller &&
        m.type === "active" &&
        (phase === "starting" || phase === "paused")
      ) {
        if (m.roster?.[actor] !== participant) return stop();
        for (const id of members) present.set(id, m.roster[id]);
        show("active");
        deadline();
        void execute();
      }
      if (
        m.actor === plan.controller &&
        m.type === "paused" &&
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
        m.actor === plan.steps[index]?.actor &&
        m.actor !== actor &&
        (phase === "active" || phase === "pausing")
      )
        void commitStep();
      if (
        !controller &&
        m.type === "advance" &&
        m.actor === plan.controller &&
        present.get(m.actor) === m.participant &&
        (phase === "active" || phase === "paused")
      )
        advance();
    };
    if (controller) {
      // Reopening a used session must never offer a second synthetic sale.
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
    click.current = async () => {
      if (!controller || toggling || signal.aborted) return;
      if (phase === "ready") {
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
  const { phase, index } = state;
  const complete = phase === "complete",
    stopped = phase === "stopped";
  const action =
    phase === "ready"
      ? "Start simulation"
      : phase === "active"
        ? "Pause automation"
        : phase === "paused"
          ? "Resume automation"
          : "";
  const enabled = controller && !!action;
  const history = plan.steps.slice(0, index).reverse();
  const el = (type: string, props: object, children?: string[]) => ({
    type,
    props,
    ...(children ? { children } : {}),
  });
  const firms = Object.entries(plan.firms);
  const elements: Record<string, unknown> = {
    root: el("Stack", { gap: "spacious" }, [
      "main",
      "firms",
      ...(index ? ["feed"] : []),
    ]),
    main: el("Card", { title: plan.subject }, [
      "status",
      "detail",
      ...(enabled ? ["button"] : []),
    ]),
    status: el("StatusBadge", {
      label: complete
        ? "Simulation complete"
        : stopped
          ? "Simulation stopped"
          : phase === "ready"
            ? "Ready for simulation"
            : phase === "starting"
              ? "Connecting participants"
              : phase === "pausing"
                ? "Pausing after this step"
                : phase === "paused"
                  ? "Paused"
                  : "Working · " + index + " of " + plan.steps.length,
      tone: stopped ? "warning" : "success",
    }),
    detail: el("Answer", {
      text: stopped
        ? "Check all participant tabs and the evidence before continuing manually. No automatic retry."
        : plan.notice,
    }),
    firms: el(
      "Grid",
      { columns: 2 },
      firms.map((_, i) => "firm" + i),
    ),
  };
  for (const [i, [id, title]] of firms.entries()) {
    elements["firm" + i] = el("Card", { title }, ["event" + i]);
    elements["event" + i] = el("Answer", {
      text:
        history.find((s) => s.actor === id)?.title ??
        (phase === "active" ? "Checking evidence" : "Standing by"),
    });
  }
  if (index)
    elements.feed = el("RecordDetail", {
      title: "Shared activity",
      rows: history.slice(0, 4).map((s, i) => ({
        label: i ? "Earlier " + i : "Latest",
        value: s.title,
      })),
    });
  if (enabled)
    elements.button = {
      ...el("ActionButton", { actionId: "control" }),
      on: { press: { action: "control" } },
    };
  return (
    <section aria-label="Synthetic participants" aria-live="polite">
      <FastgenticSignedPresentation
        key={phase}
        theme={dark ? "dark" : "light"}
        spec={{
          catalogue: "fastgentic.presentation@1",
          root: "root",
          elements,
        }}
        actions={
          enabled
            ? [{ id: "control", label: action, reference: "0".repeat(64) }]
            : []
        }
        onAction={async () => click.current()}
      />
    </section>
  );
}
