# @fastgentic/client

FastgenticClient.runAgent sends one authenticated AG-UI request and yields validated events. Supply an HTTPS endpoint and a callback for a short-lived access token. The headless package has no React dependency.

Internal qualification build. Distribution terms and npm publication are pending owner review.

`inspectEffects(read, execution, signal, maxPages?)` collects the signed history
provider's `inspect_effects` pages (default 16, maximum 64). Supply an authenticated
read-only callback that honours cancellation and enforces request deadlines.
Revision drift or pagination failure requires a fresh read; partial data is never
returned. Privileged fields are discarded. See the React `ExecutionDetail@1`
component for a read-only presentation.

`client.inspectEffects(execution, signal?, maxPages?)` uses the authenticated
packaged SDK `/effects` route, refreshing credentials for each page. Requests
contain only the execution ID and pagination cursor. The server fixes the
operation to `inspect_effects` and strips privileged fields before returning JSON.
The existing observation profile and owner/tenant checks apply; this endpoint
is unavailable on workspace-deployment profiles. The free `inspectEffects`
collector remains available for other authorised history transports.
