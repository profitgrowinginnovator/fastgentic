# Prepare webchat cases from authenticated templates

The review desk and property sale need credentials, short-lived signing assignments and loopback addresses that cannot be shared between installations. A prepared package carries signed public inputs. It must work from the installed CLI without a source checkout, Node.js or a developer registry.

## Decision

The existing native session factory creates credentials, signing keys and release envelopes in private staging. A recipe can now insert bounded rows into an ordinary SQLite table in a fresh authenticated database. It accepts data and a session expiry marker. It rejects supplied SQL, arbitrary substitutions and unknown columns. Each batch is transactional. Failure discards staging. Resume keeps the original database and expiry.

The protocol receiver uses a fresh PKCS#8 Ed25519 signing key in its own private mount. The public recipe contains no seed. Keep the transport identity out of browser invitations. The gateway verifies the mapping between principals and invitations before opening participant tabs. A new run creates independent state.

For local model assistance the supervisor starts one packaged adapter per declared binding. It checks the loopback addresses, model and private paths before starting the fixed executable. Tokens and continuation directories belong to one session. Only the signed application can authorise a task or apply a decision. The adapter supplies a finding and cannot confirm it on behalf of a person. An uncertain inference is never retried automatically.

## Consequences and checks

The compiler uses optimized, digest-checked WASI P3 guests from locked source for these packages. Its sandbox limits and the gateway stay unchanged. Browser qualification exercises two desk participants, both five-person journeys and the earlier website separately. The older website retains its deep checks. A failed package leaves the previous installation available. Roll back by selecting the previous signed snapshot for new sessions. Keep existing cases on their original installation.
