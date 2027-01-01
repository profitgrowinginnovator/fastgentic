# Coordinator receipt reads

Fresh compatibility sessions use the ordered parameter and column lists
from the signed record definition to materialize exact equality queries.
Only an explicitly granted exact read is eligible. Existing signed
installations retain the old grants, statements and data together.

- examples/house-buying/coordinator/statements/create_case_get.sql
- examples/house-buying/coordinator/statements/reconcile_get.sql
- examples/house-buying/coordinator/statements/report_fraud_get.sql
- examples/house-buying/coordinator/statements/set_date_get.sql
- examples/house-buying/coordinator/statements/verify_payee_get.sql

Run `node scripts/check-coordinator-recovery.mjs` to compare every generated
byte with the historical ledger. The test applies the original writes,
rejects mismatches on each field and verifies the surviving date and payee
verification after rollback and restoration. The independent review is
approved by /root/review at 5f5d901b. The installer is limited to synthetic fixtures.
Neither installed sale package included these five historical reads.
`node --test sdk/tests/record-receipts.test.mjs` exercises the same
generator on unrelated warehouse stock and rejects malformed declarations.

The installer changed at c43b2469. Independent reviewer /root/review
approved re-pinning all five retirements. The compiler now regenerates
derived contracts during the fixture rebuild. The installer compares the
entire resulting signed component before proceeding.

## Fixed predicates

The fixture checks the signed grant against a digest of the capability,
field, predicate value and position. No untrusted input supplies a literal.
The recovery suite compares all 14 reads with the original ledger and
rejects swapped participants and contradictory event kinds.

- examples/house-buying/coordinator/statements/complete_get.sql
- examples/house-buying/coordinator/statements/confirm_funds_get.sql
- examples/house-buying/coordinator/statements/escalate_get.sql
- examples/house-buying/coordinator/statements/exchange_get.sql
- examples/house-buying/coordinator/statements/instruct_buyer_get.sql
- examples/house-buying/coordinator/statements/instruct_seller_get.sql
- examples/house-buying/coordinator/statements/register_get.sql
- examples/house-buying/coordinator/statements/release_keys_get.sql
- examples/house-buying/coordinator/statements/withdraw_get.sql

Independent reviewer /root/review approved the 14 replacements at
104d54e3. Run `node scripts/check-coordinator-recovery.mjs` to reproduce
the byte comparisons and exercise the assigned actor, status and rollback
checks. Old signed sessions continue to use their original copies.
