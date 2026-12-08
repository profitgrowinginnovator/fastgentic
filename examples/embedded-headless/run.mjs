import { readFile } from "node:fs/promises";
import { randomUUID } from "node:crypto";
import { FastgenticClient } from "@fastgentic/client";

const client = new FastgenticClient({
  endpoint: process.env.FASTGENTIC_ENDPOINT ?? "http://127.0.0.1:49414",
  allowLocalHttp: true,
  getAccessToken: async () => (await readFile(process.env.FASTGENTIC_TOKEN_FILE, "utf8")).trim(),
});
for await (const event of client.runAgent({ threadId:"network", runId:randomUUID(), text:process.argv[2] ?? "edge-a" })) {
  if (event.type === "RUN_ERROR") throw new Error("Assistant invocation failed");
  if (event.type === "TEXT_MESSAGE_CONTENT") console.log(event.delta);
}
