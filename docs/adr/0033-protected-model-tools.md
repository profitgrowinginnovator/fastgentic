# ADR 0033: protected native model continuations and journaled tool proposals

Status: implemented; qualification is recorded in
[the tool workflow record](../evidence/pr20-add/model-boundary/tools-continuations.md).

Rig 0.44.0 cannot link the required P3 transport in the qualified toolchain
(ADR 0027). Keep its HTTP client and provider-native history in the separate
native adapter. Fastgentic owns versioned request/result contracts. Rig completion
returns proposals; it never receives an autonomous execution callback.

Store native history in a bounded private Unix directory with owner checks,
no-follow directory-relative file access, fsync and exclusive single-use claims.
Bind every entry to actor, full scope, profile/provider/model/endpoint and expiry.
Bind tool history to the exact endpoint URL and installed tool/schema definitions.
Reject incompatible Rig-format records rather than reinterpret them. Do not
put provider-native state in signed-worker checkpoints or generic journal data.
The directory is OS-protected, not encrypted or a distributed database. Windows
remains unsupported for this route; no weaker fallback is provided.

The signed stateless tool runtime reads a separately authorized configuration
policy and produces a durable scoped-preapproval checkpoint before executing
fixed permitted tool inputs. Reauthorize policy source/version and context on
resume. Whole-batch validation, tool/turn quotas and stable journal effect IDs
remain Fastgentic's responsibility. Unknown effects stop without replay.
Scoped preapproval is not human attestation. Existing human workflows and the
original assessment providers remain unchanged; no production data is migrated.

This adds provider contracts and components, not privileged host primitives or
core abstractions. Kernel, generic compiler, runtime WIT and the original 110
guest sources retain their original contents. Roll out by installing signed
new components and an explicit private native deployment beside existing paths;
retain old application/component digests while executions drain. Roll back by
selecting the old bindings without deleting private state or reusing claims.
