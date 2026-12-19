# Detached revision attestation

Local test provider for two named signers. The application compares a
server-issued subject against a current assignment before and after the
human decision. A nested call to local.attest@1 then checks the scoped
identity, subject, period and file hashes. The provider returns detached
Ed25519 proof bytes encoded as JSON plus a SHA-256 digest of those bytes.
The second proof covers the exact first proof, including its signature.
Verification reuses the structured A2A peer proof verifier. Repeating the
same accepted signing input with unchanged files and keys produces the
same proof. Expired assignments fail closed.

Each deployment route must bind the attest capability to one private
read-only /identity volume containing assignments.json and seed, and
a read-only /subjects mount containing the original and reviewed bytes named by their lowercase SHA-256 hashes. Use a
fresh Ed25519 key for each independent local test signer. The native
session factory supplies PKCS#8 DER. Earlier private test volumes may
still contain a raw 32-byte seed.
The private directory belongs only to that provider instance. Never
copy it into an application, log, execution record or distribution.
Use dedicated identities and separate trust domains outside local tests.
This component does not provision production signing credentials.

The file holds a list of 1–32 assignments. A task must match exactly once. Each assignment contains tenant, author, peer, author_key, peer_key,
recipient, expires_ms and a subject object. Public keys are lower-case
hex. The subject contains task, resource, revision, purpose, format, original
and reviewed, with hex SHA-256 file hashes. The time window is at most
one hour. The input has only subject (serialized JSON) and prior (empty
for the first signer, otherwise the exact stored first proof). Do not
expose this endpoint or an unrestricted signing capability. Only grant
attest:revision, fs:identity and fs:subjects through the scoped release.
The provider checks file bytes up to 4 MiB each. It does not parse DOCX or PMD,
infer consent from a document, transfer money or grant legal authority.

Independent signatures are verified using the exact UTF-8 document
field, never by parsing and reserializing its contents. For the peer,
also check prior_sha256 against the stored first proof. Verify the
purpose, revision, association, expiry and delegated recipient at use
time. These signatures describe a reviewed artifact, not a settlement
instruction. Signed A2A delivery and receiver acknowledgement are
separate operations.

## Receipt transport

The receive capability uses a private /identity directory and an exclusive
writable /inbox. Its signing key must differ from both document signers.
Enrol the exact task, actors, recipient and file digests independently.
It verifies both proofs, including the digest of the first signature in
the second, before committing the pair and its signed acknowledgement as
a single immutable file. A duplicate must match every byte. An expired
or revoked assignment must be reconciled by the operator.

The sender's check_receipt capability receives only a read-only
/enrolment mount containing assignments.json and receiver-key (64
lowercase hex characters). It uses no signing key. It verifies the chain,
recipient, expiry and receipt signature, then returns the receipt hash.
Never let a message select its own verification key. Isolate the
sender, receiver and transport keys and do not expose these infrastructure
capabilities directly to a browser. Acknowledgement proves delivery only.

## Scoped local outbound transport

The send_pair capability accepts only a task, resource and the two
detached proofs. Its private read-only /dispatch mount supplies a
pre-enrolled receiver key, assignments, PKCS#8 transport seed, token and
loopback endpoint. The sender validates both proofs before transmission.
A deployment must pin the endpoint to this infrastructure provider and
release using provider_transport, fs:dispatch and send:revision. Only
the provider manifest includes the exact TCP connect scope. The caller
cannot select an address or pass credentials. Use this plaintext
transport on an isolated local test machine only.

The provider makes one bounded A2A SendMessage attempt. Only the matching
receiver signature over both proof digests confirms delivery. A transport
error, invalid reply or missing acknowledgement leaves the pair pending.
An interrupted external effect requires reconciliation. Never infer that
a pending pair is safe to resend. Enrolment of organisations and secure
remote transport require separate review.
