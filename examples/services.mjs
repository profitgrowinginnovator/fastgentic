// Own local demo processes and release their ports on normal exit or interruption.
import { spawn } from "node:child_process";
import { once } from "node:events";

export function services() {
  const children = new Set();
  const interrupt = () => {
    for (const child of children) child.kill();
  };
  const signals = new Map(
    ["SIGINT", "SIGTERM"].map((signal, index) => [
      signal,
      () => {
        if (process.listenerCount(signal) > 0) return;
        interrupt();
        process.exit(index === 0 ? 130 : 143);
      },
    ]),
  );
  for (const [signal, handler] of signals) process.once(signal, handler);
  return {
    async launch(command, args, options) {
      const child = spawn(command, args, options);
      children.add(child);
      child.once("close", () => children.delete(child));
      await once(child, "spawn");
      return child;
    },
    async close() {
      try {
        await Promise.all(
          Array.from(children, async (child) => {
            if (
              !child.pid ||
              child.exitCode !== null ||
              child.signalCode !== null
            )
              return;
            const exit = once(child, "exit");
            child.kill();
            const timer = setTimeout(() => child.kill("SIGKILL"), 4000);
            try {
              await exit;
            } finally {
              clearTimeout(timer);
            }
          }),
        );
      } finally {
        for (const [signal, handler] of signals) process.off(signal, handler);
      }
    },
  };
}
