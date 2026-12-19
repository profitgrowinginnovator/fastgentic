import React, { useState } from "react";
import { FastgenticSignedPresentation } from "@fastgentic/react";

const title = "Sample review agreement";
const documentText = "The reviewer confirms that the sample records were checked.";
const bytes = new TextEncoder();
const algorithm = { name: "ECDSA", namedCurve: "P-256" };
const signatureAlgorithm = { name: "ECDSA", hash: "SHA-256" };
const intent = "fastgentic-fixture-review-v1";
const reference = "f".repeat(64);
const message = (digest: string) => bytes.encode(JSON.stringify([intent, digest]));
async function documentDigest() {
  const value = await crypto.subtle.digest("SHA-256", bytes.encode(documentText));
  return Array.from(new Uint8Array(value), byte => byte.toString(16).padStart(2, "0")).join("");
}

const spec = {
  root: "request",
  elements: {
    request: { type: "Card", props: { title }, children: ["document", "sign"] },
    document: { type: "Answer", props: { text: documentText } },
    sign: {
      type: "ActionButton",
      props: { actionId: "sign", confirmation: "I intend to sign this sample document" },
      on: { press: { action: "sign" } },
    },
  },
};

export function SigningSandbox({ theme }: { theme: "light" | "dark" }) {
  const [receipt, setReceipt] = useState<string | null>(null);
  const [verification, setVerification] = useState("");
  const [verifying, setVerifying] = useState(false);

  async function sign(action: string) {
    if (action !== reference) throw new Error("Unknown fixture action");
    const digest = await documentDigest();
    const keys = await crypto.subtle.generateKey(algorithm, false, ["sign", "verify"]);
    const signature = await crypto.subtle.sign(signatureAlgorithm, keys.privateKey, message(digest));
    setReceipt(JSON.stringify({
      intent,
      digest,
      publicKey: await crypto.subtle.exportKey("jwk", keys.publicKey),
      signature: btoa(String.fromCharCode(...new Uint8Array(signature))),
    }, null, 2));
    setVerification("");
  }

  async function verify() {
    setVerifying(true);
    setVerification("");
    try {
      const value = JSON.parse(receipt ?? "");
      const digest = await documentDigest();
      if (value.intent !== intent || value.digest !== digest ||
          typeof value.signature !== "string" || value.signature.length !== 88 ||
          value.publicKey?.kty !== "EC" || value.publicKey?.crv !== "P-256" ||
          Object.hasOwn(value.publicKey, "d")) {
        throw new Error("Receipt does not match this document");
      }
      const key = await crypto.subtle.importKey("jwk", value.publicKey, algorithm, false, ["verify"]);
      const signature = Uint8Array.from(atob(value.signature), byte => byte.charCodeAt(0));
      if (!(await crypto.subtle.verify(signatureAlgorithm, key, signature, message(digest)))) {
        throw new Error("Invalid signature");
      }
      setVerification("Signature verified for the sample document and the receipt’s public key.");
    } catch {
      setVerification("Receipt verification failed.");
    } finally {
      setVerifying(false);
    }
  }

  return (
    <section className="gallery-signing" aria-labelledby="signing-sandbox">
      <h2 id="signing-sandbox">Document signing sandbox</h2>
      <p>This sample uses a temporary browser key and verifies the receipt against its public key.</p>
      <FastgenticSignedPresentation spec={spec} theme={theme}
        actions={[{ id: "sign", label: "Sign sample document", reference }]} onAction={sign} />
      {receipt !== null && <>
        <label>Signature receipt
          <textarea value={receipt} maxLength={4096} spellCheck={false}
            disabled={verifying}
            onChange={event => { setReceipt(event.target.value); setVerification(""); }} />
        </label>
        <button type="button" disabled={verifying} onClick={() => void verify()}>Verify receipt</button>
      </>}
      {verification && <p role="status">{verification}</p>}
    </section>
  );
}
