# Sale clearance

This signed JSON application uses the shared flow and record capabilities.
The workspace reads clearance_tasks once per selected case and publishes
typed human decisions through the existing gateway. No extra role server
or browser business logic is needed.

The local fixture starts with a £635,000 accepted offer and a £625,000
proposal. Both clients must accept the new price before the assigned
revisions become available for signing. A rejection preserves the original
price and keeps those revisions unavailable. The fixture supplies two incompatible
date windows, replacement terms, a synthetic settlement and named parties.
The price and proposed day are fixed per revision. The trusted issuer must
approve these inputs before launch. The browser cannot create mandates.

1. Both reviewed files must be imported and signed by the same two assigned
   conveyancers. The receiver must acknowledge both deliveries.
2. The seller’s conveyancer answers a fixed evidence enquiry. The buyer’s
   conveyancer accepts the response. Both decisions reference actual receipts.
3. Each client approves the same replacement date and price. Only the second
   approval sets the calendar and enables the buyer’s conveyancer to exchange.
4. After exchange the buyer’s conveyancer confirms simulated funds and date.
   Completion authorises the estate agent to release keys. Registration is
   simulated and follows key release. No financial or registry service is called.

The database rechecks actor, tenant, revision, signature assignments, holds
and evidence on write. A current case notice is visible to assigned readers.
It is not an external message. The retained signatures identify the evidence
used for a mandate. They are not client authorisations. Those are recorded
separately as authenticated decisions.

Run `node examples/house-buying/clearance/check.mjs` for isolated SQL checks.
Only that test substitutes receipt rows. See the [browser procedure](../signing/delivery/README.md)
for the real signing and delivery test. Apply the portfolio settlement-tasks migration
before loading the revised matter_detail_price statement. Load the clearance schema migration
once after the signing and delivery schemas on a fresh qualification store.
This schema is not an upgrade of existing live matters.

The fixture has one predetermined replacement date and no negotiation
editor. The settlement is trusted synthetic input. Separate proof of
funding, gifts, independent firm administration and live
research in this same session is still required for cutover.
