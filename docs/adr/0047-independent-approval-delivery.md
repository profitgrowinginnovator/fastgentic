# 0047. Separate document approval from delegated delivery

Status proposed for trust review

## Decision needed

The SDK gateway currently authenticates a reviewer and records human
decisions. The shared portfolio checks assignment, revision and evidence
hashes. None of these operations proves that a second organisation signed
a legal instruction or acknowledged receipt.

Reuse the structured signed A2A receiver in
`components/infrastructure/local/src/protocols.rs` and its
`peer_proof.rs` detached verifier. Preserve the existing ordered bytes
for exchange authority and prior signed DOCX artifacts. Keep the five
core abstractions and the existing WIT world.

## Authority and delivery

1. The document custodian stores immutable original and reviewed bytes
   in the assigned format (tracked DOCX or PMD). A signer must see the original digest, reviewed digest, revision,
   purpose and recipient. The application derives all of these from the
   current authorised task and artifact records. A peer must be a distinct
   principal with an independently enrolled key. A PMD preview, a model
   answer and an authenticated click cannot substitute for that signature.
2. Keep each firm's signing key in its independent provider. The signing
   operation accepts a bounded purpose and an authorised task reference.
   Reject a request for arbitrary bytes or an exported key. Persist the
   exact signed statement once under its immutable operation ID. On an
   uncertain result reconcile with the issuer before trying another action.
3. Deliver only the authorised envelope through the durable outbox. A
   receiver verifies the enrolled signer, expiry, intended recipient,
   case, proposal, revision and payload. Check current grants at admission
   and before the consuming write. Preserve the sender's detached signature
   and return an independently signed acknowledgement of those same bytes.
4. The recipient records the immutable message ID, payload digest and
   business effect atomically. Repeated identical delivery returns the
   stored acknowledgement. A conflicting payload under the same ID fails.
   An acknowledgement from the sender's own key fails. A changed date,
   ledger, evidence file or accepted offer invalidates prior authority.
5. Only verified receipts may produce the two shared legal facts. Keep
   private evidence in the originating store. Never publish a raw SQL,
   draft, signing or readiness route to workspace clients.

## Acceptance and migration

Rehearse a countersigned tracked revision, conflicting revisions, a
revoked signer, rejected old testimony and process exits on either side
of receiver commit. Prove reuse with an independent invoice approval.
Fresh installation must generate separate local test identities and
verify provider releases before granting access. A gateway restart must
retain pending work without duplication.

The RD-14 owner retains the old DOCX worker, portal and delivery scripts
until the shared application passes the above matrix. Existing consumers
depend on the exact dossier and receipt checks in
`examples/house-buying/coordinator/legal-authority.mjs` and
`readiness-authority.mjs`. The old transport reads business and execution
databases directly. Do not adopt that mechanism in the new gateway.

## Local implementation boundary

The proposed local test provider accepts a pre-authorised artifact
subject and a prior proof. In this local profile, two tenant-scoped
workspace actors each have an independently mounted test key and a
read-only set of approved subjects and files. The JSON flow reads the
current assignment, waits for the named actor, rechecks eligibility and
persists the provider result only if the task is still due. The
signature covers the exact format, both file hashes, actor pair, key
pair, purpose, resource, revision, task, recipient and expiry. A PMD
revision is a separate subject even if its visible text matches a DOCX
revision. The second signature binds the serialized original proof.

This demonstrates local proof creation and verification. It does not
establish a production trust relationship between organisations. A
trusted operator currently provisions test keys and mounts. The
signers share a coordinator and use distinct actor identities. No
direct signer or SQL endpoint is public. The proof is not a legal
clearance, proof of receipt at the remote organisation, embedded
Office signature or authority to release funds.

## Proposed receiver boundary

A separate local receiver has its own release, execution journal, inbox
and Ed25519 identity. The test operator enrols the two public approvers
there and the public receiver key at the sender. The native A2A adapter
transports the signed request. The receiver validates the transport
identity, target, message ID and the ordered proofs, then durably stores
one pair and its signed acknowledgement under the recipient and task.
A duplicate must match the stored record. The sender independently verifies
the acknowledgement and both proofs before recording delivery against
the current pending pair. A revoked or stale assignment prevents completion.
The proposed live profile installs the sender beside the signing application.
Its delegate identity acts for the enrolled peer, with a separate credential,
the two delivery routes and their private dependencies. The human peer
has no delivery grant. The receiver generates its own key and shares its
public key before the sender session starts. The operator still supplies
the assignment list. This leaves independent production trust, automatic
dispatch and unknown-outcome reconciliation open for review.

## Automatic dispatch in the isolated local profile

An operator can opt a particular assignment into automatic dispatch
before signing. The JSON workflow checks that a new peer receipt was
committed, then calls the signed pending-pair query. The peer needs the
internal pair-read and record scopes. The public pair route additionally
requires the delegate's accept-delivery grant. Neither signing principal
can use the public delivery APIs. The separate send_pair provider is
private, pinned to one loopback receiver through the existing provider
transport contract. The signed workflow has no arbitrary network grant.

The session factory supplies a distinct Ed25519 transport key and a
random bearer. The receiver receives only the transport public key and
token hash. The original and countersigning proofs, receiver, transport
identity and endpoint are checked independently. The release carries
only permissions and hashes. Mutable records, keys and endpoints remain
deployment data. The receiver stores the two proofs and acknowledgement
under one stable task ID. No document bytes go on the wire.

The sender verifies both proofs before attempting transmission and the
receipt before recording delivery against an unchanged current pair.
A network failure or rejected receipt leaves the pair pending. Never
treat that as permission to retry an unknown effect. The local observer
starts a receiver for each browser test because the test adapter handles
one request per invocation. Production service ownership, independent
organisational enrolment and remote transport trust remain open.
