import { existsSync } from "node:fs";
import { join } from "node:path";
import { openSession } from "../runtime.mjs";
import { reconcile } from "../mcp/reconcile.mjs";
if (!process.argv[2] || !existsSync(join(process.argv[2], "session.json")))
  throw new Error("Pass the existing stopped centre session directory");
const site = await openSession(process.argv[2], "centre");
try {
  await site.services();
  console.log(await reconcile(site));
} finally {
  await site.close();
}
