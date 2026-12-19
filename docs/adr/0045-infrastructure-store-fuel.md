# Infrastructure store fuel

## Status

Proposed for RD‑14 qualification.

## Decision

Trusted deployment configuration can set `infrastructure_fuel` as a map
from an explicitly declared infrastructure route to a positive Wasmtime
fuel budget. The host rejects unknown routes and application routes in
this map. The kernel verifies that every override belongs to an
infrastructure resource policy. A signed application or a request cannot
choose an override or change it through registry activation.

The override applies to a fresh provider store after route resolution,
scope attenuation and resource admission. It leaves the parent deadline,
cancellation, memory and tenant budget, dispatch depth and default fuel
in effect. Use it for a bounded provider whose work has a different
execution cost from the ordinary application steps. Set the value in
the trusted deployment with the provider's existing file grants and
resource policy.

Publication still needs the signed application to authorise the
submission, call the scoped renderer, and commit the verified rendition
manifest. The provider's staging directory is private throughout.
