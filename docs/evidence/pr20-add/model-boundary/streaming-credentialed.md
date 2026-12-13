# Credentialed Rig streaming qualification

Executed on Apple Silicon macOS, 2026-12-13, pinned native Rust 1.97.0,
with two jobs, no incremental compilation and reduced dev/test debug information.
Controlled local HTTP/SSE implements both providers' real protocol. Rig, signed
P3, PostgreSQL, OIDC, Vault, native deployment process and journal are genuine.
No paid inference or production credential is required.

The native `stream_with_credentials` API and authenticated signed route resolve
only the selected scoped secret, after identity/profile/endpoint admission, under
one absolute deadline. The database route refreshes configuration and obtains
fresh workload/key authority. Credential failure never downgrades to anonymous
inference. Anonymous profiles still consume no model secret/workload assertion.

A bounded zeroizing suffix filter checks literal and JSON-escaped credential
reflection before releasing text. It holds at most six times the credential byte
length plus 16 bytes and a UTF-8 character boundary; short responses may flush
only at completion. Reflection and truncated output retain already released safe
text and terminal failure while dropping the private pending suffix. Provider
reasoning/tool/opaque events remain unsupported on this text-only route.
The original anonymous-only native API retains its explicit credential refusal;
callers wanting credentials supply the new resolver callback.

Executed checks (final commands exited 0):

- SDK protocol/process regression suite: **31 passed**. Ten SDK unit tests include
  every split boundary of a literal/unicode-escaped credential and a surrogate-pair
  credential. Eight real streaming tests include both providers, two fresh keys,
  credential denial before inference, literal/escaped reflection across SSE
  frames, safe partial text, usage, output limits, UTF-8/byte bounds, cancellation,
  backpressure and failed-sink handling. No reconnect or inference retry occurs.
- Actual signed
  `actual_signed_credentialed_stream_database_rotation_and_revocation`:
  **1 passed, 199.30s**. Real signed worker/carrier, TLS PostgreSQL/OIDC, Vault JWT
  and signed envelope-key provider, both library and standalone schema-3 process.
  The fixture explicitly asserts two fresh workload deliveries for the first two
  inferences; HTTP peers verify rotated authorization. Completed replay conflicts
  without another HTTP request. Revoked identity is denied before SQL/assertion.
  Usage and journal/table/WAL/diagnostic plaintext scans pass.
- A preceding credentialed run passed in 201.47s but printed the old anonymous-mode
  summary label. The final fixture corrects that label and adds the explicit
  fresh-workload count above; its final raw log is retained separately.
- SDK all-target Clippy `-D warnings` and formatting pass. Registry dependency
  tuples, 130-entry guest source inventory, original 110 guest files, signed P3
  carrier, kernel/compiler/host and WIT remain unchanged. Root/SDK dependency
  audits passed in the immediately preceding embedding slice; this slice changes
  neither dependency lock nor native dependency selection.
- Embeddings/RAG predecessor `fa24a09570ce35c52abe1d4a40156814ad604805116f530d03f9a3021e262843`
  passed all six hosted SDK platforms, Quality/security, Embedded SDK and the PR
  publisher checks. This new credentialed-stream commit requires its own CI.

The signed ABI returns its bounded trace after termination, not a live browser
channel. The native sink API is incremental with the documented withholding
window. Partial/failed inference can incur work or charges; no automatic retry
is authorized. Live provider/cloud, tool execution/approval, protected
continuations and public CLI/demo migration remain separate work. Addendum 5 is
not yet complete.
