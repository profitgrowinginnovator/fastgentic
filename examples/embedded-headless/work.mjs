// Read the same signed work screen as webchat. The embedding application
// supplies a short-lived token and decides which queues to request.
import { FastgenticClient } from "@fastgentic/client";

export async function readWork({
  endpoint,
  getAccessToken,
  queues,
  history = false,
  signal,
}) {
  const client = new FastgenticClient({
    endpoint,
    getAccessToken,
    allowLocalHttp: true,
  });
  const { actions, page } = await client.workScreen(
    queues,
    { history, task: null, page: 0 },
    undefined,
    signal,
  );
  // Do not print or retain bearer credentials, task content or action references.
  return {
    page: page.page,
    history: page.history,
    labels: actions.map((action) => action.label),
  };
}
