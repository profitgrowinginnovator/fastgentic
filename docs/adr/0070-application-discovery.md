# 0070 · Inspect authenticated application components before setup

Proposed for PC-15.5. Preserve the existing WASI P3 application ABI. After
publication verification and a digest check, instantiate a fresh metered
component with all host imports trapped. Invoke describe and, for existing
compiled applications with a kind-only description, export-definition.
Read the deployment member of the canonical application definition. Both
exports are inside the same signed component. A versioned description may
supply the deployment directly. Require agreement if both declare one.
Never call step, admission callbacks, a provider or a business service
during inspection. Require explicit version negotiation and fail closed.

The operator selects the trust root. A downloaded descriptor never adds
keys or grants. A local mirror retains the signed publication and its
original repository identity. Resolve artifacts only beneath the selected
directory or from the verified publication. Recheck the manifest binding
and artifact inventory when reopening an installation.

Keep version 1 manifests on their existing path. Preserve historical
component bytes, release digests and execution pins. On rollback select
the previous compatible installation and restore its corresponding data
and settings. An old client must reject an unknown descriptor version.
