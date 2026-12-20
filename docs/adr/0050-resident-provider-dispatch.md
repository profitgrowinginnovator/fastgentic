# Resident provider dispatch

Proposed for release review.

A workspace gateway previously loaded its deployment twice when the first
workforce request arrived. Both kernels requested exclusive ownership of
the same writable mounts. The second load failed with HTTP 422 after an
otherwise successful evidence upload. The database still contained the
review. This also affected requests in the opposite order.

Use the workspace's resident kernel for direct provider calls. The trusted
gateway selects a configured infrastructure binding, authenticates the
caller, requires the route grant and extra scope, and keeps the existing
provider protocol and expiry checks. Application routes, execution stores,
identity verifiers and keyed operations cannot use this API. The provider
continues to enforce membership, review revisions and case permissions.
Private provider responses remain outside the business execution journal.
No new public endpoint, guest ABI or filesystem sharing mode is introduced.

Keep the cross-process lock tests and qualify all native engines again.
The house-buying acceptance journey must list and claim the uploaded gift
in one running workspace and still reject the unrelated seller. An older
signed distribution retains its original host and its existing limitations.
