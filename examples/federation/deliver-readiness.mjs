import { preparedPort } from "../demo-endpoint.mjs";
// The sender needs the public destination and a signed notice, never the recipient's database.
import { connectPeer } from "./peer-client.mjs";
import { read } from "../travel/runtime.mjs";
import {
  recipient,
  readinessSchema,
} from "../house-buying/coordinator/readiness-message.mjs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
export async function deliverReadiness(proof, connection) {
  const statement = JSON.parse(proof.document),
    peer = read(connection);
  const expectedPort = new Map([
    [recipient("buyer"), preparedPort(49556)],
    [recipient("seller"), preparedPort(49555)],
  ]).get(statement.recipient);
  if (
    !expectedPort ||
    peer.origin !== "http://127.0.0.1:" + expectedPort ||
    peer.recipient !== statement.recipient ||
    statement.schema !== readinessSchema ||
    statement.expires_ms <= Date.now()
  )
    throw Error("Wrong recipient or expired readiness statement");
  const send = await connectPeer(connection);
  const receipt = await send(
    statement.message_id,
    statement.schema,
    statement.resource,
    proof,
    statement.expires_ms,
  );
  if (receipt.ok !== 1 || Object.keys(receipt).length !== 1)
    throw Error("Counterparty declined readiness");
}
standaloneCommand: if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  const [instruction, connection] = process.argv.slice(2);
  await deliverReadiness(read(instruction).peer_readiness, connection);
  console.log("Counterparty received the scoped readiness notice.");
}
