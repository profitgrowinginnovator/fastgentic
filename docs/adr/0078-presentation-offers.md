# 0078 · Reading presentation offers

Proposed for independent review under PC-16 and PC-17.

A reviewer can open an inbox before a passenger or another submitting
participant has started work. The previous client requested each execution
separately and interpreted every HTTP 422 as absence. That also obscured
provider faults.

Both gateways now accept a bounded candidate set on the existing read
route. The resident host uses the same access policy as a single read.
The execution store already distinguishes an authenticated missing record
from a failed read through Find. Reuse it for the plural lookup. Preserve
Get for older single queries and delivery. Only the host receives signed
definitions. Tenant, subscription, participant, scope and artifact checks
remain mandatory. Unknown candidates and denied actions contribute no
metadata. The server limits the combined encoded offers to 240 KiB within
the SDK response budget. A malformed request, failed read or oversized
result cannot return a partial list.

The operation grants no write authority and changes no guest interface,
persistent schema or existing signed app. Approval and rejection still
require a current action reference. The public synthetic directory is
unchanged. It is unsuitable for customer data or discovering new private work.
That responsibility remains with the server-backed workforce queue.

Existing clients keep using single reads. A new shared workspace on an
older local gateway retries the legacy read shape only on HTTP 400. It
never retries delivery. Reverting the workspace or gateway therefore
preserves the existing read and submission paths.
