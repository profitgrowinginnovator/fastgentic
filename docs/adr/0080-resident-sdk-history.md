# SDK history for an exclusively owned execution store

Proposed for the scoped embedded SDK kit. This extends [the original
observer design](0019-embedded-protocol-boundaries.md).

The resident workspace holds an exclusive lease on its execution directory
until shutdown. An independent observer host mounting the same directory
fails during loading, even if its preopen is read-only. The original
short-lived host fixture releases the directory after each request.

A packaged profile can select `resident_history` for its default actor's
history and snapshot requests. Both identities must match, both must
authorize the observation, and the observer must still designate a valid
read-only view of the same signed store component. Require its history
scope and expiry. Use the existing authorized execution transitions
operation, which checks tenant, actor, current invocation rights and saved
output visibility. Return only the existing snapshot and cursor page
fields. No presentation is requested. No new client operation, guest ABI,
filesystem permission or kernel lock exception is required.

Keep separate observer operations outside this opt-in. In particular
effect inspection and share-reference remain subject to the dedicated
observer and can be unavailable while an exclusive workspace is running.
Installed demo profiles continue to exclude these standalone endpoints.
A previous kit retains its original configuration. Keep pending work with
its original signed components, state and bindings.

The scoped kit provisions synthetic device rows for the workspace actor
and the authenticated streaming adapter in separate owner scopes. The
disposable profile has migration and seed grants. Neither grant is
distributed in the kit. Test the extracted package with
`sdk/tests/embedded-records.mjs` and retain the frozen protocol controls.
