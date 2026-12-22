import { FastgenticError, type FastgenticClient } from "@fastgentic/client";

export async function workspaceRead(
  client: FastgenticClient,
  input: Parameters<FastgenticClient["invoke"]>[0],
  signal: AbortSignal,
) {
  // Native ingress requires a key. Keep it stable across admission retries.
  const request = { ...input, idempotencyKey: input.idempotencyKey ?? crypto.randomUUID() };
  for (const delay of [200, 450, 1000]) {
    try {
      return await client.invoke(request, signal);
    } catch (error) {
      if (
        signal.aborted ||
        !(error instanceof FastgenticError) ||
        error.status !== 429
      )
        throw error;
    }
    await new Promise<void>((resolve) => setTimeout(resolve, delay));
  }
  return client.invoke(request, signal);
}
