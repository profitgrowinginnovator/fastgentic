// Reuse the generic declarative runner for the initial flagship scene.
import { open } from "node:fs/promises";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import {
  FastgenticClient,
  ScenarioSession,
} from "../../sdk/packages/client/dist/index.js";
export async function bootstrapFlagship(root, endpoint) {
  const manifest = JSON.parse(
    readFileSync(new URL("./flagship.json", import.meta.url)),
  );
  const credential = readFileSync(
    join(root, "sale/credentials/estate_agent"),
    "utf8",
  ).trim();
  const client = new FastgenticClient({
    endpoint,
    allowLocalHttp: true,
    getAccessToken: async () => {
      const response = await fetch(endpoint + "/local-access-token", {
        method: "POST",
        headers: {
          authorization: "Bearer " + credential,
          "content-type": "application/json",
        },
        body: "{}",
        signal: AbortSignal.timeout(30000),
      });
      if (!response.ok)
        throw Error("Synthetic participant authentication failed");
      return (await response.json()).access_token;
    },
  });
  const journal = await open(
    join(root, "flagship-scenario-audit.jsonl"),
    "wx",
    0o600,
  );
  try {
    const session = new ScenarioSession(
      manifest,
      new Map([["estate_agent", client]]),
      async (event) => {
        await journal.write(JSON.stringify(event) + "\n");
        await journal.sync();
      },
    );
    session.resume();
    await session.autoplay();
    console.log(
      "Declarative synthetic accepted-offer scene",
      JSON.stringify(session.replay()),
    );
  } finally {
    await journal.close();
  }
}
