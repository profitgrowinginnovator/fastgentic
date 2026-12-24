# 0073 · Revoking clearance and replacing evidence

Reviewed for PC-15.5 at [39db5e23](../evidence/PR-PC-15.5.md#native-candidate).

Continue using the authenticated workforce
provider, its existing transaction, receipt table and actor context. Keep
directory seeding one-time. Never restore a clearance on restart.

An operator may grant a separate service one exact directory change. Bind
the SHA-256 digest to compact UTF-8 JSON `[tenant,actor,change]` with object
keys sorted lexically. Issue `workforce:change:<digest>` only after reviewing
the exact payload. Check that grant before looking up a receipt. Receipt
keys have a reserved `directory:` prefix outside the review ID grammar.
No queue, claim, delegation or document review grant confers this power.

* A revoke removes one worker's subject clearance, releases their open
  assignments and removes their outstanding votes on that subject.
* A supersede requires the previous current digest and a fresh preview.
  Retain the previous revision and deny digest reuse. Release open claims
  and votes against that revision. Exclude those items before pagination
  and totals. Keep completed decisions pinned to their original evidence.
  The requester can cancel an obsolete proposal and start a new review.

Advance affected revisions and audit the operator and digest in the same
transaction. Return only the receipt, count and timestamp. An identical
retry returns the recorded result and cannot authorize any additional
operation. No directory command completes a business request.

The transaction supports 64 affected open items per change. Larger changes
fail atomically. Suspend the affected identity at the gateway before
maintenance, stop admission and have authorized requesters cancel excess
proposals before retrying. Confirm the receipt before restoring access.
This contract changes neither WIT nor the existing SQLite schema.

### Decision committed before authority changed

Collection rechecks current evidence and every decision maker. If clearance
or evidence changed after a decision, leave the terminal review and audit
intact. Reconcile the parent execution and effect journal first. If the
parent is still waiting, its owner can use `cancel:<route>` and the current
parent revision to cancel that execution. A revision conflict requires a
new status read. For an already terminal failure retain the failure receipt.
Never cancel the terminal review itself or replay an unknown external effect.
Only after confirming no effect was applied, or reconciling it separately,
start a new parent against the current evidence with a new proposal and
effect reference. Require independent approval again.
