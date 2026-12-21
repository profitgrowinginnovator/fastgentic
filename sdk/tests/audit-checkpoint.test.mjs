import { test } from "node:test";
import assert from "node:assert/strict";
import { generateKeyPairSync, sign } from "node:crypto";
import { verifyAuditCheckpoint } from "../packages/client/dist/index.js";
test("offline audit checkpoint binds bytes, key, execution, chain and retained head", async () => {
  const { privateKey, publicKey } = generateKeyPairSync("ed25519");
  const key = Buffer.from(publicKey.export({ format: "jwk" }).x, "base64url");
  const execution = "1".repeat(64),
    head = "2".repeat(64);
  const expected = { execution, head };
  const encode = (previous = null) =>
    Buffer.from(
      JSON.stringify({
        schema: 1,
        head,
        events: [{ entry: { execution, seq: 1, previous }, checksum: head }],
      }),
    );
  const signed = (b) =>
    sign(
      null,
      Buffer.concat([Buffer.from("fastgentic.audit.v1\0"), b]),
      privateKey,
    );
  const bytes = encode(),
    sig = signed(bytes);
  assert(await verifyAuditCheckpoint(bytes, sig, key, expected));
  assert(
    !(await verifyAuditCheckpoint(bytes, sig, key, {
      execution,
      head: execution,
    })),
  );
  assert(
    !(await verifyAuditCheckpoint(bytes, sig, key, { execution: head, head })),
  );
  assert(
    !(await verifyAuditCheckpoint(bytes, sig, Buffer.alloc(32), expected)),
  );
  assert(
    !(await verifyAuditCheckpoint(
      encode(head),
      signed(encode(head)),
      key,
      expected,
    )),
  );
  assert(!(await verifyAuditCheckpoint(bytes.subarray(1), sig, key, expected)));
  bytes[25] ^= 1;
  assert(!(await verifyAuditCheckpoint(bytes, sig, key, expected)));
});
