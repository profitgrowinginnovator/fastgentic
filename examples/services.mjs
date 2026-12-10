// Own local demo processes and release their ports on normal exit or interruption.
import { spawn } from "node:child_process";
import { once } from "node:events";

export function services() {
  const children = new Map();
  const interrupt = () => {
    for (const [child, signal] of children) child.kill(signal);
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
    async launch(command, args, options, shutdownSignal = "SIGTERM") {
      const child = spawn(command, args, options);
      children.set(child, shutdownSignal);
      child.once("close", () => children.delete(child));
      await once(child, "spawn");
      return child;
    },
    async close() {
      try {
        await Promise.all(
          Array.from(children, async ([child, signal]) => {
            if (
              !child.pid ||
              child.exitCode !== null ||
              child.signalCode !== null
            )
              return;
            const exit = once(child, "exit");
            child.kill(signal);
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
