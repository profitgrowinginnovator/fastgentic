import type { Execution } from "@fastgentic/client";

export type Progress = { revision: number; title: string; detail?: string; complete: boolean };

export function recordProgress(
  current: Record<string, Progress>, key: string, revision: number,
  next?: Omit<Progress, "revision">,
) {
  const previous = current[key];
  if (!previous && !next) return current;
  if (previous && previous.revision >= revision) return current;
  // Retain the cursor even when a new wait has no displayable stage. A
  // late response cannot restore the previous assignee's message.
  return { ...current, [key]: {
    revision, ...(next ?? { title: "Check record status", complete: false }),
  } };
}

// No controls may also mean an uncertain effect, timer or retry.
export function assignmentWait(
  offer: { waitingSubscription?: string; waitingLabel?: string },
  state: Pick<Execution, "status" | "subscription" | "failure">,
) {
  return state.status === "waiting" && state.failure === null &&
    offer.waitingSubscription && state.subscription === offer.waitingSubscription
    ? offer.waitingLabel : undefined;
}
