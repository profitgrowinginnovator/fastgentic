# Persist the operator's policy selection independently of application releases

Proposed for independent review.

An image can contain a correctly signed but obsolete policy and its earlier minimum revision. Replacing the release must preserve the operator’s latest revocation decision.

An operator can pin an exact signed policy in an external directory. The trusted writer validates the signed Cedar profile, compares the previous revision under an exclusive lock and atomically replaces the selection. It records only a public key, revision, schema version and signed document digest. The ingress process has read-only access. It checks the selection at startup and refuses drift in either direction. Tenant grants, the guest ABI and the policy signature format remain unchanged.

A pinned minimum revision alone would admit a different document with the same revision. Exact selection requires explicit coordination of policy and image deployment. Older releases retain the existing package-only mode when the operator setting is absent. Enforce the external mount and setting in the deployment control plane. A writer able to replace that configuration or roll back the operator directory can subvert the selection. The initial key needs independent verification. Key rotation, distributed writer coordination and live replica revocation remain separate procedures.
