import { FastgenticError, type FastgenticClient } from "@fastgentic/client";

export async function workspaceRead(
  client: FastgenticClient,
  input: Parameters<FastgenticClient["invoke"]>[0],
  signal: AbortSignal,
) {
  for (const delay of [200, 450, 1000]) {
    try {
      return await client.invoke(input, signal);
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
  return client.invoke(input, signal);
}
