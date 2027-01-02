# Settlement retirement review

On 28 December 2026 the independent reviewer /root/review compared the
prior files at f70c5f7f^ against the original inventory, checked grants
and callers at b83c57a2 and passed scripts/check-house-migration.mjs
with Node 24. The statements had no active SQL grants. The application
retains its operation names. The database, prior artifacts and readers
are unchanged. The following files can remain retired.

- examples/house-buying/portfolio/statements/settlement_open.sql used the same operation name as an application capability. Its actual grant is settlement_check.
- examples/house-buying/portfolio/statements/settlement_receipt.sql is superseded by settlement_result.
- examples/house-buying/portfolio/statements/settlement_record.sql is superseded by settlement_apply.

The settlement probe executes all three replacements on historical and
current detail projections. The recovery suite also verifies cursor backup
and restoration. Protected review authenticates future changes to this
record. The digest check detects drift and cannot authenticate a reviewer.

On 30 December 2026 /root/review rechecked the three replacements
after the settlement test switched to the current detail reader.
The four audited decisions, revocation and replay passed in
scripts/check-house-migration.mjs. The historical schema cases now
run through [portfolio recovery](portfolio-retirement.md).

### Guarded operations

The offline fixture compiles each six-field decision from guard.json.
The signed grant binds the source, destination, ordered fields and labels.
The former eligibility views and database triggers remain dependencies.
Keep historical grants in existing sessions. Run scripts/check-house-migration.mjs
for original byte hashes, stale decisions, revocation and replay.

- examples/house-buying/portfolio/statements/settlement_check.sql
- examples/house-buying/portfolio/statements/settlement_apply.sql
- examples/house-buying/portfolio/statements/settlement_result.sql
- examples/house-buying/clearance/statements/clearance_check.sql
- examples/house-buying/clearance/statements/clearance_apply.sql
- examples/house-buying/clearance/statements/clearance_result.sql
