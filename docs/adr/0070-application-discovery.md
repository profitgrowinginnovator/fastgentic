# 0070 · Inspect authenticated application components before setup

Reviewed for PC-15.5 at [39db5e23](../evidence/PR-PC-15.5.md#native-candidate).

Preserve the existing WASI P3 application ABI. After
publication verification and a digest check, instantiate a fresh metered
component with all host imports trapped. Invoke describe and, for existing
compiled applications with a kind-only description, export-definition.
Read the deployment member of the canonical application definition. Both
exports are inside the same signed component. A versioned description may
supply the deployment directly. Require agreement if both declare one.
Never call step, admission callbacks, a provider or a business service
during inspection. Require explicit version negotiation and fail closed.

The installed CLI pins the trusted publisher key. A downloaded descriptor never adds
keys or grants. A local mirror retains the signed publication and its
original repository identity. Resolve artifacts only beneath the selected
directory or from the verified publication. Recheck the manifest binding
and artifact inventory when reopening an installation.

Keep version 1 manifests on their existing path. Preserve historical
component bytes, release digests and execution pins. On rollback select
the previous compatible installation and restore its corresponding data
and settings. An old client must reject an unknown descriptor version.

The version 2 descriptor binds a portable launch digest and root path. A
publisher can defer the component digest to the corresponding signed inventory
entry, avoiding an application hash in source before compilation. Stored
plans are checked against that descriptor before use. Explicit cache pins
reinspect the installed bytes. Version 2 clients retain the version 1 reader.

The operator supplies any authenticated Rig endpoint. Reject endpoint
defaults. Check every adapter template and the rendered adapter against
the exact deployment scope. Startup grants for a synthetic workforce
directory bind its complete canonical JSON digest. Only an empty provider
mount can accept it. Replaying that digest leaves the current directory
untouched, including revoked clearances. Demo starts use a separate runner
and durable invocation keys. Normal gateways cannot opt into these starts.

The description lists the authenticated root SHA-256 and a map from each
component digest to its direct dependency digests. The `input_owners` map
associates each qualified input key with its declaring component digest.
A digest explains provenance and never confers a grant. Apply conditional
defaults only after resolving selector values. Leave such fields null in
the editable template. Check every path against
the eight-component depth limit, including paths through shared children.
Only after authenticating the entire declared graph can a secret condition
refer to a configuration key declared by another component. Reject duplicate
owners and missing keys. The publisher cannot replace the deployment scope
or launch through an imported component.
