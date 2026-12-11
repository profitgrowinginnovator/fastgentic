// Crash only the test's own listener after it is waiting for a new request, with a delegated child pending.
import { spawn } from "node:child_process";
import { once } from "node:events";
import { createConnection } from "node:net";
import { join } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { release } from "../travel/runtime.mjs";
import { sellerTaskAddress } from "./seller-task.mjs";
export async function interruptSellerListener(firm, input) {
  const endpoint = new URL("http://" + sellerTaskAddress);
  const connect = async () => {
    const socket = createConnection({
      host: endpoint.hostname,
      port: Number(endpoint.port),
    });
    try {
      await once(socket, "connect", { signal: AbortSignal.timeout(1500) });
      return socket;
    } catch (e) {
      socket.destroy();
      throw e;
    }
  };
  const existing = await connect().catch((e) => {
    if (e.code !== "ECONNREFUSED") throw e;
  });
  if (existing) {
    existing.destroy();
    throw Error("Seller qualification address already occupied");
  }
  const worker = spawn(
    join(release(), "fastgentic-host"),
    [
      "run",
      join(firm, "enquiry_status_peer.deployment.json"),
      "enquiry_status_peer",
      "enquiry_status_peer",
      "adapter.a2a@1",
      input,
    ],
    { stdio: "ignore" },
  );
  const done = once(worker, "exit");
  let socket;
  try {
    const deadline = Date.now() + 45000;
    while (
      !socket &&
      Date.now() < deadline &&
      worker.exitCode === null &&
      worker.signalCode === null
    ) {
      try {
        socket = await connect();
      } catch (e) {
        if (e.code !== "ECONNREFUSED") throw e;
        await delay(80);
      }
    }
    if (!socket) throw Error("Signed seller listener failed to start");
    worker.kill("SIGKILL");
    const [, signal] = await done;
    if (signal !== "SIGKILL")
      throw Error("Expected abrupt seller process termination");
  } finally {
    socket?.destroy();
    if (worker.exitCode === null && worker.signalCode === null)
      worker.kill("SIGKILL");
    await done;
  }
}
