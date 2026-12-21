// Offline verification only. The independent custodian retains the exact bytes,
// trusted public key and expected checkpoint outside the execution store.
export async function verifyAuditCheckpoint(
  bytes: Uint8Array<ArrayBuffer>,
  signature: Uint8Array<ArrayBuffer>,
  publicKey: Uint8Array<ArrayBuffer>,
  expected: { execution: string; head: string },
): Promise<boolean> {
  if (
    bytes.length > 1048576 ||
    signature.length !== 64 ||
    publicKey.length !== 32 ||
    ![expected.execution, expected.head].every((id) =>
      /^[a-f0-9]{64}$/.test(id),
    )
  )
    return false;
  try {
    const copy = bytes.slice();
    const key = await crypto.subtle.importKey(
      "raw",
      publicKey,
      "Ed25519",
      false,
      ["verify"],
    );
    const prefix = new TextEncoder().encode("fastgentic.audit.v1\0");
    const input = new Uint8Array(prefix.length + copy.length);
    input.set(prefix);
    input.set(copy, prefix.length);
    if (!(await crypto.subtle.verify("Ed25519", key, signature, input)))
      return false;
    const data = JSON.parse(
      new TextDecoder("utf-8", { fatal: true }).decode(copy),
    );
    if (
      data.schema !== 1 ||
      data.head !== expected.head ||
      !Array.isArray(data.events) ||
      data.events.length < 1 ||
      data.events.length > 256
    )
      return false;
    let previous: string | null = null;
    for (const [i, row] of data.events.entries()) {
      if (
        row.entry.execution !== expected.execution ||
        row.entry.seq !== i + 1 ||
        row.entry.previous !== previous ||
        typeof row.checksum !== "string" ||
        !/^[a-f0-9]{64}$/.test(row.checksum)
      )
        return false;
      previous = row.checksum;
    }
    return previous === expected.head;
  } catch {
    return false;
  }
}
