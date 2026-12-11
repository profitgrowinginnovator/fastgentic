import { auditedFetch, protocolRecorder } from "../protocol-audit.mjs";
import { SendMessageRequest, Message } from "@a2a-js/sdk";
import {
  ClientFactory,
  DefaultAgentCardResolver,
  JsonRpcTransportFactory,
} from "@a2a-js/sdk/client";
import { readFileSync } from "node:fs";
import { setTimeout as delay } from "node:timers/promises";
export async function connectPeer(connection) {
  const { origin, token, recipient } = JSON.parse(readFileSync(connection));
  const address = new URL(origin);
  if (
    address.origin !== origin ||
    address.hostname !== "127.0.0.1" ||
    address.protocol !== "http:" ||
    !/^[a-f0-9]{64}$/.test(token) ||
    !recipient
  )
    throw Error("Invalid local peer configuration");

  const record = protocolRecorder();
  const transportFetch = record
    ? auditedFetch({ origin, protocol: "A2A", record })
    : fetch;
  async function fetchImpl(url, init) {
    if (new URL(url).origin !== origin) throw Error("Unapproved peer address");
    const headers = new Headers(init?.headers);
    headers.set("Authorization", "Bearer " + token);
    const signal = AbortSignal.timeout(45000);
    while (!signal.aborted) {
      try {
        return await transportFetch(url, {
          ...init,
          headers,
          redirect: "error",
          signal,
        });
      } catch (error) {
        // No connection means no request reached the destination. Never replay a dropped response.
        if ((error.cause?.code ?? error.code) !== "ECONNREFUSED") throw error;
        await delay(100, undefined, { signal });
      }
    }
    throw Error("Peer listener unavailable");
  }
  const factory = new ClientFactory({
    transports: [new JsonRpcTransportFactory({ fetchImpl })],
    cardResolver: new DefaultAgentCardResolver({ fetchImpl }),
  });
  const client = await factory.createFromUrl(origin);
  return async function send(messageId, schema, resource, payload, expires_ms) {
    const result = await client.sendMessage(
      SendMessageRequest.fromJSON({
        message: {
          role: "ROLE_USER",
          messageId,
          parts: [
            { data: { schema, recipient, resource, expires_ms, payload } },
          ],
        },
      }),
    );
    const part = Message.toJSON(result).parts;
    if (part?.length !== 1 || !part[0].data)
      throw Error("Expected one structured peer receipt");
    return part[0].data;
  };
}
