import type { Execution } from "@fastgentic/client";

// No controls may also mean an uncertain effect, timer or retry.
export function assignmentWait(
  offer: { waitingSubscription?: string; waitingLabel?: string },
  state: Pick<Execution, "status" | "subscription" | "failure">,
) {
  return state.status === "waiting" && state.failure === null &&
    offer.waitingSubscription && state.subscription === offer.waitingSubscription
    ? offer.waitingLabel : undefined;
}
