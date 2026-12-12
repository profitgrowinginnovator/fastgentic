import {
  generateKeyPairSync,
  createPrivateKey,
  createPublicKey,
} from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { isDeepStrictEqual } from "node:util";
import { read } from "../../travel/runtime.mjs";

export function pairSigner(path, receiver, properties) {
  let key;
  try {
    key = createPrivateKey({
      key: readFileSync(path),
      format: "der",
      type: "pkcs8",
    });
  } catch (e) {
    if (e.code !== "ENOENT") throw e;
    key = generateKeyPairSync("ed25519").privateKey;
    writeFileSync(path, key.export({ format: "der", type: "pkcs8" }), {
      flag: "wx",
      mode: 0o600,
    });
  }
  const authority = {
    ...properties,
    key: createPublicKey(key).export({ format: "pem", type: "spki" }),
  };
  try {
    writeFileSync(receiver, JSON.stringify(authority), {
      flag: "wx",
      mode: 0o600,
    });
  } catch (e) {
    if (e.code !== "EEXIST") throw e;
    if (!isDeepStrictEqual(read(receiver), authority))
      throw Error("Firm trust already differs or has been revoked");
  }
  return key;
}
