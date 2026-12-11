// Own disposable local process groups and release their ports on exit or interruption.
import { spawn } from "node:child_process";
import { once } from "node:events";
export function services() {
  const children = new Map();
  const isolated = process.platform !== "win32" && process.env.FASTGENTIC_DEMO_OWNED_PROCESS_GROUP !== "1";
  let closing;
  function signalOwned(child, signal) {
    if (
      !children.has(child) ||
      !["SIGINT", "SIGTERM", "SIGKILL"].includes(signal)
    )
      throw Error("Not an owned disposable process");
    try {
      if (!isolated) child.kill(signal);
      else process.kill(-child.pid, signal);
    } catch (error) {
      if (error.code !== "ESRCH") throw error;
    }
  }
  async function close() {
    closing ??= (async () => {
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
            signalOwned(child, signal);
            const timer = setTimeout(() => {
              if (children.has(child)) signalOwned(child, "SIGKILL");
            }, 4000);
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
    })();
    return closing;
  }
  const signals = new Map(
    ["SIGINT", "SIGTERM"].map((signal, index) => [
      signal,
      () => {
        if (process.listenerCount(signal) > 0) return;
        void close().finally(() => process.exit(index === 0 ? 130 : 143));
      },
    ]),
  );
  for (const [signal, handler] of signals) process.once(signal, handler);
  return {
    async launch(command, args, options, shutdownSignal = "SIGTERM") {
      if (closing) throw Error("Disposable services are closing");
      const child = spawn(command, args, {
        ...options,
        detached: isolated,
      });
      children.set(child, shutdownSignal);
      child.once("close", () => children.delete(child));
      await once(child, "spawn");
      return child;
    },
    signalOwned,
    close,
  };
}
